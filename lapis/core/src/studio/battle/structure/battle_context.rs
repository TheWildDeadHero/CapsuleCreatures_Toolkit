//! The panel of the battle's context: the names effect logic compares what a battle is about with.

use std::path::Path;
use std::rc::Rc;

use crate::battle::structure::battle_context::{
   WORLD_LISTS, context_names, context_read, read_world, renamed_pair,
};
use crate::compilers::battle::context::LISTS;
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, column, row};
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, Ask, AskKind};

const NOTE: &str = "The game fills a battle's context when it sets the battle up (battle::Setup::context: the \
                    encounter method that started it, the map's kind, its kind of battle); effect logic compares it \
                    with these names, a recruit device's logic for example (`if field.map_kind == deep { recruit \
                    holder 35; }`). The time of day is the game's clock. Encounter methods and map kinds are the \
                    world's, in its order. Changing one name in its place renames it: the logic and the plugins' \
                    data naming it follow; a name still in use cannot be taken out.";

/// Start of the names of the elements of each list.
const LIST: &str = "list:";
const CLEAR: &str = "clear:";

/// What an empty line shows while the data has no such list.
const NO_LIST: &str = "none";

const WORLD: &str = "world";

/// The panel.
pub struct BattleContextPanel {
   desk: Desk,
   /// How the last rename went, or how the lists stand against the last world looked at.
   report: String,
}

impl BattleContextPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Structure),
         report: String::new(),
      }
   }

   fn set_list(&mut self, list: &str, text: &str) {
      let project = Rc::clone(&self.desk.project);
      let wanted = context_names(text);
      let now = project.context_list(list).unwrap_or_default();

      if wanted == now && (wanted.is_empty() || project.has_context_list(list)) {
         return;
      }

      let followed = self.desk.edit(&format!("Battle context {list}"), |project| {
         project.set_context_list(list, Some(&wanted))
      });

      if let (Some(followed), Some((old, new))) = (followed, renamed_pair(&now, &wanted)) {
         let world = if WORLD_LISTS.contains(&list) {
            " The world names its own list: rename it there too."
         } else {
            ""
         };
         self.report = format!(
            "Renamed {old} to {new}: {} place(s) naming it followed.{world}",
            followed.len()
         );
      }
   }

   fn copy_from_world(&mut self, path: &str) {
      let world = match read_world(Path::new(path)) {
         Ok(world) => world,
         Err(problem) => {
            self.report = problem.to_string();
            return;
         }
      };
      self.desk.edit("Battle context from the world", |project| {
         project.context_from_world(&world)
      });
      let problems = self.desk.project.context_problems(&world);
      self.report = if problems.is_empty() {
         "The battle context agrees with the world.".to_string()
      } else {
         problems.join("; ")
      };
   }

   fn list_row(&self, list: &str) -> Element {
      let project = &self.desk.project;
      let read = context_read(list);
      let names = project.context_list(list).unwrap_or_default().join(", ");
      let is_given = project.has_context_list(list);
      let line = Element::line(format!("{LIST}{list}"), format!("{list} ({read})"), names)
         .with_tip(format!("Names in order, comma separated ({read} == NAME)"))
         .with_hint(if is_given { "" } else { NO_LIST })
         .growing();
      let clear = Element::button(format!("{CLEAR}{list}"), "Clear", "Take the list out").when(is_given);
      row(&format!("row:{list}"), vec![line, clear])
   }
}

impl Panel for BattleContextPanel {
   fn id(&self) -> &'static str {
      "battle_context"
   }

   fn title(&self) -> String {
      "Battle context".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn form(&self) -> Element {
      let mut elements = vec![Element::note("note", NOTE)];
      elements.extend(LISTS.into_iter().map(|list| self.list_row(list)));
      elements.extend([
         row(
            "buttons",
            vec![Element::button(
               WORLD,
               "Copy from a world...",
               "Fill the encounter methods and map kinds from a world manifest",
            )],
         ),
         Element::text("report", &self.report),
         self.desk.errors(),
      ]);
      column("battle_context", elements)
   }

   fn input(&mut self, id: &str, input: Input) {
      if let (Some(list), Some(text)) = (id.strip_prefix(LIST), input.text()) {
         self.set_list(list, text);
      } else if let Some(list) = id.strip_prefix(CLEAR) {
         self
            .desk
            .edit(&format!("Clear battle context {list}"), |project| {
               project.set_context_list(list, None)
            });
      } else if id == WORLD {
         let patterns = ["world.json", "*.json"];
         self
            .desk
            .ask(Ask::path(WORLD, AskKind::OpenFile, "World manifest", &patterns));
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if let (WORLD, Some(path)) = (id, answer.value("path")) {
         self.copy_from_world(path);
      }
   }
}

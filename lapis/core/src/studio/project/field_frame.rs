//! The Field frame tab: what the overworld does in a frame, as a tree of stages, the game's own functions and choices,
//! with the parts a frame runs; and the pages of the fade, the warp and the steps.

use super::desk::{Desk, Panel, row};
use super::field_profile::{Profile, typed};
use super::field_steps::Steps;
use super::{field_fade, field_warp};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::project::field_profile::{
   self, CONDITIONS, END, HOOK, NOT, PART, STAGES, add_branch, add_part, insert_item, intent, move_node,
   new_choice, nodes, part_names, remove, remove_part, set_condition, set_intent,
};
use crate::studio::GameRef;
use crate::studio::form::{CellForm, Element, Input, Kind, Row};

/// The pages: id and title.
const FRAME_PAGE: (&str, &str) = ("page.frame", "Frame");
const FADE_PAGE: (&str, &str) = ("page.fade", "Fade");
const WARP_PAGE: (&str, &str) = ("page.warp", "Warp");
const STEPS_PAGE: (&str, &str) = ("page.steps", "Steps");

const PAGES: &str = "pages";

/// Between the numbers of a node's path in a row's key.
const PATH_MARK: &str = ".";

/// The Field frame tab.
pub struct FieldFramePanel {
   profile: Profile,
   page: String,
   /// The part the tree shows; nothing: the frame.
   part: Option<String>,
   /// The chosen node's path; empty: none.
   at: Vec<usize>,
   stage: String,
   hook: String,
   condition: String,
   /// The part that "Run part" adds.
   run: String,
   new_part: String,
   steps: Steps,
}

fn key_of(path: &[usize]) -> String {
   let numbers: Vec<String> = path.iter().map(ToString::to_string).collect();
   numbers.join(PATH_MARK)
}

fn path_of(key: &str) -> Vec<usize> {
   key.split(PATH_MARK)
      .filter_map(|number| number.parse().ok())
      .collect()
}

impl FieldFramePanel {
   /// The tab for a game.
   pub fn new(game: &GameRef) -> Self {
      let mut panel = Self {
         profile: Profile::new(game),
         page: FRAME_PAGE.0.to_string(),
         part: None,
         at: Vec::new(),
         stage: STAGES[0].to_string(),
         hook: String::new(),
         condition: CONDITIONS[0].to_string(),
         run: String::new(),
         new_part: String::new(),
         steps: Steps::default(),
      };
      panel.refresh();
      panel
   }

   fn parts(&self) -> Vec<String> {
      self.profile.read(part_names).unwrap_or_default()
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   fn tree(&self) -> Element {
      let part = self.part.as_deref();
      let nodes = self.profile.read(|data| nodes(data, part)).unwrap_or_default();
      let rows = nodes.into_iter().map(|node| {
         let row = Row::new(key_of(&node.path), [node.label]).below(node.path.len() - 1);

         if node.is_group { row.grouping(true) } else { row }
      });
      let title = match part {
         Some(part) => format!("Part {part}"),
         None => "Frame".to_string(),
      };
      Element::table(
         "tree",
         key_of(&self.at),
         [(title, CellForm::Text)],
         rows.collect(),
      )
      .growing()
   }

   fn frame_page(&self) -> Element {
      let is_own = self.profile.is_own();
      let parts = self.parts();
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(is_own);
      let lists = [(String::new(), "the frame".to_string())]
         .into_iter()
         .chain(parts.iter().map(|part| (part.clone(), format!("part {part}"))));
      let conditions = CONDITIONS
         .iter()
         .map(ToString::to_string)
         .chain(CONDITIONS.iter().map(|condition| format!("{NOT}{condition}")));
      let intent = self.profile.read(intent).flatten();
      Element::group(
         Kind::Column,
         "frame",
         vec![
            row(
               "lists",
               vec![
                  Element::choice("list", "Edit:", self.part.as_deref().unwrap_or_default(), lists),
                  Element::line("new_part", "", &self.new_part)
                     .with_hint("new part's name")
                     .when(is_own),
                  button(
                     "add_part",
                     "New part",
                     "A list of items the frame runs with a part item, and the game's host may run on its own",
                  ),
                  button(
                     "remove_part",
                     "Remove part",
                     "The part edited (the frame must not run it)",
                  ),
               ],
            ),
            self.tree(),
            row(
               "adding",
               vec![
                  Element::choice("stage", "", &self.stage, STAGES.map(|stage| (stage, stage))).when(is_own),
                  button(
                     "add_stage",
                     "Add stage",
                     "After the selected item, or at the end of the selected branch",
                  ),
                  Element::line("hook", "", &self.hook)
                     .with_hint("hook name")
                     .when(is_own),
                  button(
                     "add_hook",
                     "Add hook",
                     "A function of the game's (a link error if it does not define it)",
                  ),
                  button("add_end", "Add end", "The frame ends here"),
                  Element::choice(
                     "run",
                     "",
                     &self.run,
                     parts.iter().map(|part| (part.clone(), part.clone())),
                  )
                  .when(is_own && !parts.is_empty()),
                  button("run_part", "Run part", "An item running the chosen part"),
               ],
            ),
            row(
               "choices",
               vec![
                  Element::line("condition", "Condition", &self.condition)
                     .suggesting(conditions)
                     .with_tip(
                        "An engine condition, \"!\" before one to negate it, or hook_if:NAME (a game function \
                         answering true or false)",
                     )
                     .growing()
                     .when(is_own),
                  button("add_choice", "Add choice", "A choice with one branch"),
                  button("add_branch", "Add branch", "A when branch, before an else"),
                  button("add_else", "Add else", "The last branch"),
                  button("set_condition", "Set condition", "The selected branch's"),
               ],
            ),
            row(
               "moving",
               vec![
                  button("up", "Up", ""),
                  button("down", "Down", ""),
                  button("remove", "Remove", ""),
               ],
            ),
            Element::line(
               "intent",
               "Walker's input (intent hook)",
               intent.unwrap_or_default(),
            )
            .with_hint("none: update()'s input")
            .when(is_own),
         ],
      )
   }

   // -- what the user does -------------------------------------------------------------------------------------------

   /// Edits the frame or the part shown; what the edit gives is chosen afterwards.
   fn edit(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut Json, &[usize], Option<&str>) -> Outcome<Vec<usize>>,
   ) {
      let (at, part) = (self.at.clone(), self.part.clone());
      let chosen = self
         .profile
         .edit(label, |data| change(data, &at, part.as_deref()));

      if let Some(chosen) = chosen {
         self.at = chosen;
      }
   }

   fn add(&mut self, item: &str) {
      self.edit(&format!("Add {item}"), |data, at, part| {
         insert_item(data, at, item.into(), part)
      });
   }

   fn add_part(&mut self) {
      let name = self.new_part.trim().to_string();

      if self
         .profile
         .edit("New part", |data| add_part(data, &name))
         .is_some()
      {
         self.new_part.clear();
         self.part = Some(name);
         self.at.clear();
      }
   }

   fn remove_part(&mut self) {
      let Some(part) = self.part.clone() else {
         self.profile.desk.say("Remove part: choose a part to edit first");
         return;
      };
      self
         .profile
         .edit(&format!("Remove part {part}"), |data| remove_part(data, &part));
   }

   fn change_intent(&mut self, text: &str) {
      let name = typed(text);

      if self.profile.read(|data| intent(data).as_deref() == name) != Some(true) {
         self.profile.edit("Intent hook", |data| set_intent(data, name));
      }
   }

   fn press(&mut self, id: &str) {
      let condition = self.condition.trim().to_string();

      match id {
         "own" => self.profile.make_own(),
         "add_part" => self.add_part(),
         "remove_part" => self.remove_part(),
         "add_stage" => self.add(&self.stage.clone()),
         "add_hook" => match typed(&self.hook).map(|name| format!("{HOOK}{name}")) {
            Some(item) => self.add(&item),
            None => self.profile.desk.say("Add hook: name it first"),
         },
         "add_end" => self.add(END),
         "run_part" if self.run.is_empty() => self.profile.desk.say("Run part: add a part first"),
         "run_part" => self.add(&format!("{PART}{}", self.run)),
         "add_choice" => self.edit("Add choice", |data, at, part| {
            insert_item(data, at, new_choice(&condition), part)
         }),
         "add_branch" => self.edit("Add branch", |data, at, part| {
            add_branch(data, at, Some(&condition), part)
         }),
         "add_else" => self.edit("Add branch", |data, at, part| add_branch(data, at, None, part)),
         "set_condition" => self.edit("Set condition", |data, at, part| {
            set_condition(data, at, &condition, part).map(|()| at.to_vec())
         }),
         "up" | "down" => self.edit("Move", |data, at, part| move_node(data, at, id == "down", part)),
         "remove" => self.edit("Remove", |data, at, part| {
            remove(data, at, part)?;
            Ok(at[..at.len() - 1].to_vec())
         }),
         _ => {}
      }
   }
}

impl Panel for FieldFramePanel {
   fn id(&self) -> &'static str {
      "field_frame"
   }

   fn title(&self) -> &'static str {
      "Field frame"
   }

   fn desk(&self) -> &Desk {
      &self.profile.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.profile.desk
   }

   fn form(&self) -> Element {
      let mut top = vec![Element::text("header", self.profile.header()).growing()];

      if self.profile.can_be_made() {
         top.push(Element::button(
            "own",
            "Give the game its own profile",
            "Write the engine's default to reference/field.json and name it in the project",
         ));
      }

      // Only the page in front is built.
      let page = |(id, title): (&str, &str), show: &dyn Fn() -> Element| {
         let inside = if self.page == id { vec![show()] } else { Vec::new() };
         let mut page = Element::group(Kind::Column, id, inside).growing();
         page.label = title.to_string();
         page
      };
      let pages = vec![
         page(FRAME_PAGE, &|| self.frame_page().growing()),
         page(FADE_PAGE, &|| field_fade::form(&self.profile).growing()),
         page(WARP_PAGE, &|| field_warp::form(&self.profile).growing()),
         page(STEPS_PAGE, &|| self.steps.form(&self.profile).growing()),
      ];
      let check = match self.profile.read(field_profile::problem) {
         Some(None) => Element::text("check", "The build accepts it."),
         Some(Some(problem)) => Element::problem("check", format!("The build refuses it: {problem}")),
         None => Element::problem("check", "The build refuses it: no profile to check"),
      };
      Element::group(
         Kind::Column,
         "field_frame",
         vec![
            row("top", top),
            Element::group(Kind::Tabs, PAGES, pages)
               .with_value(&self.page)
               .growing(),
            check,
         ],
      )
   }

   fn input(&mut self, id: &str, input: Input) {
      if field_fade::input(&mut self.profile, id, &input)
         || field_warp::input(&mut self.profile, id, &input)
         || self.steps.input(&mut self.profile, id, &input)
      {
         return;
      }

      let text = input.text().unwrap_or_default();

      match id {
         PAGES => self.page = text.to_string(),
         "tree" => {
            if let Input::Value(key) = &input {
               self.at = path_of(key);
            }
         }
         "list" => {
            self.part = Some(text).filter(|part| !part.is_empty()).map(str::to_string);
            self.at.clear();
         }
         "new_part" => self.new_part = text.to_string(),
         "stage" => self.stage = text.to_string(),
         "hook" => self.hook = text.to_string(),
         "condition" => self.condition = text.to_string(),
         "run" => self.run = text.to_string(),
         "intent" => self.change_intent(text),
         _ => self.press(id),
      }
   }

   fn refresh(&mut self) {
      self.profile.follow();
      self.steps.refresh(&self.profile);
      let parts = self.parts();

      if self.part.as_ref().is_some_and(|part| !parts.contains(part)) {
         self.part = None;
         self.at.clear();
      }

      if !parts.contains(&self.run) {
         self.run = parts.into_iter().next().unwrap_or_default();
      }

      let part = self.part.as_deref();
      let is_there = self
         .profile
         .read(|data| nodes(data, part).iter().any(|node| node.path == self.at));

      if is_there != Some(true) {
         self.at.clear();
      }
   }

   fn shown(&mut self) {
      self.profile.look_again();
      self.refresh();
   }

   fn own_document(&self) -> Option<DocumentRef> {
      self.profile.own().cloned()
   }
}

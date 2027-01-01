//! The Bestiary tab of the World page: the bestiary of the game the open world is in, in tabs of its own.

mod added;
mod areas;
mod dexes;
mod entries;
mod habitat;
mod habitat_map;
mod held;
mod parameters;
mod research;
mod reveal;
mod source;
mod tiers;

use std::rc::Rc;

use self::added::Added;
use self::source::{Part, Source};
use super::canvas::Canvas;
use super::form::{Element, Input, Kind};
use super::game::GameRef;
use super::page::{Answer, Page};
use super::worlds::{Desk, Panel, Tab};
use crate::bestiary::{Bestiary, DEFAULT_HABITAT, DEFAULT_HELD_ITEMS, HABITAT_KIND, HELD_ITEMS_KIND};
use crate::documents::DocumentRef;
use crate::worlds::World;

/// Most problems listed under the tabs.
const MAX_PROBLEMS: usize = 8;

/// In front of the tabs' names, so that no element inside is called the same.
const TAB: &str = "part.";

/// The Bestiary tab.
pub struct BestiaryPanel {
   source: Source,
   parts: Vec<Box<dyn Part>>,
   /// The Habitat tab, whose maps are drawn while they show.
   habitat: habitat::Habitat,
   /// What the game's plugins add.
   added: Added,
   /// The tab in front.
   current: String,
   is_shown: bool,
}

/// The tab for a world.
pub fn tab(game: &GameRef, world: &Rc<World>) -> Box<dyn Page> {
   Box::new(Tab(BestiaryPanel::new(game, Rc::clone(world))))
}

impl BestiaryPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         source: Source::new(Desk::new(game, world)),
         parts: vec![
            Box::new(entries::Entries::default()),
            Box::new(dexes::Dexes::default()),
            Box::new(parameters::Parameters::default()),
            Box::new(areas::Areas::default()),
            Box::new(reveal::Reveal::default()),
            Box::new(held::Held::default()),
            Box::new(research::Research::default()),
         ],
         habitat: habitat::Habitat::default(),
         added: Added::new(),
         current: "entries".to_string(),
         is_shown: false,
      }
   }

   /// The tabs in order.
   fn tabs(&self) -> Vec<&dyn Part> {
      /// The Habitat tab's place.
      const HABITAT: usize = 4;
      let mut tabs: Vec<&dyn Part> = self.parts.iter().map(Box::as_ref).collect();
      tabs.insert(HABITAT, &self.habitat);
      tabs
   }

   /// The tab in front, and the bestiary beside it.
   fn front(&mut self) -> (Option<&mut dyn Part>, &mut Source) {
      let current = &self.current;
      let part: Option<&mut dyn Part> = if self.habitat.id() == current {
         Some(&mut self.habitat)
      } else {
         match self.parts.iter_mut().find(|part| part.id() == current) {
            Some(part) => Some(part.as_mut()),
            None => None,
         }
      };
      (part, &mut self.source)
   }

   fn heading(&self) -> String {
      let Some(bestiary) = self.source.bestiary() else {
         return self.source.why().to_string();
      };
      let data = bestiary.document().data();
      let count = |list: &str| data.entries(list).len();
      let battle = bestiary.battle_path().ok().flatten();
      let battle = battle.and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
      format!(
         "{}: {} entries, {} dexes, {} parameters, {} areas; species from {}",
         bestiary.file_name(),
         count("entries"),
         count("dexes"),
         count("parameters"),
         count("areas"),
         battle.as_deref().unwrap_or("(no battle data)")
      )
   }

   fn header(&self) -> Element {
      let mut header = vec![Element::text("heading", self.heading())];

      match self.source.bestiary() {
         Some(bestiary) => {
            if bestiary.habitat_name().is_none() {
               header.push(Element::button(
                  "add_habitat",
                  "Add habitat function",
                  "The areas each entry's species appears in, from the world's encounter tables",
               ));
            }

            if bestiary.held_items_name().is_none() {
               header.push(Element::button(
                  "add_held_items",
                  "Add held items function",
                  "Each entry's unowned held items, from its species in the battle data",
               ));
            }
         }
         None => {
            let create = Element::button(
               "create",
               "New bestiary...",
               "A bestiary for this game: an entry per species, one dex, the habitat function",
            );
            header.push(create.when(self.source.has_game()));
         }
      }

      header.extend(self.added.import_menu(self.source.bestiary().is_some()));

      Element::group(Kind::Row, "header", header)
   }
}

/// What the compiler and the plugins' checks find, or that nothing is wrong.
fn problems(bestiary: &Bestiary, added: &Added) -> Element {
   let mut found = bestiary.diagnostics();
   found.extend_from_slice(added.findings());

   if found.is_empty() {
      return Element::note("problems", "The bestiary compiles.");
   }

   let mut lines: Vec<String> = found
      .iter()
      .take(MAX_PROBLEMS)
      .map(|finding| {
         let source = match finding.source.as_str() {
            "" => String::new(),
            source => format!(" [{source}]"),
         };
         format!("{}: {}{source}", finding.severity.text(), finding.message)
      })
      .collect();

   if found.len() > MAX_PROBLEMS {
      lines.push(format!("... and {} more", found.len() - MAX_PROBLEMS));
   }

   Element::problem("problems", lines.join("\n"))
}

impl Panel for BestiaryPanel {
   fn id(&self) -> &'static str {
      "bestiary"
   }

   fn title(&self) -> &'static str {
      "Bestiary"
   }

   fn desk(&self) -> &Desk {
      &self.source.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.source.desk
   }

   fn form(&self) -> Element {
      let mut page = vec![self.header()];

      if let Some(bestiary) = self.source.bestiary() {
         let show = |id: &str, title: &str, form: &dyn Fn() -> Element| {
            let inside = if id == self.current {
               vec![form()]
            } else {
               Vec::new()
            };
            let mut shown = Element::group(Kind::Column, format!("{TAB}{id}"), inside).growing();
            shown.label = title.to_string();
            shown
         };
         let own = self.tabs().into_iter();
         let own = own.map(|part| show(part.id(), part.title(), &|| part.form(&self.source, bestiary)));
         let added = self.added.tabs();
         let added = added.map(|view| {
            show(&view.panel().id, &view.panel().title, &|| {
               Added::form(&self.source, view)
            })
         });
         let tabs = Element::group(Kind::Tabs, "tabs", own.chain(added).collect());
         page.push(tabs.with_value(format!("{TAB}{}", self.current)).growing());
         page.push(problems(bestiary, &self.added));
      }

      Element::group(Kind::Column, "bestiary_page", page)
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, input.text()) {
         ("tabs", Some(tab)) => self.current = tab.strip_prefix(TAB).unwrap_or(tab).to_string(),
         ("create", _) => self.source.create(),
         ("add_habitat", _) => {
            self.source.run("Add habitat function", |bestiary| {
               bestiary.add_function(DEFAULT_HABITAT, HABITAT_KIND)
            });
         }
         ("add_held_items", _) => {
            self.source.run("Add held items function", |bestiary| {
               bestiary.add_function(DEFAULT_HELD_ITEMS, HELD_ITEMS_KIND)
            });
         }
         _ if self.added.press(&mut self.source, id, &input) => {}
         _ => match self.front() {
            (Some(part), source) => part.input(source, id, input),
            (None, _) => self.added.input(&mut self.source, &self.current, id, &input),
         },
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      if self.added.answer(&mut self.source, id, answer) {
         return;
      }

      if let (Some(part), source) = self.front() {
         part.answer(source, id, answer);
      }
   }

   fn refresh(&mut self) {
      self.source.resolve();
      let Some(bestiary) = self.source.bestiary().cloned() else {
         return;
      };

      if let (Some(part), source) = self.front() {
         part.refresh(source, &bestiary);
      }

      self.added.refresh(&bestiary);
   }

   fn shown(&mut self) {
      self.is_shown = true;
      self.refresh();
   }

   fn hidden(&mut self) {
      self.is_shown = false;
   }

   fn document(&self) -> Option<DocumentRef> {
      let bestiary = || Some(self.source.bestiary()?.document().clone());
      let added = self.added.document(&self.current);
      added.or_else(|| self.source.desk.last_edited()).or_else(bestiary)
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      (id == habitat::MAP).then_some(&mut self.habitat.map as &mut dyn Canvas)
   }

   fn hover_elements(&self) -> Vec<Element> {
      if self.current == self.habitat.id() {
         vec![self.habitat.hovered()]
      } else {
         Vec::new()
      }
   }

   fn is_moving(&self) -> bool {
      self.is_shown && self.current == self.habitat.id() && self.habitat.is_moving()
   }

   fn tick(&mut self, _now: u64) {
      self.habitat.map.draw_some();
   }
}

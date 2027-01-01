//! What the Bestiary's tabs share: the bestiary of the open world's game, its changes and what they say.

use std::rc::Rc;

use crate::bestiary::{Bestiary, Holder, ItemKind, NewBestiary, bestiary_path};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::studio::form::{Element, Input, Row};
use crate::studio::page::Answer;
use crate::studio::worlds::Desk;
use crate::worlds::game_file::game_of;

/// Why nothing can be done while the game names no bestiary.
const NO_BESTIARY: &str = "the game names no bestiary (New bestiary... makes one)";

/// Names of the battle a bestiary is about.
#[derive(Default)]
struct BattleNames {
   /// What the bestiary was made of when they were read.
   key: String,
   species: Vec<String>,
   moves: Vec<String>,
}

/// The bestiary the tabs show, and the desk they work at.
pub struct Source {
   /// The World page's desk.
   pub desk: Desk,
   bestiary: Option<Rc<Bestiary>>,
   /// Why there is no bestiary.
   why: Option<String>,
   names: BattleNames,
}

impl Source {
   /// A desk without a bestiary yet: [`Source::resolve`] finds it.
   pub fn new(desk: Desk) -> Self {
      Self {
         desk,
         bestiary: None,
         why: None,
         names: BattleNames::default(),
      }
   }

   /// The bestiary.
   pub fn bestiary(&self) -> Option<&Rc<Bestiary>> {
      self.bestiary.as_ref()
   }

   /// Why there is no bestiary.
   pub fn why(&self) -> &str {
      self.why.as_deref().unwrap_or_default()
   }

   /// The battle's species; none when they cannot be read.
   pub fn species(&self) -> &[String] {
      &self.names.species
   }

   /// The battle's moves; none when they cannot be read.
   pub fn moves(&self) -> &[String] {
      &self.names.moves
   }

   fn is_same(&self, bestiary: &Bestiary) -> bool {
      let documents = self.desk.world.documents();
      let is_open = |path| documents.iter().any(|open| open.path() == path);
      let named = bestiary_path(bestiary.project()).ok().flatten();
      named.is_some_and(|path| path == bestiary.document().path())
         && is_open(bestiary.document().path())
         && is_open(bestiary.project().path())
   }

   /// Finds the bestiary of the world's game, again when the project names another one.
   pub fn resolve(&mut self) {
      if !self.bestiary.as_ref().is_some_and(|known| self.is_same(known)) {
         match Bestiary::for_world(&self.desk.world) {
            Ok(found) => {
               self.why = found.is_none().then(|| NO_BESTIARY.to_string());
               self.bestiary = found.map(Rc::new);
            }
            Err(problem) => {
               self.why = Some(problem.to_string());
               self.bestiary = None;
            }
         }
      }

      let Some(bestiary) = &self.bestiary else {
         return;
      };
      let key = bestiary.key();

      if key != self.names.key {
         self.names = BattleNames {
            species: bestiary.species_names().unwrap_or_default(),
            moves: bestiary.move_names(),
            key,
         };
      }
   }

   /// Whether the world is in a game a bestiary can be made for.
   pub fn has_game(&self) -> bool {
      game_of(self.desk.world.file().path()).is_some()
   }

   /// Says why an action did nothing: there is no bestiary, or what it needs is not chosen.
   pub fn explain(&mut self, action: &str, missing: &str) {
      if self.bestiary.is_none() {
         let why = self.why().to_string();
         self.desk.say(format!("{action}: {why}"));
      } else {
         self.desk.explain(action, missing);
      }
   }

   /// Tells that what was typed for an action cannot be read.
   pub fn typed<T>(&mut self, action: &str, value: Outcome<T>) -> Option<T> {
      value
         .inspect_err(|problem| self.desk.say(format!("{action}: {problem}")))
         .ok()
   }

   /// Changes the bestiary as one undo step. A refusal is told; so is a change that changes nothing.
   pub fn run<T>(&mut self, label: &str, change: impl FnOnce(&Bestiary) -> Outcome<T>) -> Option<T> {
      let Some(bestiary) = self.bestiary.clone() else {
         self.explain(label, "");
         return None;
      };
      let document = bestiary.document();
      let revision = document.revision();
      self.desk.follow(document);
      let result = self.desk.attempt(label, || bestiary.step(label, change))?;

      if document.revision() == revision {
         self.desk.say(format!("{label}: nothing to change"));
      }

      Some(result)
   }

   /// Makes a bestiary for the world's game: an entry for each species, one dex, the habitat function.
   pub fn create(&mut self) {
      const TITLE: &str = "New bestiary";
      let world = Rc::clone(&self.desk.world);
      let Some((_, folder)) = game_of(world.file().path()) else {
         self.desk.say(format!(
            "{TITLE}: the world is in no game (no reference/project.json names it)"
         ));
         return;
      };
      let holder = Holder {
         workspace: world.workspace().clone(),
         owner: world.owner().clone(),
      };
      let project = folder.join("reference").join("project.json");
      let made = self.desk.attempt(TITLE, || {
         Bestiary::create(&project, Some(world), holder, &NewBestiary::default())
      });

      if let Some(made) = made {
         self.desk.follow(made.project());
         self.desk.say(format!(
            "New bestiary {} (unsaved: Save all writes it and project.json)",
            made.file_name()
         ));
         self.bestiary = Some(Rc::new(made));
         self.why = None;
      }
   }
}

/// A tab of the Bestiary.
pub trait Part {
   /// What the page calls it.
   fn id(&self) -> &'static str;

   /// What the user reads.
   fn title(&self) -> &'static str;

   /// Everything it shows.
   fn form(&self, source: &Source, bestiary: &Bestiary) -> Element;

   /// Takes what the user did with an element.
   fn input(&mut self, source: &mut Source, id: &str, input: Input);

   /// Takes the answer to a question.
   fn answer(&mut self, _source: &mut Source, _id: &str, _answer: &Answer) {}

   /// Follows what changed: what is chosen may be gone.
   fn refresh(&mut self, source: &Source, bestiary: &Bestiary);
}

/// Keeps a chosen name while it is there, else takes the first.
pub fn keep_or_first(chosen: &mut String, names: &[String]) {
   if !names.contains(chosen) {
      *chosen = names.first().cloned().unwrap_or_default();
   }
}

/// A list of names.
pub fn name_rows(id: &str, chosen: &str, names: &[String]) -> Element {
   Element::rows(
      id,
      chosen,
      names.iter().map(|name| Row::new(name, [name])).collect(),
   )
   .growing()
}

/// The entries with their species.
pub fn entry_rows(id: &str, chosen: &str, bestiary: &Bestiary) -> Element {
   let entries = bestiary.items(ItemKind::Entry);
   let row = |entry: &Json| {
      let key = text_of(entry, "key");
      let species = text_of(entry, "species");
      let shown = if species.is_empty() {
         key.clone()
      } else {
         format!("{key}  ({species})")
      };
      Row::new(key, [shown])
   };
   Element::rows(id, chosen, entries.iter().map(row).collect()).growing()
}

/// A value of an item as text; empty when it has none.
pub fn text_of(item: &Json, key: &str) -> String {
   item.given(key).map(plain).unwrap_or_default()
}

/// The names in a list of an item, joined.
pub fn joined_names(item: &Json, key: &str) -> String {
   let names: Vec<String> = item.entries(key).iter().map(plain).collect();
   names.join(", ")
}

//! Panels of records with names: a list of them beside the chosen one's form, and the buttons under both.

use super::named_table::{NamedTable, TableAction};
use crate::battle::BattleProject;
use crate::error::Outcome;
use crate::studio::battle::{Desk, LIST_WIDTH, column};
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Answer;

const LIST: &str = "records";

/// The question for a new record.
const ASK_NEW: &str = "add";

/// How the records of a panel are changed.
pub struct RecordActions {
   /// What one is called.
   pub word: &'static str,
   /// The question for a new one's name.
   pub ask: &'static str,
   /// Adds one at a place.
   pub add: fn(&BattleProject, &str, Option<i64>) -> Outcome<()>,
   /// Removes one.
   pub remove: fn(&BattleProject, &str) -> Outcome<()>,
   /// Renames one, with everything that follows.
   pub rename: fn(&BattleProject, &str, &str) -> Outcome<()>,
   /// Moves one some places further.
   pub step: fn(&BattleProject, &str, isize) -> Outcome<()>,
}

/// The list of a panel's records.
pub struct NamedList {
   actions: RecordActions,
   table: NamedTable,
   names: Vec<String>,
}

impl NamedList {
   /// A list; `tips` say what the buttons do.
   pub fn new(actions: RecordActions, tips: [&'static str; 5]) -> Self {
      Self {
         table: NamedTable::new(actions.word, tips),
         actions,
         names: Vec::new(),
      }
   }

   /// Follows the names there are.
   pub fn refresh(&mut self, names: Vec<String>) {
      self.table.follow(&names);
      self.names = names;
   }

   /// The chosen record.
   pub fn chosen(&self) -> Option<&str> {
      self.table.chosen()
   }

   /// Chooses a record. Tells whether it is there.
   pub fn choose(&mut self, name: &str) -> bool {
      let is_there = self.names.iter().any(|own| own == name);

      if is_there {
         self.table.choose(name);
      }

      is_there
   }

   /// The list, the chosen record's form beside it, and the buttons.
   pub fn form(&self, form: Vec<Element>) -> [Element; 2] {
      let rows = self.names.iter().map(|name| Row::new(name, [name])).collect();
      let list = Element::rows(LIST, self.table.chosen_text(), rows).growing();
      let parts = vec![
         column("list", vec![list]).wide(LIST_WIDTH),
         Element::group(Kind::Scroll, "form", form).growing(),
      ];
      [
         Element::group(Kind::Split, "split", parts).growing(),
         self.table.buttons(),
      ]
   }

   /// Adds a record after the chosen one.
   pub fn add_with(
      &mut self,
      desk: &mut Desk,
      name: &str,
      add: impl FnOnce(&BattleProject, &str, Option<i64>) -> Outcome<()>,
   ) {
      let place = self.table.place_after(&self.names);
      let label = format!("Add {}", self.actions.word);

      if desk.edit(&label, |project| add(project, name, place)).is_some() {
         self.table.choose(name.trim());
      }
   }

   fn act(&mut self, desk: &mut Desk, action: TableAction) {
      let RecordActions {
         word,
         ask,
         remove,
         rename,
         step,
         ..
      } = self.actions;

      match action {
         TableAction::Add => desk.ask_name(ASK_NEW, &format!("Add {word}"), ask, ""),
         TableAction::Remove(name) => {
            desk.edit(&format!("Remove {word}"), |project| remove(project, &name));
         }
         TableAction::Rename(old, new) => {
            let renamed = desk.edit(&format!("Rename {word}"), |project| rename(project, &old, &new));

            if renamed.is_some() {
               self.table.choose(new);
            }
         }
         TableAction::Move(name, distance) => {
            desk.edit(&format!("Move {word}"), |project| step(project, &name, distance));
         }
      }
   }

   /// Takes what the user did with the list or a button. Tells whether it was one of them.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      if let Some(action) = self.table.input(desk, LIST, id, input) {
         self.act(desk, action);
         return true;
      }

      id == LIST || id == "rename"
   }

   /// Takes the answer to one of its questions.
   pub fn answer(&mut self, desk: &mut Desk, id: &str, answer: &Answer) {
      if id == ASK_NEW {
         let add = self.actions.add;
         self.add_with(desk, answer.value("name").unwrap_or_default(), add);
      } else if let Some(action) = self.table.answer(id, answer) {
         self.act(desk, action);
      }
   }
}

/// What names the chosen record, as panels tell it.
pub fn used_by(name: &str, users: &[String]) -> Element {
   let users = if users.is_empty() {
      "nothing".to_string()
   } else {
      users.join(", ")
   };
   Element::note("used_by", format!("{name} is used by: {users}"))
}

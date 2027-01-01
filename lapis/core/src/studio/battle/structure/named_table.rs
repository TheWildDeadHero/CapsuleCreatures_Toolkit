//! A table of things with names and the buttons under it, as many panels of the structure have one: add, remove,
//! rename, up, down.

use crate::studio::battle::{Desk, row};
use crate::studio::form::{Element, Input};
use crate::studio::page::Answer;

/// The button for another name, and the question it asks.
pub const RENAME: &str = "rename";

/// The buttons' words and what they do.
const BUTTONS: [(&str, &str); 5] = [
   ("add", "Add..."),
   ("remove", "Remove"),
   (RENAME, "Rename..."),
   ("up", "Up"),
   ("down", "Down"),
];

/// What the user wants of the things.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableAction {
   /// Another one.
   Add,
   /// One less.
   Remove(String),
   /// Another name for one: the old and the new one.
   Rename(String, String),
   /// One some places further.
   Move(String, isize),
}

/// The chosen row of a table and its buttons.
pub struct NamedTable {
   /// What one of the things is called.
   word: &'static str,
   /// What each button does, in their order.
   tips: [&'static str; 5],
   /// The buttons that are not there.
   left_out: &'static [&'static str],
   chosen: Option<String>,
}

impl NamedTable {
   /// A table of things.
   pub fn new(word: &'static str, tips: [&'static str; 5]) -> Self {
      Self {
         word,
         tips,
         left_out: &[],
         chosen: None,
      }
   }

   /// The table without some buttons: names are typed in the table, or new ones in fields of their own.
   pub fn without(mut self, buttons: &'static [&'static str]) -> Self {
      self.left_out = buttons;
      self
   }

   /// The name of the chosen one.
   pub fn chosen(&self) -> Option<&str> {
      self.chosen.as_deref()
   }

   /// The name of the chosen one, or nothing's.
   pub fn chosen_text(&self) -> String {
      self.chosen.clone().unwrap_or_default()
   }

   /// Chooses one.
   pub fn choose(&mut self, name: impl Into<String>) {
      self.chosen = Some(name.into());
   }

   /// Chooses the first one when the chosen one is gone.
   pub fn follow(&mut self, names: &[String]) {
      let is_there = self.chosen.as_ref().is_some_and(|chosen| names.contains(chosen));

      if !is_there {
         self.chosen = names.first().cloned();
      }
   }

   /// The place a new one goes: after the chosen one, or the end.
   pub fn place_after(&self, names: &[String]) -> Option<i64> {
      let place = names.iter().position(|name| Some(name) == self.chosen.as_ref())?;
      Some(place as i64 + 1)
   }

   /// The buttons.
   pub fn buttons(&self) -> Element {
      let button = |((id, label), tip): ((&str, &str), &str)| {
         Element::button(id, label, tip).when(id == "add" || self.chosen.is_some())
      };
      let buttons = BUTTONS
         .into_iter()
         .zip(self.tips)
         .filter(|((id, _), _)| !self.left_out.contains(id));
      row("buttons", buttons.map(button).collect())
   }

   /// A new name for one, unless it is none or the old one.
   pub fn renamed(old: &str, new: &str) -> Option<TableAction> {
      let new = new.trim();
      (!new.is_empty() && new != old).then(|| TableAction::Rename(old.to_string(), new.to_string()))
   }

   /// Takes a choice in the table called `table` and the buttons. Gives what to do.
   pub fn input(&mut self, desk: &mut Desk, table: &str, id: &str, input: &Input) -> Option<TableAction> {
      if let (true, Input::Value(name)) = (id == table, input) {
         self.chosen = Some(name.clone()).filter(|name| !name.is_empty());
         return None;
      }

      if id == "add" {
         return Some(TableAction::Add);
      }

      let chosen = self.chosen.clone()?;

      match id {
         "remove" => Some(TableAction::Remove(chosen)),
         "up" => Some(TableAction::Move(chosen, -1)),
         "down" => Some(TableAction::Move(chosen, 1)),
         RENAME => {
            desk.ask_name(RENAME, &format!("Rename {}", self.word), "New name:", &chosen);
            None
         }
         _ => None,
      }
   }

   /// Takes the answer to the question for a new name.
   pub fn answer(&self, id: &str, answer: &Answer) -> Option<TableAction> {
      let old = self.chosen.as_deref().filter(|_| id == RENAME)?;
      Self::renamed(old, answer.value("name")?)
   }
}

/// How much of what the platforms hold is used.
pub fn budget_text(id: &str, text: impl Into<String>, is_over: bool) -> Element {
   if is_over {
      Element::problem(id, text)
   } else {
      Element::text(id, text)
   }
}

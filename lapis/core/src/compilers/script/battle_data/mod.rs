//! What scripts read of a game's battle data: the names their statements use and the declarations it adds to them.
//! The battle compiler checks the rest.

use std::path::Path;

use super::super::field_placeholders::RecordRoles;
use super::language::index_in;
use super::settings::RECORD_LAYOUT_KEY;
use super::world_data::StateName;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray};
use crate::refuse;

mod combinations;
mod field_rules;
mod keys;
mod layout;
mod layout_file;
mod reading;
mod systems;

pub use combinations::{CombineMethod, combine_methods};
pub use field_rules::{FieldAction, FieldEffect, StepEffect, field_actions, field_effects, step_effects};
pub use field_rules::{LAST_OUTCOME, MAX_AMOUNT, TARGETS};
pub use keys::{BATTLE_SCHEMA, STRUCTURE_KEY, STRUCTURE_SCHEMA};
pub use layout::record_roles;
pub use layout_file::load_layout_file;
pub use reading::{file_name, read_battle};
pub use systems::{CALL_EVENTS, CallMethod, Calls, Eggs, calls, eggs};

/// What a nursery's own expressions call the record it holds.
pub const NURSERY_RECORD: &str = "held";

/// What the expressions of the contact lists and call methods call the contact and the caller.
pub const CALL_RECORDS: [&str; 2] = ["callee", "caller"];

/// What the scripts of a game read of its battle.
#[derive(Clone, Debug, Default)]
pub struct BattleData {
   /// The roles of its creature records.
   pub roles: RecordRoles,
   /// The items' names; an item's number is its place and one.
   pub items: Vec<Option<String>>,
   /// The shops' names.
   pub shops: Vec<Option<String>>,
   /// The timed field effects.
   pub field_effects: Vec<FieldEffect>,
   /// The field actions.
   pub field_actions: Vec<FieldAction>,
   /// The combination methods.
   pub combine_methods: Vec<CombineMethod>,
   /// The step effects.
   pub step_effects: Vec<StepEffect>,
   /// The eggs and nurseries.
   pub eggs: Eggs,
   /// The contact lists and the methods that call them.
   pub calls: Calls,
   /// Every expression that may read a flag or a variable, the field actions' first.
   pub expressions: Vec<String>,
}

impl BattleData {
   /// Reads a battle manifest and its structure.
   pub fn load(path: &Path) -> Outcome<Self> {
      let shown_path = path.display();
      let about =
         |what: &str, e: StudioError| StudioError::new(format!("cannot read {what} {shown_path}: {e}"));
      let (battle, structure) = read_battle(path).map_err(|e| about("battle manifest", e))?;
      let file = file_name(&structure);
      let methods = battle.given("combine_methods");
      let mut data = Self {
         roles: record_roles(&battle, &format!("{file}: monster_layout"))?,
         items: names_of(&battle, "items"),
         shops: names_of(&battle, "shops"),
         field_effects: field_effects(battle.given("field_effects"), &file)
            .map_err(|e| about("the field effects of", e))?,
         field_actions: field_actions(battle.given("field_actions"), &file)
            .map_err(|e| about("the field actions of", e))?,
         combine_methods: combine_methods(methods, &file)
            .map_err(|e| about("the combination methods of", e))?,
         step_effects: step_effects(&battle, &file).map_err(|e| about("the step effects of", e))?,
         eggs: eggs(&battle, &file).map_err(|e| about("the eggs of", e))?,
         calls: calls(&battle, &file).map_err(|e| about("the calls of", e))?,
         expressions: Vec::new(),
      };
      let actions = data
         .field_actions
         .iter()
         .map(|action| action.requires.clone().unwrap_or_default());
      data.expressions = actions
         .chain(combinations::expressions(methods))
         .chain(systems::nursery_expressions(&battle))
         .chain(systems::call_expressions(&battle))
         .collect();
      Ok(data)
   }
}

impl BattleData {
   /// The flags and variables the expressions read, in the order they first appear.
   pub fn references(&self) -> Vec<StateName> {
      state_references(self.expressions.iter().map(String::as_str))
   }
}

/// The flags and variables some expressions read (`flag.NAME`, `var.NAME`), in the order they first appear.
pub fn state_references<'t>(expressions: impl IntoIterator<Item = &'t str>) -> Vec<StateName> {
   let mut found = Vec::new();
   let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';

   for text in expressions {
      let mut start = 0;

      while let Some(dot) = text[start..].find('.').map(|at| start + at) {
         start = dot + 1;
         let kind = ["flag", "var"].into_iter().find(|kind| {
            text[..dot]
               .strip_suffix(kind)
               .is_some_and(|before| !before.ends_with(|c: char| is_part(c) || c == '.'))
         });
         let rest = &text[start..];
         let name = &rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())];
         let is_name = !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit());

         if let Some(kind) = kind.filter(|_| is_name) {
            let reference = (kind == "flag", name.to_string());

            if !found.contains(&reference) {
               found.push(reference);
            }
         }
      }
   }

   found
}

/// Reads the roles of the creature records of a battle manifest.
pub fn load_record_roles(path: &Path) -> Outcome<RecordRoles> {
   let (battle, structure) = read_battle(path).map_err(|e| {
      StudioError::new(format!(
         "cannot read battle manifest {}: {}",
         path.display(),
         e.message()
      ))
   })?;
   record_roles(&battle, &format!("{}: monster_layout", file_name(&structure)))
}

/// The roles of the creature records of a scripts manifest: those of its battle, or of the record layout a game
/// without battle data names. Nothing when it names neither.
pub fn named_record_roles(manifest: &Json, folder: &Path) -> Outcome<Option<RecordRoles>> {
   if let Some(battle) = manifest.text("battle") {
      return load_record_roles(&folder.join(battle)).map(Some);
   }

   match manifest.text(RECORD_LAYOUT_KEY) {
      Some(layout) => load_layout_file(&folder.join(layout)).map(Some),
      None => Ok(None),
   }
}

/// The names of a battle manifest's entries of a list.
pub fn names_of(battle: &Json, key: &str) -> Vec<Option<String>> {
   battle
      .entries(key)
      .iter()
      .filter(|entry| entry.as_object().is_some())
      .map(|entry| entry.text("name").map(str::to_string))
      .collect()
}

/// The place of a name in a list with nameless entries.
pub fn place_of(names: &[Option<String>], name: &str) -> Option<usize> {
   names.iter().position(|known| known.as_deref() == Some(name))
}

/// Whether a text is a lower-case identifier.
fn is_lower_name(text: &str) -> bool {
   text.starts_with(|c: char| c.is_ascii_lowercase())
      && text
         .chars()
         .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A record's own name.
fn own_name(record: &Json, seen: &[String], at: &str) -> Outcome<String> {
   match record.text("name") {
      Some(name) if is_lower_name(name) && !seen.iter().any(|known| known == name) => Ok(name.to_string()),
      _ => refuse!("{at}: needs a name of its own (a lower-case identifier)"),
   }
}

/// A text of 1 to `most` letters.
fn is_short(value: Option<&Json>, most: usize) -> Option<&str> {
   value
      .and_then(Json::as_text)
      .filter(|text| (1..=most).contains(&text.chars().count()))
}

/// A record's label: its name when it gives none.
fn label(record: &Json, name: &str, most: usize, at: &str) -> Outcome<String> {
   if !record.has("label") && name.chars().count() <= most {
      return Ok(name.to_string());
   }

   match is_short(record.get("label"), most) {
      Some(label) => Ok(label.to_string()),
      None => refuse!("{at}.label: 1 to {most} letters"),
   }
}

/// A list of at most some records; none when it is missing.
fn records<'a>(value: Option<&'a Json>, most: usize, message: &str) -> Outcome<&'a [Json]> {
   match value {
      None => Ok(&[]),
      Some(value) => value
         .as_array()
         .filter(|list| list.len() <= most)
         .map(JsonArray::as_slice)
         .ok_or_else(|| StudioError::new(message)),
   }
}

/// The place of a word a record gives, or of its default.
fn word(record: &Json, key: &str, words: &[&str], default: Option<&str>, at: &str) -> Outcome<usize> {
   let given = if record.has(key) {
      record.text(key)
   } else {
      default
   };

   match given.and_then(|word| index_in(words, word)) {
      Some(index) => Ok(index),
      None => refuse!("{at}.{key}: one of {}", words.join(", ")),
   }
}

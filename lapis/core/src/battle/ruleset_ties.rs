//! What the ruleset needs of the rest of the battle: a type, a stage or a condition a pipeline names has to stay
//! while it does, also when the battle has other problems.

use std::collections::HashMap;

use super::blank::{NEW_POWER, NEW_RESOURCE_BASE, new_entry, new_structure};
use super::kinds::Kind;
use super::project::BattleProject;
use crate::compilers::battle::common::PERCENT;
use crate::compilers::battle::manifest::STRUCTURE_KEY;
use crate::compilers::battle::texts::{MESSAGES, OPTIONAL_MESSAGES};
use crate::error::Outcome;
use crate::json::{Json, JsonObject};
use crate::refuse;

/// Keys of the content that stay as they are.
const KEPT_KEYS: [&str; 4] = ["schema", "id", "ruleset", STRUCTURE_KEY];

/// Lists of the structure whose records only keep their names; the rest is a new entry's.
const RECORD_LISTS: [&str; 5] = [
   "statuses",
   "weathers",
   "volatiles",
   "side_conditions",
   "field_conditions",
];

/// Keys of the structure the ruleset does not need.
const DROPPED_KEYS: [&str; 2] = ["terms", "passive_slots"];

/// Keys of the structure that become those of a new one.
const RENEWED_KEYS: [&str; 3] = ["formats", "learn", "exp_policy"];

/// Fields of a move that pipelines read, with a plain value.
const MOVE_FIELDS: [(&str, i64); 3] = [("power", NEW_POWER), ("accuracy", PERCENT), ("crit_stage", 0)];

/// The least content that still tells whether the ruleset fits. With `is_plain`, the moves' numbers and the
/// messages are plain ones too.
fn least_content(content: &Json, structure: &Json, is_plain: bool) -> Json {
   let mut out = JsonObject::new();

   for key in KEPT_KEYS {
      out.extend(content.get(key).map(|value| (key.to_string(), value.clone())));
   }

   let named = |entry: &Json| entry.text("name").map(str::to_string);
   let types: Vec<String> = content.entries("types").iter().filter_map(named).collect();
   let plain_type = |name: &String| Json::object([("name", name.as_str().into()), ("color", 0.into())]);
   out.insert("types".to_string(), Json::array(types.iter().map(plain_type)));
   let resources = structure.entries("resources").iter();
   let bases: Vec<&str> = resources
      .filter(|resource| resource.text("scope") == Some("move"))
      .filter_map(|resource| resource.text("base"))
      .collect();
   let least_move = |entry: &Json| {
      let mut least = Json::object([("name", entry.text("name")?.into())]);
      let own = entry
         .text("type")
         .filter(|own| types.iter().any(|name| name == own));

      if let Some(kind) = own.or(types.first().map(String::as_str)) {
         least.set("type", kind);
      }

      if let Some(category) = entry.text("category") {
         least.set("category", category);
      }

      for (key, plain) in MOVE_FIELDS {
         if let Some(value) = entry.get(key) {
            least.set(key, if is_plain { plain.into() } else { value.clone() });
         }
      }

      for base in &bases {
         let own = entry.get(base).filter(|_| !is_plain).cloned();
         least.set(base, own.unwrap_or(NEW_RESOURCE_BASE.into()));
      }

      Some(least)
   };
   let moves = content.entries("moves").iter().filter_map(least_move);
   out.insert("moves".to_string(), Json::Array(moves.collect()));
   let messages = content
      .get("messages")
      .filter(|messages| messages.as_object().is_some());
   let messages = match messages {
      Some(messages) if !is_plain => messages.clone(),
      _ => {
         let engine = MESSAGES
            .into_iter()
            .filter(|name| !OPTIONAL_MESSAGES.contains(name));
         let own = messages
            .and_then(Json::as_object)
            .into_iter()
            .flat_map(JsonObject::keys);
         let names = engine.chain(own.map(String::as_str));
         Json::Object(names.map(|name| (name.to_string(), name.into())).collect())
      }
   };
   out.insert("messages".to_string(), messages);
   Json::Object(out)
}

/// The least structure that still tells whether the ruleset fits.
fn least_structure(structure: &Json) -> Json {
   let mut out = structure.clone();
   let new = new_structure();

   for key in RECORD_LISTS {
      if let Some(records) = out.list_mut(key) {
         let blank = Kind::from_key(key).map_or(Json::Object(JsonObject::new()), new_entry);
         let least = |record: &Json| Some(blank.clone().with(&[("name", record.text("name")?.into())]));
         let mut least: Vec<Json> = records.iter().filter_map(least).collect();
         std::mem::swap(records, &mut least);
      }
   }

   for key in DROPPED_KEYS {
      out.remove(key);
   }

   for key in RENEWED_KEYS {
      if let Some(value) = new.get(key) {
         out.set(key, value.clone());
      }
   }

   out
}

impl BattleProject {
   /// What is wrong with the ruleset as it is now, whatever else keeps the battle from compiling.
   pub fn ruleset_problem(&self) -> Option<String> {
      let error = self.error_now()?;
      let ruleset = self.ruleset().path().file_name().unwrap_or_default();
      let prefix = format!("{}:", ruleset.to_string_lossy());

      if error.starts_with(&prefix) {
         return Some(error);
      }

      let own = self.structure().data().clone();
      let least = least_structure(&own);

      for (is_plain, structure) in [(false, &own), (true, &own), (true, &least)] {
         let content = least_content(&self.battle().data(), structure, is_plain);
         let replaced = HashMap::from([
            (self.structure().path().to_path_buf(), structure.clone()),
            (self.battle().path().to_path_buf(), content),
         ]);

         match self.compile_with(None, &replaced, &mut Vec::new()) {
            Ok(_) => return None,
            Err(error) if error.message().starts_with(&prefix) => return Some(error.message().to_string()),
            Err(_) => {}
         }
      }

      None
   }

   /// Refuses a change that left the ruleset with a problem it did not have before.
   pub fn check_ruleset_kept(&self, what: &str, before: Option<&str>) -> Outcome<()> {
      match self.ruleset_problem() {
         Some(after) if Some(after.as_str()) != before => {
            refuse!("{what} is still needed by the ruleset: {after}")
         }
         _ => Ok(()),
      }
   }
}

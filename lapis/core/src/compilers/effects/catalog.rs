//! The names effect logic can use, with their numbers: a battle's lists.

use indexmap::{IndexMap, IndexSet};

use super::hooks::{CONDITION_KINDS, POINTS, owner_list};
use super::messages::SourceError;
use super::primitives::{MAX_COUNTERS, MAX_ID16, MAX_WORDS};
use super::references::{COMBINE_ITEMS_LIST, U8_MAX, U16_MAX};
use crate::compilers::ruleset::Range;
use crate::json::{Json, repr_text};

/// The lists a battle can have.
const LISTS: [&str; 34] = [
   "types",
   "categories",
   "statuses",
   "volatiles",
   "weathers",
   "side_conditions",
   "field_conditions",
   "moves",
   "items",
   "passives",
   "species",
   "stats",
   "stages",
   "move_flags",
   "tags",
   "texts",
   "messages",
   "cues",
   "roles",
   "species_fields",
   "move_fields",
   "points",
   "resources",
   "delayed_hits",
   "forms",
   "field_effects",
   "step_effects",
   "combine_methods",
   "combine_slots",
   COMBINE_ITEMS_LIST,
   "encounter_methods",
   "map_kinds",
   "battle_kinds",
   "times_of_day",
];

/// Returns an error about the battle's lists.
macro_rules! structure_error {
   ($($part:tt)*) => {
      return Err(SourceError::placeless(format!("structure: {}", format!($($part)*))))
   };
}

/// The names of a battle.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
   /// The number of every name, by list. A list the battle does not have is not here.
   ids: IndexMap<&'static str, IndexMap<String, i64>>,
   /// The lists as they were given.
   entries: IndexMap<&'static str, Vec<Json>>,
   /// The numbers of the volatiles that count.
   pub counters: IndexMap<String, i64>,
   /// The numbers of the volatiles that keep a word.
   pub words: IndexMap<String, i64>,
   /// The texts of a condition's own, by its kind and name.
   pub owner_texts: IndexMap<(String, String), IndexMap<String, i64>>,
   /// How long conditions last by themselves, by list and name.
   turns: IndexMap<(&'static str, String), i64>,
   /// The modifier points, with the range of their values.
   pub points: IndexMap<String, Range>,
   /// The numbers of the record roles.
   pub roles: IndexMap<String, i64>,
   /// Roles that are worked out when read.
   pub unstored_roles: IndexSet<String>,
}

/// The name of a list's entry: the entry itself or its `name`.
fn entry_name(entry: &Json) -> Option<&str> {
   entry.as_text().or_else(|| entry.text("name"))
}

/// A whole number; `true` and `false` count as 1 and 0.
fn whole(value: &Json) -> Option<i64> {
   value.as_integer().or(value.as_bool().map(i64::from))
}

impl Catalog {
   /// The names of a battle's lists. Every entry is a name, or an object with `name` and what the list keeps about
   /// it.
   pub fn new(structure: &Json) -> Result<Self, SourceError> {
      let mut catalog = Self::default();

      for list in LISTS {
         let Some(given) = structure.given(list) else {
            continue;
         };
         let Some(items) = given.as_array() else {
            structure_error!("{list} must be a list");
         };
         let mut ids = IndexMap::new();

         for (id, item) in items.iter().enumerate() {
            let Some(name) = entry_name(item) else {
               structure_error!("every {list} entry is a name or an object with \"name\"");
            };
            ids.insert(name.to_string(), id as i64);
         }

         catalog.entries.insert(list, items.clone());
         catalog.ids.insert(list, ids);
      }

      catalog.read_volatiles()?;
      catalog.read_conditions()?;
      catalog.read_points();
      catalog.read_roles();
      Ok(catalog)
   }

   /// The entries of a list.
   pub fn entries(&self, list: &str) -> &[Json] {
      self.entries.get(list).map_or(&[], Vec::as_slice)
   }

   /// Finds the volatiles that count or keep a word.
   fn read_volatiles(&mut self) -> Result<(), SourceError> {
      for volatile in self.entries.get("volatiles").into_iter().flatten() {
         let Some(name) = volatile.text("name") else {
            continue;
         };

         if volatile.get("counter").is_some_and(Json::is_true) {
            let id = self.counters.len() as i64;
            self.counters.insert(name.to_string(), id);
         }

         if volatile.get("word").is_some_and(Json::is_true) {
            let id = self.words.len() as i64;
            self.words.insert(name.to_string(), id);
         }
      }

      if self.counters.len() as i64 > MAX_COUNTERS || self.words.len() as i64 > MAX_WORDS {
         structure_error!("at most {MAX_COUNTERS} volatile counters and {MAX_WORDS} words");
      }

      Ok(())
   }

   /// Reads the conditions' own texts and how long they last.
   fn read_conditions(&mut self) -> Result<(), SourceError> {
      for kind in CONDITION_KINDS {
         let list = owner_list(kind).unwrap_or_default();

         for entry in self.entries.get(list).into_iter().flatten() {
            let Some(name) = entry.text("name") else {
               continue;
            };
            let shown = repr_text(name);
            let mut texts = IndexMap::new();

            if let Some(given) = entry.get("texts") {
               for (text, id) in given.as_object().into_iter().flatten() {
                  texts.insert(text.clone(), whole(id).unwrap_or(-1));
               }

               if given.as_object().is_none() || texts.values().any(|id| !(0..=MAX_ID16).contains(id)) {
                  structure_error!("{list} {shown}: texts must map names to text ids");
               }
            }

            if !texts.is_empty() {
               self
                  .owner_texts
                  .insert((kind.to_string(), name.to_string()), texts);
            }

            if let Some(turns) = entry.get("turns") {
               match whole(turns) {
                  Some(turns) if (0..=U8_MAX).contains(&turns) => {
                     self.turns.insert((list, name.to_string()), turns);
                  }
                  _ => structure_error!("{list} {shown}: turns must be 0-{U8_MAX}"),
               }
            }
         }
      }

      Ok(())
   }

   /// Reads the modifier points.
   fn read_points(&mut self) {
      let Some(entries) = self.entries.get("points") else {
         self.points = POINTS
            .iter()
            .map(|(name, range)| (name.to_string(), *range))
            .collect();
         return;
      };

      for entry in entries {
         let range = match entry.entries("range") {
            [low, high] => (
               low.as_integer().unwrap_or_default(),
               high.as_integer().unwrap_or_default(),
            ),
            _ => (0, U16_MAX),
         };
         let name = entry_name(entry).unwrap_or_default();
         self.points.insert(name.to_string(), range);
      }
   }

   /// Reads the record roles.
   fn read_roles(&mut self) {
      for (index, role) in self.entries.get("roles").into_iter().flatten().enumerate() {
         let name = entry_name(role).unwrap_or_default().to_string();

         if role.get("stored").and_then(Json::as_bool) == Some(false) {
            self.unstored_roles.insert(name.clone());
         }

         self
            .roles
            .insert(name, role.integer("id").unwrap_or(index as i64));
      }
   }

   /// Whether the battle has a list.
   pub fn has_list(&self, list: &str) -> bool {
      self.ids.contains_key(list)
   }

   /// How many names a list has.
   pub fn count(&self, list: &str) -> usize {
      self.ids.get(list).map_or(0, IndexMap::len)
   }

   /// The number of a name.
   pub fn lookup(&self, list: &str, name: &str) -> Option<i64> {
      self.ids.get(list)?.get(name).copied()
   }

   /// How long a condition lasts by itself; 0 when it is not said.
   pub fn default_turns(&self, list: &'static str, name: &str) -> i64 {
      self
         .turns
         .get(&(list, name.to_string()))
         .copied()
         .unwrap_or_default()
   }

   /// The inputs of the slots or item slots of combinations, by their names.
   pub fn slot_inputs(&self, list: &str) -> IndexMap<&str, Option<i64>> {
      self
         .entries(list)
         .iter()
         .filter_map(|slot| Some((slot.text("name")?, slot.integer("input"))))
         .collect()
   }
}

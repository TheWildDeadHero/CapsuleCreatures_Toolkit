//! The names of where a battle takes place: encounter methods, map kinds, battle kinds and times of day.

use std::collections::HashSet;

use super::common::{check_keys, joined, name_of, part};
use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr};
use crate::refuse;

/// The structure's key.
pub const CONTEXT_KEY: &str = "battle_context";

/// The list of times of day.
pub const TIMES_OF_DAY: &str = "times_of_day";

/// The list of encounter methods.
pub const ENCOUNTER_METHODS: &str = "encounter_methods";

/// The list of map kinds.
pub const MAP_KINDS: &str = "map_kinds";

/// The list of battle kinds.
pub const BATTLE_KINDS: &str = "battle_kinds";

/// Its lists.
pub const LISTS: [&str; 4] = [ENCOUNTER_METHODS, MAP_KINDS, BATTLE_KINDS, TIMES_OF_DAY];

/// Most names of each list.
const MOST_NAMES: [usize; 4] = [16, 254, 254, 254];

/// The transformation's context value that gives the times of day when the list is missing.
const TIME_OF_DAY_CONTEXT: &str = "time_of_day";

/// Whether a text can name something of the context.
pub fn is_context_name(name: &str) -> bool {
   name.starts_with(|c: char| c.is_ascii_alphabetic())
      && name
         .chars()
         .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ' '))
}

fn list(source: &Json, key: &str, most: usize, at: &str) -> Outcome<Json> {
   let at = format!("{at}.{key}");
   let Some(names) = source.get(key) else {
      return Ok(Json::Array(Vec::new()));
   };
   let Some(entries) = names.as_array().filter(|entries| entries.len() <= most) else {
      refuse!("{at}: a list of at most {most} names");
   };
   let mut seen = HashSet::new();
   let mut is_twice = false;

   for (index, name) in entries.iter().enumerate() {
      let Some(text) = name.as_text().filter(|text| is_context_name(text)) else {
         refuse!("{at}[{index}]: a name (a letter first), got {}", repr(name));
      };
      is_twice |= !seen.insert(text);
   }

   if is_twice {
      refuse!("{at}: a name is given twice");
   }

   Ok(names.clone())
}

/// The four lists. Without its own times of day a battle has those of the transformation's clock.
pub fn compile_context(source: &Json, contexts: &[Json], at: &str) -> Outcome<Json> {
   let at = format!("{at}: {CONTEXT_KEY}");

   if !source.is_null() {
      if source.as_object().is_none() {
         refuse!("{at}: an object of name lists ({})", LISTS.join(", "));
      }

      check_keys(source, &LISTS, &at)?;
   }

   let mut lists = JsonObject::new();

   for (key, most) in LISTS.into_iter().zip(MOST_NAMES) {
      lists.insert(key.to_string(), list(source, key, most, &at)?);
   }

   if !source.has(TIMES_OF_DAY)
      && let Some(clock) = contexts
         .iter()
         .find(|context| name_of(context) == TIME_OF_DAY_CONTEXT)
   {
      lists.insert(TIMES_OF_DAY.to_string(), part(clock, "values").clone());
   }

   Ok(Json::Object(lists))
}

/// Checks that the names a battle gives are its world's, in the world's order.
pub fn check_world(names: &Json, world: &Json, at: &str) -> Outcome<()> {
   for key in [ENCOUNTER_METHODS, MAP_KINDS] {
      let given = names.entries(key);
      let own = world.entries(key);

      if world.given(key).is_some() && !given.is_empty() && given != own {
         let shown =
            |names: &[Json], otherwise: &str| joined(names.iter().filter_map(Json::as_text), otherwise);
         refuse!(
            "{at}: the battle structure's {CONTEXT_KEY}.{key} ({}) must be the world's {key} in its order ({})",
            shown(given, ""),
            shown(own, "none")
         );
      }
   }

   Ok(())
}

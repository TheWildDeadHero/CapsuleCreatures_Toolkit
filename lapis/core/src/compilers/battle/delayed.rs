//! Hits that land some turns after the move.

use super::common::{NONE8, PERCENT, check_keys, flag_or, integer_or, name_of, position};
use super::texts::{MessageNames, message_position};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// What a delayed hit takes from the moment the move was used.
pub const AT_USE: [&str; 5] = ["stats", "stages", "level", "types", "target_defense"];

/// The rules of a delayed hit that are true or false; both are true when it does not say.
pub const HIT_FLAGS: [&str; 2] = ["typed", "crit"];

/// The message of a delayed hit that misses.
pub const DEFAULT_MISS_MESSAGE: &str = "missed";

/// Most delayed hits.
const MAX_DELAYED_HITS: usize = NONE8 as usize;

/// The keys of a delayed hit.
const KEYS: [&str; 6] = ["name", "at_use", "typed", "crit", "accuracy", "miss_message"];

/// Compiles the delayed hits.
pub fn compile_delayed_hits(entries: Option<&Json>, at: &str, messages: &MessageNames) -> Outcome<Vec<Json>> {
   let entries: &[Json] = match entries {
      None | Some(Json::Null) => &[],
      Some(Json::Array(entries)) if entries.len() <= MAX_DELAYED_HITS => entries,
      Some(_) => refuse!("{at}: delayed_hits must be a list of at most {MAX_DELAYED_HITS} records"),
   };
   let mut hits: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: delayed_hits[{index}]");
      check_keys(entry, &KEYS, &at)?;
      let is_free = |name: &&str| !name.is_empty() && hits.iter().all(|own| name_of(own) != *name);
      let Some(name) = entry.text("name").filter(is_free) else {
         refuse!("{at}: needs a name of its own");
      };
      let Some(at_use) = parts_at_use(entry) else {
         refuse!("{at}.at_use: a list of {} (each once)", AT_USE.join(", "));
      };
      let mut flags = 0;

      for (bit, key) in HIT_FLAGS.into_iter().enumerate() {
         flags |= i64::from(flag_or(entry, key, true, &at)?) << bit;
      }

      let accuracy = integer_or(entry, "accuracy", 0, (0, PERCENT), &format!("{at}.accuracy"))?;
      let missing = Json::from(DEFAULT_MISS_MESSAGE);
      let miss = entry.get("miss_message").unwrap_or(&missing);
      let Some(text) = miss.as_text() else {
         refuse!("{at}.miss_message: an engine message key");
      };
      let Some(missed) = message_position(messages, Some(miss)) else {
         refuse!(
            "{at}.miss_message: {} is not one of the battle's messages",
            repr_text(text)
         );
      };
      hits.push(Json::object([
         ("name", name.into()),
         ("at_use", at_use.into()),
         ("flags", flags.into()),
         ("accuracy", accuracy.into()),
         ("missed", missed.into()),
         ("miss_message", text.into()),
      ]));
   }

   Ok(hits)
}

/// The parts a delayed hit takes at once, as bits.
fn parts_at_use(entry: &Json) -> Option<i64> {
   let Some(parts) = entry.get("at_use") else {
      return Some((1 << AT_USE.len()) - 1);
   };
   let mut bits = 0;

   for part in parts.as_array()? {
      let bit = 1 << position(&AT_USE, Some(part))?;

      if bits & bit != 0 {
         return None;
      }

      bits |= bit;
   }

   Some(bits)
}

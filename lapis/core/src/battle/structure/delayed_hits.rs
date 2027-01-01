//! The hits that land some turns after the move: what each takes from the time of use, and how it lands.

use super::record_lists::RecordList;
use super::species_fields::per_owner;
use super::{PLACE, set_or_remove};
use crate::battle::project::BattleProject;
use crate::compilers::battle::common::PERCENT;
use crate::compilers::battle::delayed::{AT_USE, DEFAULT_MISS_MESSAGE, HIT_FLAGS, compile_delayed_hits};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The structure's key of the delayed hits.
const HITS_KEY: &str = "delayed_hits";

const AT_USE_KEY: &str = "at_use";
const ACCURACY_KEY: &str = "accuracy";
const MISS_KEY: &str = "miss_message";

/// What an edit of effect logic is called when it follows a rename.
const RENAME_LABEL: &str = "Rename delayed hit";

const HITS: RecordList = RecordList {
   key: HITS_KEY,
   word: "delayed hit",
   check: BattleProject::check_delayed_hits,
};

/// The highest accuracy of a landing.
pub const MAX_ACCURACY: i64 = PERCENT;

/// A delayed hit with its defaults filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayedHit {
   /// Its name.
   pub name: String,
   /// What the landing takes from the time of use.
   pub at_use: Vec<String>,
   /// Its flags, in the order of [`HIT_FLAGS`].
   pub flags: [bool; HIT_FLAGS.len()],
   /// The accuracy of the landing; 0 for no check.
   pub accuracy: i64,
   /// The message of a miss.
   pub miss_message: String,
   /// The effect logic that names it.
   pub users: Vec<String>,
}

impl DelayedHit {
   /// The hit in a line.
   pub fn text(&self) -> String {
      let or = |names: &[String], none: &str| {
         if names.is_empty() {
            none.to_string()
         } else {
            names.join(", ")
         }
      };
      let flags = HIT_FLAGS.iter().zip(self.flags);
      let flags: Vec<String> = flags
         .map(|(flag, is_on)| format!("{flag} {}", if is_on { "yes" } else { "no" }))
         .collect();
      let accuracy = match self.accuracy {
         0 => "no check".to_string(),
         accuracy => accuracy.to_string(),
      };
      format!(
         "{}: at use {}; {}; accuracy {accuracy}; miss says {}; used by {}",
         self.name,
         or(&self.at_use, "nothing"),
         flags.join(", "),
         self.miss_message,
         or(&self.users, "nobody")
      )
   }
}

impl BattleProject {
   /// What the engine says about the delayed hits.
   pub fn check_delayed_hits(&self) -> Outcome<()> {
      let battle = self.merged();
      compile_delayed_hits(battle.get(HITS_KEY), PLACE, &self.declared_messages()).map(drop)
   }

   /// The names of the delayed hits.
   pub fn delayed_hit_names(&self) -> Vec<String> {
      HITS.names(self)
   }

   fn delayed_hit_users(&self, name: &str) -> Outcome<Vec<String>> {
      Ok(per_owner(&self.logic_references(&[HITS_KEY], name, None, "")?))
   }

   /// The delayed hits with their defaults and what names them.
   pub fn delayed_hits(&self) -> Outcome<Vec<DelayedHit>> {
      let row = |hit: &Json| {
         let name = hit.text("name").unwrap_or_default();
         let at_use = match hit.get(AT_USE_KEY) {
            None => AT_USE.map(str::to_string).to_vec(),
            Some(parts) => parts.as_array().into_iter().flatten().map(plain).collect(),
         };
         let accuracy = hit.get(ACCURACY_KEY).and_then(Json::as_integer);
         Ok(DelayedHit {
            name: name.to_string(),
            at_use,
            flags: HIT_FLAGS.map(|flag| hit.get(flag).is_none_or(Json::is_true)),
            accuracy: accuracy.unwrap_or_default(),
            miss_message: hit.get(MISS_KEY).map_or(DEFAULT_MISS_MESSAGE.to_string(), plain),
            users: self.delayed_hit_users(name)?,
         })
      };
      HITS.records(self).iter().map(row).collect()
   }

   /// Adds a delayed hit that takes everything from the time of use.
   pub fn add_delayed_hit(&self, name: &str, index: Option<i64>) -> Outcome<()> {
      let name = HITS.checked_name(self, name, None)?;
      HITS.add(self, Json::object([("name", name.into())]), index)
   }

   /// Removes a delayed hit no effect logic names.
   pub fn remove_delayed_hit(&self, name: &str) -> Outcome<()> {
      HITS.find(self, name)?;
      let users = self.delayed_hit_users(name)?;

      if !users.is_empty() {
         refuse!("delayed hit {} is used by {}", repr_text(name), users.join(", "));
      }

      HITS.remove(self, name)
   }

   /// Renames a delayed hit; effect logic follows. Gives the places that did.
   pub fn rename_delayed_hit(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let new = HITS.checked_name(self, new, Some(old))?;
      HITS.find(self, old)?;
      HITS.change(self, || {
         HITS.write(self, old, |hit| hit.set("name", new.as_str()));
         self.logic_references(&[HITS_KEY], old, Some(&new), RENAME_LABEL)
      })
   }

   /// Moves a delayed hit up or down.
   pub fn move_delayed_hit(&self, name: &str, distance: isize) -> Outcome<()> {
      HITS.step(self, name, distance)
   }

   /// Sets what the landing takes from the time of use.
   pub fn set_delayed_at_use(&self, name: &str, parts: &[String]) -> Outcome<()> {
      let unknown: Vec<&str> = parts
         .iter()
         .map(String::as_str)
         .filter(|part| !AT_USE.contains(part))
         .collect();

      if !unknown.is_empty() {
         refuse!("at_use: {} (not {})", AT_USE.join(", "), unknown.join(", "));
      }

      let taken: Vec<&str> = AT_USE
         .into_iter()
         .filter(|own| parts.iter().any(|part| part == own))
         .collect();
      let taken = (taken.len() < AT_USE.len()).then(|| Json::array(taken));
      HITS.amend(self, name, |hit| set_or_remove(hit, AT_USE_KEY, taken))
   }

   /// Sets a flag of a delayed hit.
   pub fn set_delayed_flag(&self, name: &str, flag: &str, is_on: bool) -> Outcome<()> {
      if !HIT_FLAGS.contains(&flag) {
         refuse!(
            "a delayed hit's flags are {} (not {})",
            HIT_FLAGS.join(", "),
            repr_text(flag)
         );
      }

      HITS.amend(self, name, |hit| {
         set_or_remove(hit, flag, (!is_on).then_some(false.into()))
      })
   }

   /// Sets the accuracy of the landing; 0 for no check.
   pub fn set_delayed_accuracy(&self, name: &str, accuracy: i64) -> Outcome<()> {
      if !(0..=MAX_ACCURACY).contains(&accuracy) {
         refuse!("a landing accuracy is 0 to {MAX_ACCURACY} (got {accuracy})");
      }

      HITS.amend(self, name, |hit| {
         set_or_remove(hit, ACCURACY_KEY, (accuracy != 0).then_some(accuracy.into()))
      })
   }

   /// Sets the message of a landing that misses.
   pub fn set_delayed_miss(&self, name: &str, message: &str) -> Outcome<()> {
      if !self.message_keys().iter().any(|own| own == message) {
         refuse!(
            "miss_message: one of the battle's messages (not {})",
            repr_text(message)
         );
      }

      let message = (message != DEFAULT_MISS_MESSAGE).then_some(message);
      HITS.amend(self, name, |hit| {
         set_or_remove(hit, MISS_KEY, message.map(Json::from))
      })
   }

   /// The delayed hits in lines.
   pub fn delayed_hit_lines(&self) -> Outcome<Vec<String>> {
      Ok(self.delayed_hits()?.iter().map(DelayedHit::text).collect())
   }
}

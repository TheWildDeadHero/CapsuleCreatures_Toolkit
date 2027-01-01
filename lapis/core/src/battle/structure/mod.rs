//! The parts of a battle's structure, one module each: what they hold, and edits of them. Every edit is made inside a
//! step of the battle and refused when the battle compiled before and does not any more.

pub mod battle_context;
pub mod calls;
pub mod combination;
pub mod conditions;
pub mod delayed_hits;
pub mod egg_refusals;
pub mod encounter_rules;
pub mod field_actions;
pub mod field_effects;
mod followers;
pub mod formats;
pub mod generation;
pub mod move_categories;
pub mod move_costs;
pub mod name_lists;
pub mod nurseries;
pub mod nursery_rules;
pub mod passive_slots;
pub mod pockets;
pub mod policies;
pub mod record;
mod record_edits;
mod record_lists;
pub mod record_preview;
mod record_users;
pub mod recruiting;
pub mod resources;
mod species_field_places;
pub mod species_fields;
pub mod stages;
pub mod stats;
pub mod step_effects;
pub mod storage;
pub mod tiers;
pub mod transfer_defaults;
pub mod transformation;
pub mod turns;

pub use record_edits::NewRole;
pub use record_users::RoleChange;

use std::rc::Rc;

use super::project::BattleProject;
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::manifest::merge;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

/// How structure messages name the structure when they do not name its file.
pub const PLACE: &str = "structure";

/// Where a new entry of a list with some entries goes: a place in the list, or its end.
pub fn place_in(count: usize, index: Option<i64>) -> usize {
   index.map_or(count, |index| {
      usize::try_from(index).unwrap_or_default().min(count)
   })
}

/// Swaps two entries of a list.
pub(super) fn swap(entries: &mut [Json], first: usize, second: usize) {
   if first.max(second) < entries.len() {
      entries.swap(first, second);
   }
}

/// The place some steps from another, when the list goes that far.
pub fn moved_place(from: usize, distance: isize, count: usize) -> Option<usize> {
   from.checked_add_signed(distance).filter(|to| *to < count)
}

/// Sets a key, or removes it when there is no value.
pub(super) fn set_or_remove(record: &mut Json, key: &str, value: Option<Json>) {
   match value {
      Some(value) => record.set(key, value),
      None => {
         record.remove(key);
      }
   }
}

/// Names between commas, without the empty ones.
pub fn comma_words(text: &str) -> Vec<String> {
   let words = text.split(',').map(str::trim).filter(|word| !word.is_empty());
   words.map(str::to_string).collect()
}

/// Names as messages list them; "none" when there are none.
pub(super) fn listed<T: AsRef<str>>(names: &[T]) -> String {
   let names: Vec<&str> = names.iter().map(AsRef::as_ref).collect();

   if names.is_empty() {
      "none".to_string()
   } else {
      names.join(", ")
   }
}

impl BattleProject {
   /// The content and the structure as one manifest, without the editors' data.
   pub fn merged(&self) -> Json {
      merge(self.battle().data().clone(), self.structure().data().clone())
   }

   /// Makes a change of a section that can be checked on its own. The section's problem is told before the battle's.
   pub(super) fn guarded_section<T>(
      &self,
      check: impl Fn() -> Outcome<()>,
      change: impl FnOnce() -> Outcome<T>,
   ) -> Outcome<T> {
      let was_section_fine = check().is_ok();
      let was_fine = self.error_now().is_none();
      let result = change()?;

      if was_section_fine {
         check()?;
      }

      match self.error_now().filter(|_| was_fine) {
         Some(problem) => Err(StudioError::new(problem)),
         None => Ok(result),
      }
   }

   /// The compiled battle, or that it does not compile.
   pub(super) fn compiled_for_preview(&self) -> Outcome<Rc<CompiledBattle>> {
      match self.compile(None) {
         Ok(battle) => Ok(battle),
         Err(problem) => refuse!("the battle data does not compile: {problem}"),
      }
   }

   /// The place of a name among some; `what` and `all` name them in the refusal.
   pub(super) fn place_of(names: &[String], name: &str, what: &str, all: &str) -> Outcome<usize> {
      match names.iter().position(|own| own == name) {
         Some(index) => Ok(index),
         None => refuse!(
            "no {what} {} ({all}: {})",
            crate::json::repr_text(name),
            listed(names)
         ),
      }
   }
}

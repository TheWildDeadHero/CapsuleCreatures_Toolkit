//! What the rules for eggs, the nurseries and the calls name of the structure's other parts: a rename follows into
//! them, and a removal finds them.

use crate::battle::renames::{Renaming, records_of, shown_name};
use crate::compilers::battle::call::{CALLS_KEY, METHODS_KEY};
use crate::compilers::battle::nursery::{EGGS_KEY, NURSERIES_KEY, NURSERY_KEY};
use crate::json::Json;
use crate::scripts::battle_names::{behind_record, rename_words};

/// The structure's key of the combination methods.
const COMBINE_KEY: &str = "combine_methods";

/// A call method's key of what it changes.
const CHANGES_KEY: &str = "changes";

/// What the names of the two halves of a wide role end with.
const HALVES: [&str; 2] = ["_hi", "_lo"];

/// The keys of the rules for eggs that name a role.
const EGG_ROLE_KEYS: [&str; 2] = ["role", "counter"];

/// The nurseries of a structure to change, each with where it is.
pub(super) fn nurseries_of(structure: &mut Json) -> Vec<(String, &mut Json)> {
   let is_list = structure
      .get(NURSERIES_KEY)
      .is_some_and(|several| several.as_array().is_some());

   if is_list {
      let place = |own: &Json| format!("{NURSERIES_KEY} {}", shown_name(own));
      return records_of(structure, NURSERIES_KEY)
         .map(|own| (place(own), own))
         .collect();
   }

   structure
      .get_mut(NURSERY_KEY)
      .filter(|own| own.as_object().is_some())
      .map(|own| (NURSERY_KEY.to_string(), own))
      .into_iter()
      .collect()
}

fn follow_in_eggs(structure: &mut Json, keys: &[&str], renaming: &mut Renaming<'_>) {
   if let Some(eggs) = structure.get_mut(EGGS_KEY) {
      for key in keys {
         renaming.key(eggs, key, || format!("{EGGS_KEY}.{key}"));
      }
   }
}

fn follow_in_nurseries(structure: &mut Json, key: &str, renaming: &mut Renaming<'_>) {
   for (place, nursery) in nurseries_of(structure) {
      renaming.key(nursery, key, || format!("{place}.{key}"));
   }
}

/// A step effect the cycle of the eggs, the checks of a nursery or those of a call method run on.
pub(super) fn follow_step_effect(structure: &mut Json, renaming: &mut Renaming<'_>) {
   follow_in_eggs(structure, &["step_effect"], renaming);
   follow_in_nurseries(structure, "check", renaming);

   for method in structure
      .get_mut(CALLS_KEY)
      .into_iter()
      .flat_map(|calls| records_of(calls, METHODS_KEY))
   {
      let place = format!("call method {}: check", shown_name(method));
      renaming.key(method, "check", || place);
   }
}

/// A role that marks an egg or counts its steps.
fn follow_egg_role(structure: &mut Json, renaming: &mut Renaming<'_>) {
   follow_in_eggs(structure, &EGG_ROLE_KEYS, renaming);
}

/// A combination method of a nursery.
pub(super) fn follow_nursery_method(structure: &mut Json, renaming: &mut Renaming<'_>) {
   follow_in_nurseries(structure, "method", renaming);
}

/// What the changes of a call method write to.
fn follow_call_role(structure: &mut Json, renaming: &mut Renaming<'_>) {
   for method in structure
      .get_mut(CALLS_KEY)
      .into_iter()
      .flat_map(|calls| records_of(calls, METHODS_KEY))
   {
      let place = format!("call method {}: {CHANGES_KEY}", shown_name(method));
      let changes = method.get_mut(CHANGES_KEY).and_then(Json::as_object_mut);

      for (moment, rows) in changes.into_iter().flatten() {
         let rows = rows.as_array_mut().into_iter().flatten();

         for row in rows.filter(|row| row.as_object().is_some()) {
            renaming.key(row, "role", || format!("{place}.{moment}"));
         }
      }
   }
}

/// A role in the expressions about one creature: its value, the halves of a wide one and the elements of a list.
fn follow_role_words(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let (old, new) = (renaming.old, renaming.new.unwrap_or(renaming.old));
   let rename = |own: &str| match own.split_once('.') {
      Some((head, element)) => {
         let is_element = head == old && element.chars().all(|c| c.is_ascii_digit());
         is_element.then(|| format!("{new}.{element}"))
      }
      None => {
         let half = own.strip_prefix(old)?;
         (half.is_empty() || HALVES.contains(&half)).then(|| format!("{new}{half}"))
      }
   };
   renaming.found.extend(rename_words(structure, |word, place| {
      behind_record(word, place.records, rename)
   }));
}

/// A role in the combinations: of one of the records, and of the lists the result gets.
fn follow_combined_role(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let (old, new) = (renaming.old, renaming.new.unwrap_or(renaming.old));

   for half in [""].into_iter().chain(HALVES) {
      let wanted = format!("{old}{half}");
      renaming.found.extend(rename_words(structure, |word, place| {
         let (head, own) = word.split_once('.')?;
         let is_own = own == wanted && place.records.iter().any(|record| record == head);
         is_own.then(|| format!("{head}.{new}{half}"))
      }));
   }

   for method in records_of(structure, COMBINE_KEY) {
      let place = format!("{COMBINE_KEY} {}", shown_name(method));

      for (index, list) in records_of(method, "lists").enumerate() {
         for key in ["role", "amounts"] {
            renaming.key(list, key, || format!("{place}: list {index} {key}"));
         }
      }
   }
}

/// A role of the record in everything besides the resources, the generation and effect logic.
pub(super) fn follow_role(structure: &mut Json, renaming: &mut Renaming<'_>) {
   follow_role_words(structure, renaming);
   follow_combined_role(structure, renaming);
   follow_egg_role(structure, renaming);
   follow_call_role(structure, renaming);
}

/// A role that holds a resource or what raises it.
pub(super) fn follow_resource_role(structure: &mut Json, renaming: &mut Renaming<'_>) {
   for resource in records_of(structure, "resources") {
      let place = format!("resource {}", shown_name(resource));

      for key in ["persist", "raises"] {
         renaming.key(resource, key, || format!("{place} {key}"));
      }
   }
}

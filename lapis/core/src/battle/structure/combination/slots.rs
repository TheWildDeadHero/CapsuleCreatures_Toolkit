//! What a combination takes: how many inputs, and the slot of each.

use super::{
   AFTERWARDS_KEY, COUNT_KEY, INPUTS_KEY, REQUIRES_KEY, ROLE_KEY, ROLE_PREFIX, SLOTS_KEY, check_choice,
   default_roles, most_inputs, name_of, role_of, roles_of, slots_of,
};
use crate::battle::project::BattleProject;
use crate::battle::renames::{Renaming, records_of, shown_name};
use crate::battle::structure::calls::number_or_name;
use crate::battle::structure::set_or_remove;
use crate::compilers::battle::combine::{
   COMBINE_KEY, ITEM_KEY, LISTS_KEY, MIN_INPUTS, QUANTITY_KEY, SLOT_AFTERWARDS, is_item_slot,
};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::scripts::battle_names::rename_words;

/// The key of the one slot a source of moves or a list reads.
const FROM_KEY: &str = "from";

/// What a slot can say happens to its input; an item cannot be changed.
pub fn slot_afterwards_choices(is_item: bool) -> &'static [&'static str] {
   let count = SLOT_AFTERWARDS.len() - usize::from(is_item);
   &SLOT_AFTERWARDS[..count]
}

/// A slot of a method, to read.
fn slot_of(method: &Json, slot: i64) -> Outcome<&Json> {
   let slots = slots_of(method);
   let found = usize::try_from(slot)
      .ok()
      .and_then(|slot| slots.get(slot).copied());

   match found {
      Some(slot) => Ok(slot),
      None => refuse!(
         "slot {slot}: {} has slots 0 to {}",
         name_of(method),
         slots.len() as i64 - 1
      ),
   }
}

/// A slot of a method, to change.
fn slot_mut(method: &mut Json, slot: i64) -> Option<&mut Json> {
   let inputs = method.get_mut(INPUTS_KEY)?;
   records_of(inputs, SLOTS_KEY).nth(usize::try_from(slot).ok()?)
}

/// Renames a slot's role in the expressions of its method.
fn follow_in_expressions(method: &mut Json, old: &str, new: &str) -> Vec<String> {
   let mut alone = Json::object([(COMBINE_KEY, Json::array([std::mem::take(method)]))]);
   let found = rename_words(&mut alone, |word, place| {
      let (head, rest) = word.split_once('.')?;
      (!place.records.is_empty() && head == old).then(|| format!("{new}.{rest}"))
   });
   *method = alone.list_or_new(COMBINE_KEY).pop().unwrap_or_default();
   found
}

/// Renames a slot's role where the sources of the moves and the lists read it.
fn follow_in_sources(method: &mut Json, old: &str, new: &str) -> Vec<String> {
   let place = format!("{COMBINE_KEY} {}", shown_name(method));
   let mut renaming = Renaming {
      old,
      new: Some(new),
      found: Vec::new(),
   };
   let named = |record: &Json, key: &str| record.get(key).map_or("None".to_string(), crate::json::plain);

   if let Some(moves) = method.get_mut(super::MOVES_KEY) {
      for source in records_of(moves, super::SOURCES_KEY) {
         let kind = named(source, "kind");
         renaming.key(source, FROM_KEY, || format!("{place}: move source {kind} from"));
      }
   }

   for list in records_of(method, LISTS_KEY) {
      let role = named(list, ROLE_KEY);
      renaming.key(list, FROM_KEY, || format!("{place}: list {role} from"));
   }

   renaming.found
}

impl BattleProject {
   /// Changes a slot of a method; refused when the battle compiled before and does not after it.
   fn amend_combine_slot(&self, name: &str, slot: i64, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.amend_combine_method(name, |method| {
         if let Some(slot) = slot_mut(method, slot) {
            change(slot);
         }

         Ok(())
      })
   }

   /// Sets the fewest and the most inputs of a method, inside a step of the battle. Slots come and go at the end.
   pub fn set_combine_count(&self, name: &str, least: i64, most: i64) -> Outcome<()> {
      let highest = most_inputs();

      if least < MIN_INPUTS || most < least || highest < most {
         refuse!("inputs: {MIN_INPUTS} <= min <= max <= {highest} (got {least}, {most})");
      }

      self.amend_combine_method(name, |method| {
         let mut roles = roles_of(method);
         let inputs = method.object_or_new(INPUTS_KEY);
         let slots = inputs.list_or_new(SLOTS_KEY);

         for _ in slots.len() as i64..most {
            let others = (1..).map(|number| format!("{ROLE_PREFIX}{number}"));
            let mut free = default_roles(most).chain(others);
            let role = free.find(|role| !roles.contains(role)).unwrap_or_default();
            slots.push(Json::object([(ROLE_KEY, role.as_str().into())]));
            roles.push(role);
         }

         slots.truncate(most as usize);
         let count = if least == most {
            least.into()
         } else {
            Json::array([least, most])
         };
         inputs.set(COUNT_KEY, count);
         Ok(())
      })
   }

   /// Sets what a slot takes, inside a step of the battle: an item, a list of items or "any"; a creature without one.
   pub fn set_combine_slot_item(&self, name: &str, slot: i64, items: Option<Json>) -> Outcome<()> {
      slot_of(&self.combine_method(name)?, slot)?;
      self.amend_combine_slot(name, slot, |slot| {
         if items.is_none() {
            slot.remove(ITEM_KEY);
            slot.remove(QUANTITY_KEY);
            return;
         }

         set_or_remove(slot, ITEM_KEY, items);
         slot.remove(REQUIRES_KEY);
         let afterwards = slot.text(AFTERWARDS_KEY).unwrap_or_default();

         if !slot_afterwards_choices(true).contains(&afterwards) {
            slot.remove(AFTERWARDS_KEY);
         }
      })
   }

   /// Sets how many items a slot takes, a number or an expression, inside a step of the battle; one when it is empty.
   pub fn set_combine_slot_quantity(&self, name: &str, slot: i64, quantity: &str) -> Outcome<()> {
      let method = self.combine_method(name)?;
      let takes_item = is_item_slot(slot_of(&method, slot)?);
      let value = number_or_name(quantity.trim());
      let value = Some(value).filter(|value| *value != "".into() && *value != 1.into());

      if value.is_some() && !takes_item {
         refuse!("slot {slot} takes a record: only an item slot has a quantity");
      }

      self.amend_combine_slot(name, slot, |slot| set_or_remove(slot, QUANTITY_KEY, value))
   }

   /// Sets what happens to a slot's own input, inside a step of the battle; what the method says without a word.
   pub fn set_combine_slot_afterwards(&self, name: &str, slot: i64, afterwards: Option<&str>) -> Outcome<()> {
      let method = self.combine_method(name)?;
      let own = slot_of(&method, slot)?;

      if let Some(afterwards) = afterwards {
         check_choice(
            afterwards,
            slot_afterwards_choices(is_item_slot(own)),
            AFTERWARDS_KEY,
         )?;
      }

      self.amend_combine_slot(name, slot, |slot| {
         set_or_remove(slot, AFTERWARDS_KEY, afterwards.map(Json::from))
      })
   }

   /// Sets a slot's role and what it asks of its creature, inside a step of the battle; an empty requirement goes.
   /// The method's expressions, its sources and lists and the effect logic follow the role. Gives their places.
   pub fn set_combine_slot(
      &self,
      name: &str,
      slot: i64,
      role: Option<&str>,
      requires: Option<&str>,
   ) -> Outcome<Vec<String>> {
      let method = self.combine_method(name)?;
      let old = role_of(slot_of(&method, slot)?);
      let role = role.map(str::trim);
      let new = role.filter(|role| *role != old);

      if let Some(role) = new.filter(|role| roles_of(&method).iter().any(|own| own == role)) {
         refuse!("slot role {} is taken", repr_text(role));
      }

      let new = new.filter(|role| !role.is_empty());
      self.guarded(|| {
         let mut places = Vec::new();

         if let Some(new) = new {
            places = self.change_combine_method(name, |method| {
               if let Some(slot) = slot_mut(method, slot) {
                  slot.set(ROLE_KEY, new);
               }

               let mut places = follow_in_expressions(method, &old, new);
               places.extend(follow_in_sources(method, &old, new));
               Ok(places)
            })?;
            places.extend(self.follow_input(&format!("{name}.{old}"), &format!("{name}.{new}"))?);
            let methods = self.combine_methods();
            let mut others = methods.iter().filter(|own| name_of(own) != name);

            // A role another method has too may be read for that one.
            if !others.any(|own| roles_of(own).contains(&old)) {
               places.extend(self.follow_input(&old, new)?);
            }
         }

         if let Some(requires) = requires {
            let requires = Some(requires.trim()).filter(|requires| !requires.is_empty());
            self.change_combine_method(name, |method| {
               if let Some(slot) = slot_mut(method, slot) {
                  set_or_remove(slot, REQUIRES_KEY, requires.map(Json::from));
               }

               Ok(())
            })?;
         }

         Ok(places)
      })
   }
}

//! What a combination's expressions read from creatures, as the engine computes it, for previews.

use indexmap::IndexMap;

use super::scope::{AGGREGATES, COUNT_INPUT, INPUT_PARTS, has_type_word, is_slot_input};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::{NONE8, name_of, number, part};
use crate::compilers::battle::field::{LEAD_TRIGGER, PASSIVE_INPUT, move_word};
use crate::compilers::battle::growth::{InputSource, as_whole, context_value};
use crate::compilers::ruleset::evaluate;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The part of an item slot.
const ITEM_PART: &str = "item";

/// The role with the bits that choose a creature's passive.
const PASSIVE_SELECTOR: &str = "passive_selector";

/// What is in a slot of a combination.
#[derive(Clone, Copy, Debug)]
pub enum SlotInput<'a> {
   /// A creature's record; nothing for a slot without one.
   Record(Option<&'a Json>),
   /// An item by number; 0 is none.
   Item(i64),
}

/// The names of an expression's inputs with their values.
pub type InputValues = IndexMap<String, i64>;

impl CompiledBattle {
   /// The passive an expression reads from a record: its number and one, 0 for none. An empty slot stands for the
   /// first of the rolled ones that is not empty.
   pub fn member_passive(&self, record: &Json) -> Outcome<i64> {
      let species = self.form_view(self.species_of(record)?, self.form_of(record)?);
      let passives = species.entries("passives");
      let slots = &self.passive_slots;
      let last = slots.len().saturating_sub(1);
      let mask = last
         .checked_ilog2()
         .map_or(0, |highest_bit| (1i64 << (highest_bit + 1)) - 1);
      let slot = record.get(PASSIVE_SELECTOR).map_or(Ok(0), as_whole)? & mask;
      let given = |passive: &Json| passive.as_integer().filter(|passive| *passive != NONE8);
      let own = usize::try_from(slot).ok().filter(|slot| *slot < slots.len());
      let own = own.and_then(|slot| passives.get(slot)).and_then(given);
      let rolled = || {
         let mut filled = passives
            .iter()
            .zip(slots)
            .filter(|(_, slot)| part(slot, "rolled").as_bool() == Some(true));
         filled.find_map(|(passive, _)| given(passive))
      };
      Ok(own.or_else(rolled).map_or(0, |passive| passive + 1))
   }

   /// What a requirement reads from a record: its species' parts, its moves and its passive, the game's flags and
   /// variables by input, and what growth rules read. Values of the context left out have their defaults.
   pub fn record_values(&self, record: &Json, context: &Json, game: &InputValues) -> Outcome<InputValues> {
      let mut values = self.species_parts(self.species_of(record)?);
      let moves = self.names.entries("moves");
      let known = record.entries("moves");

      for (index, name) in moves.iter().enumerate() {
         let is_known = known.contains(name) || known.contains(&index.into());
         let word = move_word(name.as_text().unwrap_or_default());
         values.insert(word, i64::from(is_known));
      }

      values.insert(PASSIVE_INPUT.to_string(), self.member_passive(record)?);
      values.extend(self.game_values(game));
      values.extend(self.when_values(record, LEAD_TRIGGER, None, context)?);
      Ok(values)
   }

   /// A species' number, first stage and types.
   pub(super) fn species_parts(&self, species: usize) -> InputValues {
      let types = self.species[species].entries("types");
      let base = self.combine.base.get(species).copied().unwrap_or_default();
      let first = types.first().and_then(Json::as_integer).unwrap_or_default();
      let parts = [species as i64 + 1, base + 1, first];
      let parts = INPUT_PARTS.into_iter().map(str::to_string).zip(parts);
      let names = self.names.entries("types").iter().enumerate();
      let has = names.map(|(index, name)| {
         let word = has_type_word(name.as_text().unwrap_or_default());
         (word, i64::from(types.contains(&index.into())))
      });
      parts.chain(has).collect()
   }

   /// The flags and variables expressions read; 0 for those that are not given.
   fn game_values(&self, game: &InputValues) -> InputValues {
      let references = self.field.actions.references.iter();
      references
         .map(|reference| {
            let name = reference.input();
            let value = game.get(&name).copied().unwrap_or_default();
            (name, value)
         })
         .collect()
   }

   /// Everything the expressions of a combination, a nursery or a call read, for what is in its slots.
   pub fn input_values(
      &self,
      slots: &[(&str, SlotInput<'_>)],
      context: &Json,
      game: &InputValues,
   ) -> Outcome<InputValues> {
      let mut values = InputValues::new();
      let mut levels = Vec::new();
      let mut kinds = Vec::new();

      for (role, input) in slots {
         let record = match input {
            SlotInput::Item(item) => {
               values.insert(format!("{role}.{ITEM_PART}"), *item);
               continue;
            }
            SlotInput::Record(record) => record,
         };
         let own = match record {
            Some(record) => self.record_values(record, context, game)?,
            None => InputValues::new(),
         };
         let read = |name: &str| own.get(name).copied().unwrap_or_default();
         let scope = self.combine.scope.as_deref().unwrap_or(&self.transform.scope);
         let of_slot = |(_, source): &(&String, &InputSource)| is_slot_input(**source);

         for (name, _) in scope.sources.iter().filter(of_slot) {
            values.insert(format!("{role}.{name}"), read(name));
         }

         let species = record.map(|record| self.species_of(record)).transpose()?;
         let parts = species.map(|species| self.species_parts(species));

         for name in INPUT_PARTS {
            let value = parts.as_ref().and_then(|parts| parts.get(name));
            values.insert(format!("{role}.{name}"), value.copied().unwrap_or_default());
         }

         for name in self.species_fields.iter().map(name_of) {
            let value = species.map_or(0, |species| number(part(&self.species[species], "fields"), name));
            values.insert(format!("{role}.{name}"), value);
         }

         if let Some(species) = species {
            levels.push(own.get("level").copied().unwrap_or(1));
            kinds.push(species);
         }
      }

      let sum: i64 = levels.iter().sum();
      let average = sum.checked_div(levels.len() as i64).unwrap_or_default();
      let lowest = levels.iter().min().copied().unwrap_or_default();
      let highest = levels.iter().max().copied().unwrap_or_default();
      let is_same = !kinds.is_empty() && kinds.iter().all(|kind| *kind == kinds[0]);
      let aggregates = [sum, average, lowest, highest, i64::from(is_same)];
      values.insert(COUNT_INPUT.to_string(), kinds.len() as i64);
      values.extend(AGGREGATES.map(str::to_string).into_iter().zip(aggregates));
      values.extend(self.context_values(context)?);
      values.extend(self.game_values(game));
      Ok(values)
   }

   /// The values the game gives, by name; each takes a number or one of its words, and its default when it is left out.
   fn context_values(&self, context: &Json) -> Outcome<InputValues> {
      let contexts = self.transform.transformation.entries("contexts").iter();
      contexts
         .map(|own| {
            let name = name_of(own);
            let value = context_value(own, context)?;
            let bound = |index: usize| own.entries("range").get(index).and_then(Json::as_integer);
            let value = bound(1).map_or(value, |most| value.min(most));
            let value = bound(0).map_or(value, |least| value.max(least));
            Ok((name.to_string(), value))
         })
         .collect()
   }

   /// The value of an expression of the combinations, by number.
   pub fn combine_value(&self, expression: i64, values: &InputValues) -> Outcome<i64> {
      let found = usize::try_from(expression).ok();
      let Some(own) = found.and_then(|index| self.combine.expressions.get(index)) else {
         refuse!("the battle has no combination expression {expression}");
      };
      evaluate(&own.tree, values, &own.constants, None)
   }
}

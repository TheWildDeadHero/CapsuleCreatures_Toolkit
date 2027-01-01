//! Where the structure's rules and expressions name entries.

use super::kinds::Kind;
use super::renames::{Renaming, records_of, rename_key, shown_name};
use crate::compilers::battle::combine::{CANDIDATE, RESULT, SPECIES_WORD, TYPE_WORD, has_type_word};
use crate::compilers::battle::common::constant_name;
use crate::compilers::battle::field::{move_word, passive_word};
use crate::compilers::battle::growth::ITEM_PREFIX;
use crate::json::{self, Json};
use crate::scripts::battle_names::{behind_record, rename_words, with_pieces_replaced};

/// The structure's key of the combination methods.
const COMBINE_KEY: &str = "combine_methods";

/// The key of a combination rule's inputs.
const RECIPE_KEY: &str = "recipe";

/// The key of an item in a slot, a rule's input or a rule of an AI profile.
const ITEM_KEY: &str = "item";

/// The key of a type in a rule's input, and what a table's cells are of when they are of types.
const TYPE_KEY: &str = "type";

/// The key of a species' transformations.
const TRANSFORMS_KEY: &str = "transforms";

/// The word expressions have for an item.
fn item_word(name: &str) -> String {
   constant_name(name).to_lowercase()
}

/// Statuses that make recruiting easier.
pub(super) fn follow_status_bonus(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let table = structure
      .get_mut("recruit")
      .and_then(|recruit| recruit.get_mut("status_bonus"));

   if rename_key(table, renaming.old, renaming.new) {
      renaming.found.push("recruit: status_bonus".to_string());
   }
}

/// Species other species turn into.
pub(super) fn follow_species_in_transforms(battle: &mut Json, renaming: &mut Renaming<'_>) {
   for species in records_of(battle, Kind::Species.key()) {
      let place = format!("species {}", shown_name(species));

      for (index, transform) in records_of(species, TRANSFORMS_KEY).enumerate() {
         for key in ["into", "also"] {
            renaming.key(transform, key, || format!("{place} transforms[{index}].{key}"));
         }
      }
   }
}

/// Items in the conditions of transformations and forms.
pub(super) fn follow_items_in_expressions(
   battle: &mut Json,
   structure: &mut Json,
   renaming: &mut Renaming<'_>,
) {
   let (old, new) = (
      item_word(renaming.old),
      item_word(renaming.new.unwrap_or(renaming.old)),
   );
   let is_writing = renaming.new.is_some();
   let rename = |piece: &str| {
      let own = piece.strip_prefix(ITEM_PREFIX).unwrap_or(piece);
      let rest = own.strip_prefix(&old)?;
      let is_whole = rest.is_empty() || rest.starts_with('.');
      let head = &piece[..piece.len() - own.len()];
      is_whole.then(|| format!("{head}{new}{rest}"))
   };
   let mut fix = |record: &mut Json, key: &str, place: String| {
      let changed = record
         .text(key)
         .and_then(|text| with_pieces_replaced(text, rename));

      if let Some(changed) = changed {
         renaming.found.push(place);

         if is_writing {
            record.set(key, changed);
         }
      }
   };

   for species in records_of(battle, Kind::Species.key()) {
      let place = format!("species {}", shown_name(species));

      for (index, transform) in records_of(species, TRANSFORMS_KEY).enumerate() {
         fix(transform, "when", format!("{place} transforms[{index}].when"));
      }

      for form in records_of(species, "forms") {
         let place = format!("{place} form {} when", shown_name(form));
         fix(form, "when", place);
      }
   }

   if let Some(section) = structure.get_mut("transformation") {
      fix(section, "blocked", "transformation.blocked".to_string());
   }
}

/// Items the profiles of the computer's players use.
pub(super) fn follow_item_rules(battle: &mut Json, renaming: &mut Renaming<'_>) {
   for profile in records_of(battle, "ai_profiles") {
      let place = format!("AI profile {} item rule", shown_name(profile));

      for (index, rule) in profile.list_mut("items").into_iter().flatten().enumerate() {
         renaming.key(rule, ITEM_KEY, || format!("{place} {index}"));
      }
   }
}

/// Moves, passives and items in the expressions about creatures and the bag.
pub(super) fn follow_battle_words(structure: &mut Json, kind: Kind, renaming: &mut Renaming<'_>) {
   let words = |name: &str| match kind {
      Kind::Moves => vec![move_word(name)],
      Kind::Passives => vec![passive_word(name)],
      Kind::Items => {
         let word = item_word(name);
         vec![word.clone(), format!("{ITEM_PREFIX}{word}")]
      }
      _ => Vec::new(),
   };
   let (old, new) = (words(renaming.old), words(renaming.new.unwrap_or(renaming.old)));

   if old.is_empty() {
      return;
   }

   renaming.found.extend(rename_words(structure, |word, place| {
      behind_record(word, place.records, |own| {
         let index = old.iter().position(|old| old == own)?;
         new.get(index).cloned()
      })
   }));
}

/// The items a combination's slots and rules take.
fn follow_combined_items(structure: &mut Json, renaming: &mut Renaming<'_>) {
   for method in records_of(structure, COMBINE_KEY) {
      let place = format!("{COMBINE_KEY} {}", shown_name(method));
      let slots = method.get_mut("inputs").map(|inputs| records_of(inputs, "slots"));

      for (index, slot) in slots.into_iter().flatten().enumerate() {
         let own = |value: &Json| json::plain(value) == renaming.old;
         let is_found = match slot.get(ITEM_KEY) {
            Some(Json::Array(items)) => items.iter().any(own),
            Some(Json::Null) | None => false,
            Some(item) => own(item),
         };

         if !is_found {
            continue;
         }

         renaming.found.push(format!("{place}: slot {index} {ITEM_KEY}"));

         if let Some(new) = renaming.new {
            match slot.list_mut(ITEM_KEY) {
               Some(items) => {
                  let named = items
                     .iter_mut()
                     .filter(|item| item.as_text() == Some(renaming.old));
                  named.for_each(|item| *item = new.into());
               }
               None => slot.set(ITEM_KEY, new),
            }
         }
      }

      for (index, rule) in records_of(method, "results").enumerate() {
         for input in records_of(rule, RECIPE_KEY) {
            renaming.key(input, ITEM_KEY, || format!("{place}: rule {index} recipe"));
         }
      }
   }
}

/// Entries in the combination methods: their rules, their tables and their expressions.
pub(super) fn follow_combinations(structure: &mut Json, kind: Kind, renaming: &mut Renaming<'_>) {
   let is_type = kind == Kind::Types;

   match kind {
      Kind::Items => return follow_combined_items(structure, renaming),
      Kind::Species | Kind::Types => {}
      _ => return,
   }

   for method in records_of(structure, COMBINE_KEY) {
      let place = format!("{COMBINE_KEY} {}", shown_name(method));

      for (index, rule) in records_of(method, "results").enumerate() {
         for input in rule.list_mut(RECIPE_KEY).into_iter().flatten() {
            let place = || format!("{place}: rule {index} recipe");

            if is_type {
               renaming.key(input, TYPE_KEY, place);
            } else {
               renaming.value(Some(input), place);
            }
         }

         if !is_type {
            renaming.key(rule, "result", || format!("{place}: rule {index} result"));
         }
      }

      if is_type {
         follow_table_cells(method, &place, renaming);
      }
   }

   let prefix = if is_type { TYPE_WORD } else { SPECIES_WORD };
   let word = |name: &str| format!("{prefix}{}", item_word(name));
   let after = renaming.new.unwrap_or(renaming.old);
   let (old, new) = (word(renaming.old), word(after));
   renaming.found.extend(rename_words(structure, |word, place| {
      (place.members.is_some() && word == old).then(|| new.clone())
   }));

   if is_type {
      let (old, new) = (has_type_word(renaming.old), has_type_word(after));
      renaming.found.extend(rename_words(structure, |word, place| {
         let members = place.members?;

         if word == old {
            return Some(new.clone());
         }

         let (head, own) = word.split_once('.')?;
         let is_part = [CANDIDATE, RESULT].contains(&head) || members.iter().any(|member| member == head);
         (is_part && own == old).then(|| format!("{head}.{new}"))
      }));
   }
}

/// The types in the cells of a method's tables.
fn follow_table_cells(method: &mut Json, place: &str, renaming: &mut Renaming<'_>) {
   let tables = method.get_mut("tables").and_then(Json::as_object_mut);

   for (name, table) in tables.into_iter().flatten() {
      if table.text("key") != Some(TYPE_KEY) {
         continue;
      }

      for cell in table.list_mut("cells").into_iter().flatten() {
         let Some(cell) = cell.as_array_mut() else {
            continue;
         };
         let mut named = cell
            .iter_mut()
            .filter(|value| value.as_text() == Some(renaming.old))
            .peekable();

         if named.peek().is_none() {
            continue;
         }

         renaming.found.push(format!("{place}: table {name}"));

         if let Some(new) = renaming.new {
            named.for_each(|value| *value = new.into());
         }
      }
   }
}

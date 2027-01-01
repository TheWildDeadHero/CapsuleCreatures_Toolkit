//! Where a battle names its species fields and their values.

use crate::battle::renames::{Renaming, records_of, shown_name};
use crate::compilers::battle::combine::{CANDIDATE, RESULT};
use crate::compilers::battle::progression::{DERIVED, SPECIES_PREFIX};
use crate::json::Json;
use crate::scripts::battle_names::{ExpressionPlace, behind_record, rename_words};

/// The structure's key of how new records get their values.
const GENERATION_KEY: &str = "generation";

/// The structure's key of the combination methods.
const COMBINE_KEY: &str = "combine_methods";

/// The key of a combination rule's inputs.
const RECIPE_KEY: &str = "recipe";

/// The ways an entry of the generation can give its role a value: it has exactly one.
const WAYS: [&str; 3] = ["random_range", "constant", DERIVED];

/// The keys of the egg rules that name a field.
const EGG_FIELD_KEYS: [&str; 2] = ["cycles_field", "sprite_field"];

/// Replaces the names of an expression, each with one part after a dot at most.
pub(super) fn with_names_replaced(
   text: &str,
   mut rename: impl FnMut(&str) -> Option<String>,
) -> Option<String> {
   let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
   let is_start = |c: char| c.is_ascii_alphabetic() || c == '_';
   let end_of = |text: &str| text.find(|c| !is_part(c)).unwrap_or(text.len());
   let mut out = String::new();
   let mut rest = text;
   let mut is_found = false;

   while let Some(start) = rest.find(is_start) {
      let name = &rest[start..];
      let mut end = end_of(name);

      if let Some(second) = name[end..]
         .strip_prefix('.')
         .filter(|second| second.starts_with(is_start))
      {
         end += 1 + end_of(second);
      }

      let renamed = rename(&name[..end]);
      is_found |= renamed.is_some();
      out.push_str(&rest[..start]);
      out.push_str(renamed.as_deref().unwrap_or(&name[..end]));
      rest = &name[end..];
   }

   out.push_str(rest);
   is_found.then_some(out)
}

/// A field in the expressions of derived roles.
pub(super) fn follow_generation(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let (old, new) = (
      format!("{SPECIES_PREFIX}{}", renaming.old),
      format!("{SPECIES_PREFIX}{}", renaming.new.unwrap_or(renaming.old)),
   );

   for (index, entry) in structure
      .list_mut(GENERATION_KEY)
      .into_iter()
      .flatten()
      .enumerate()
   {
      let ways = WAYS.iter().filter(|way| entry.has(way)).count();
      let changed = entry
         .text(DERIVED)
         .and_then(|text| with_names_replaced(text, |name| (name == old).then(|| new.clone())));
      let Some(changed) = changed else {
         continue;
      };

      if renaming.new.is_some() {
         entry.set(DERIVED, changed);
      } else if ways != 1 {
         continue;
      }

      let role = entry.get("role").map_or("None".to_string(), crate::json::plain);
      renaming.found.push(format!("{GENERATION_KEY}[{index}] ({role})"));
   }
}

/// A field in the expressions about one creature: the lead's, field actions', combinations'.
pub(super) fn follow_expressions(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let word = |name: &str| format!("{SPECIES_PREFIX}{name}");
   let (old, new) = (word(renaming.old), word(renaming.new.unwrap_or(renaming.old)));
   renaming.found.extend(rename_words(structure, |word, place| {
      behind_record(word, place.records, |own| (own == old).then(|| new.clone()))
   }));
}

/// Whether a word before a dot is one of the records that take part, or one still to come.
fn is_part(head: &str, place: &ExpressionPlace<'_>) -> bool {
   let members = place.members.unwrap_or_default();
   [CANDIDATE, RESULT].contains(&head) || members.iter().any(|member| member == head)
}

/// A field in the combination methods: in expressions, as a table's key, in recipes and in the order of picks.
pub(super) fn follow_combinations(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let old = renaming.old.to_string();
   let new = renaming.new.unwrap_or(renaming.old).to_string();
   // Conditions over one record have no records of their own to start with.
   renaming.found.extend(rename_words(structure, |word, place| {
      let (head, field) = word.split_once('.')?;
      let is_field = !place.records.is_empty() && is_part(head, place) && field == old;
      is_field.then(|| format!("{head}.{new}"))
   }));
   let mut of_values = rename_words(structure, |word, place| {
      let (head, value) = word.split_once('.')?;
      (head == old && place.members.is_some() && !is_part(head, place)).then(|| format!("{new}.{value}"))
   });

   for method in records_of(structure, COMBINE_KEY) {
      let place = format!("{COMBINE_KEY} {}", shown_name(method));
      let is_own = |label: &mut String| label.starts_with(&format!("{place}: "));
      renaming.found.extend(of_values.extract_if(.., is_own));

      for (name, table) in tables_of(method) {
         renaming.key(table, "key", || format!("{place}: table {name} key"));
      }

      for (index, rule) in records_of(method, "results").enumerate() {
         for input in records_of(rule, RECIPE_KEY) {
            if !input.has(renaming.old) {
               continue;
            }

            renaming.found.push(format!("{place}: rule {index} recipe"));

            if let Some(new) = renaming.new {
               let value = input.remove(renaming.old).unwrap_or_default();
               input.set(new, value);
            }
         }

         if let Some(pick) = rule.get_mut("pick") {
            renaming.key(pick, "order", || format!("{place}: rule {index} pick order"));
         }
      }
   }

   renaming.found.extend(of_values);
}

/// The tables of a combination method, by name.
fn tables_of(method: &mut Json) -> impl Iterator<Item = (&String, &mut Json)> {
   let tables = method.get_mut("tables").and_then(Json::as_object_mut);
   tables
      .into_iter()
      .flatten()
      .filter(|(_, table)| table.as_object().is_some())
}

/// A field the egg rules name.
pub(super) fn follow_eggs(structure: &mut Json, renaming: &mut Renaming<'_>) {
   if let Some(eggs) = structure.get_mut("eggs") {
      for key in EGG_FIELD_KEYS {
         renaming.key(eggs, key, || format!("eggs.{key}"));
      }
   }
}

/// The field with the odds of recruiting.
pub(super) fn follow_recruit_rate(structure: &mut Json, renaming: &mut Renaming<'_>) {
   if let Some(recruit) = structure.get_mut("recruit") {
      renaming.key(recruit, "rate", || "recruit.rate".to_string());
   }
}

/// The fields with what each stat's training gains.
pub(super) fn follow_yields(structure: &mut Json, renaming: &mut Renaming<'_>) {
   let yields = structure
      .get_mut("training")
      .and_then(|training| training.get_mut("yields"));

   for (stat, field) in yields.and_then(Json::as_object_mut).into_iter().flatten() {
      renaming.value(Some(field), || format!("training.yields.{stat}"));
   }
}

/// A field's value in the combination methods: in expressions, in tables the field is the key of, in recipes.
pub(super) fn follow_value(structure: &mut Json, field: &str, renaming: &mut Renaming<'_>) {
   let word = |value: &str| format!("{field}.{value}");
   let (old, new) = (word(renaming.old), word(renaming.new.unwrap_or(renaming.old)));
   renaming.found.extend(rename_words(structure, |word, place| {
      (place.members.is_some() && word == old).then(|| new.clone())
   }));

   for method in records_of(structure, COMBINE_KEY) {
      let place = format!("{COMBINE_KEY} {}", shown_name(method));

      for (name, table) in tables_of(method).filter(|(_, table)| table.text("key") == Some(field)) {
         for cell in table.list_mut("cells").into_iter().flatten() {
            let values = cell.as_array_mut().into_iter().flatten();
            let own: Vec<&mut Json> = values
               .filter(|value| value.as_text() == Some(renaming.old))
               .collect();

            if own.is_empty() {
               continue;
            }

            renaming.found.push(format!("{place}: table {name}"));

            if let Some(new) = renaming.new {
               own.into_iter().for_each(|value| *value = new.into());
            }
         }
      }

      for (index, rule) in records_of(method, "results").enumerate() {
         for input in records_of(rule, RECIPE_KEY) {
            renaming.key(input, field, || format!("{place}: rule {index} recipe"));
         }
      }
   }
}

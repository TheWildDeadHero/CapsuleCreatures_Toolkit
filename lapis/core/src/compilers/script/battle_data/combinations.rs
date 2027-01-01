//! The structure's combination methods.

use super::{is_lower_name, keys, label, own_name, records, word};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Most methods.
const MAX_METHODS: usize = 16;

/// Most inputs of a method, on the most generous platform.
const MAX_INPUTS: i64 = 8;

/// Inputs of a method that names no count.
const DEFAULT_INPUTS: i64 = 2;

/// Longest label.
const MAX_LABEL: usize = 16;

/// The kinds of methods.
const KINDS: [&str; 2] = ["nursery", "immediate"];

/// The kind of a method that names none.
const IMMEDIATE: &str = KINDS[1];

/// What happens to an input afterwards; a record may also be changed.
const AFTERWARDS: [&str; 3] = ["kept", "consumed", "changed"];

/// The key of a slot that takes an item.
const ITEM_KEY: &str = "item";

/// The key of how many an item slot takes.
const QUANTITY_KEY: &str = "quantity";

/// Names a slot's role cannot take, sorted.
const RESERVED_ROLES: [&str; 12] = [
   "cand",
   "count",
   "flag",
   "level_avg",
   "level_max",
   "level_min",
   "level_sum",
   "result",
   "same_species",
   "sp",
   "type",
   "var",
];

/// A way to combine creatures and items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombineMethod {
   /// Its name.
   pub name: String,
   /// The fewest inputs.
   pub fewest: usize,
   /// The most inputs.
   pub most: usize,
   /// Per input whether it is an item.
   pub items: Vec<bool>,
   /// Whether the player picks the result.
   pub offers: bool,
   /// Whether the storage boxes give inputs too.
   pub from_boxes: bool,
}

/// Reads the methods of a structure manifest.
pub fn combine_methods(value: Option<&Json>, file: &str) -> Outcome<Vec<CombineMethod>> {
   let at = format!("{file}: combine_methods");
   let list = records(
      value,
      MAX_METHODS,
      &format!("{at} must be a list of at most {MAX_METHODS} methods"),
   )?;
   let mut names = Vec::new();
   let mut found = Vec::new();

   for (i, record) in list.iter().enumerate() {
      let at = format!("{at}[{i}]");
      keys::check(Some(record), &keys::COMBINE_METHOD, &at)?;
      let name = own_name(record, &names, &at)?;
      names.push(name.clone());
      label(record, &name, MAX_LABEL, &at)?;
      let kind = KINDS[word(record, "kind", &KINDS, Some(IMMEDIATE), &at)?];
      let inputs = record.get("inputs");
      keys::check(inputs, &["count", "slots"], &format!("{at}.inputs"))?;
      let Some((fewest, most)) = inputs.and_then(input_count) else {
         refuse!("{at}.inputs.count: N or [min, max], 1 to {MAX_INPUTS} (the platform's max_combine_inputs)");
      };
      let slots = inputs.map_or(&[][..], |inputs| inputs.entries("slots"));

      if slots.len() != most {
         refuse!("{at}.inputs.slots: one slot per input ({most})");
      }

      let mut roles: Vec<&str> = Vec::new();

      for (k, slot) in slots.iter().enumerate() {
         roles.push(slot_role(slot, kind, &roles, &format!("{at}.inputs.slots[{k}]"))?);
      }

      found.push(CombineMethod {
         name,
         fewest,
         most,
         items: slots.iter().map(|slot| slot.has(ITEM_KEY)).collect(),
         offers: record.text("result_chooser") == Some("player"),
         from_boxes: record.get("from_boxes").and_then(Json::as_bool) == Some(true),
      });
   }

   Ok(found)
}

fn input_count(inputs: &Json) -> Option<(usize, usize)> {
   let (fewest, most) = match inputs.get("count") {
      None => (DEFAULT_INPUTS, DEFAULT_INPUTS),
      Some(Json::Array(pair)) => match pair.as_slice() {
         [fewest, most] => (fewest.as_integer()?, most.as_integer()?),
         _ => return None,
      },
      Some(count) => (count.as_integer()?, count.as_integer()?),
   };
   let is_right = 1 <= fewest && fewest <= most && most <= MAX_INPUTS;
   is_right.then_some((fewest as usize, most as usize))
}

fn slot_role<'a>(slot: &'a Json, kind: &str, taken: &[&str], at: &str) -> Outcome<&'a str> {
   let allowed = ["role", "requires", ITEM_KEY, QUANTITY_KEY, "afterwards"];
   keys::check(Some(slot), &allowed, at)?;
   let role = slot
      .text("role")
      .filter(|role| is_lower_name(role) && !taken.contains(role) && !RESERVED_ROLES.contains(role));
   let Some(role) = role else {
      refuse!(
         "{at}.role: a name of its own (a lower-case identifier; not {})",
         RESERVED_ROLES.join(", ")
      );
   };
   let requires = slot.given("requires");

   if requires.is_some_and(|text| text.as_text().is_none_or(|text| text.trim().is_empty())) {
      refuse!("{at}.requires: an expression over the input's record (or leave it out)");
   }

   let is_item = slot.has(ITEM_KEY);
   let afterwards = if is_item {
      &AFTERWARDS[..2]
   } else {
      &AFTERWARDS[..]
   };
   word(slot, "afterwards", afterwards, Some(AFTERWARDS[0]), at)?;

   if !is_item && slot.has(QUANTITY_KEY) {
      refuse!("{at}.{QUANTITY_KEY}: only an item slot takes a quantity");
   }

   if is_item && requires.is_some() {
      refuse!("{at}.requires: an item has no record (a slot's {ITEM_KEY} says which items it takes)");
   }

   if is_item && kind != IMMEDIATE {
      refuse!("{at}.{ITEM_KEY}: a nursery holds records only");
   }

   Ok(role)
}

/// Every expression of the methods, in the order the flags and variables in them are numbered by.
pub fn expressions(value: Option<&Json>) -> Vec<String> {
   let mut found = Vec::new();
   let mut add = |value: Option<&Json>| found.extend(value.and_then(Json::as_text).map(str::to_string));
   let part =
      |value: &Json, outer: &str, inner: &str| value.get(outer).and_then(|part| part.get(inner)).cloned();

   for method in value.and_then(Json::as_array).into_iter().flatten() {
      for slot in method
         .get("inputs")
         .map_or(&[][..], |inputs| inputs.entries("slots"))
      {
         add(slot.get("requires"));
         add(slot.get(QUANTITY_KEY));
      }

      add(part(method, "odds", "value").as_ref());
      add(part(method, "fee", "value").as_ref());
      add(method.get("level"));

      for rule in method.entries("results") {
         add(rule.get("when"));
         add(part(rule, "chance", "value").as_ref());
         add(rule.get("weight"));

         for matcher in rule.entries("recipe") {
            add(matcher.get("when"));
         }

         let pick = rule.get("pick");
         add(
            pick
               .filter(|pick| pick.as_text().is_some())
               .or(pick.and_then(|pick| pick.get("where"))),
         );
         add(rule.get("expression"));
      }

      for list in method.entries("lists") {
         add(list.get("amount"));
      }
   }

   found
}

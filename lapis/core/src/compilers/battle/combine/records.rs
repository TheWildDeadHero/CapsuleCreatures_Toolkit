//! Combination methods as the structure writes them, with what other parts of a battle need to know of them.

use indexmap::IndexMap;

use super::{
   AFTERWARDS, COMBINE_KEY, FROM_BOXES_KEY, IMMEDIATE, ITEM_KEY, KINDS, LISTS_KEY, MAX_LABEL_CHARS,
   MAX_METHODS, QUANTITY_KEY, RESULT_CHOOSER_KEY, SLOT_AFTERWARDS,
};
use crate::compilers::battle::common::{check_keys, is_lower_name, part, position};
use crate::compilers::battle::field::{is_text_up_to, is_written};
use crate::compilers::battle::texts::MessageArguments;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Fewest inputs of a method.
pub const MIN_INPUTS: i64 = 1;

/// The inputs of a method that gives no count.
pub const DEFAULT_COUNT: i64 = 2;

/// The words a slot's role cannot be, since expressions use them.
pub const RESERVED_ROLES: [&str; 12] = [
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

/// The keys of a method.
const METHOD_KEYS: [&str; 18] = [
   "name",
   "label",
   "kind",
   "inputs",
   "odds",
   "fee",
   "tables",
   "results",
   "level",
   "moves",
   "afterwards",
   super::HELD_KEY,
   "delivery",
   "allow_eggs",
   FROM_BOXES_KEY,
   "messages",
   "cycle_steps",
   RESULT_CHOOSER_KEY,
];

/// The keys of a method's inputs.
const INPUT_KEYS: [&str; 2] = ["count", "slots"];

/// The keys of a slot.
const SLOT_KEYS: [&str; 5] = ["role", "requires", ITEM_KEY, QUANTITY_KEY, "afterwards"];

/// A combination method.
#[derive(Clone, Debug)]
pub struct MethodRecord<'a> {
   /// Its name.
   pub name: &'a str,
   /// What players see.
   pub label: String,
   /// One of [`KINDS`].
   pub kind: &'static str,
   /// Fewest inputs.
   pub least: i64,
   /// Most inputs.
   pub most: i64,
   /// The role of every slot.
   pub roles: Vec<&'a str>,
   /// The slots.
   pub slots: &'a [Json],
   /// Each slot's place among those that take a record; nothing for an item slot.
   pub records: Vec<Option<usize>>,
   /// The method in the structure.
   pub source: &'a Json,
}

/// Whether a slot takes an item instead of a record.
pub fn is_item_slot(slot: &Json) -> bool {
   slot.has(ITEM_KEY)
}

/// The place of each slot among those that take a record.
pub fn record_places(slots: &[Json]) -> Vec<Option<usize>> {
   let mut next = 0;
   let place = |slot: &Json| {
      (!is_item_slot(slot)).then(|| {
         next += 1;
         next - 1
      })
   };
   slots.iter().map(place).collect()
}

/// The fewest and most inputs.
fn input_counts(inputs: &Json, most: i64, at: &str) -> Outcome<(i64, i64)> {
   let number = |value: &Json| value.as_integer().or(value.as_bool().map(i64::from));
   let counts = match inputs.get("count") {
      None => Some((DEFAULT_COUNT, DEFAULT_COUNT)),
      Some(Json::Array(pair)) => match &pair[..] {
         [low, high] => number(low).zip(number(high)),
         _ => None,
      },
      Some(count) => count.as_integer().map(|count| (count, count)),
   };

   match counts.filter(|(low, high)| MIN_INPUTS <= *low && low <= high && *high <= most) {
      Some(counts) => Ok(counts),
      None => refuse!(
         "{at}.inputs.count: N or [min, max], {MIN_INPUTS} to {most} (the platform's max_combine_inputs)"
      ),
   }
}

/// Checks what only slots for records, or only slots for items, can have.
fn check_slot_kind(slot: &Json, kind: &str, at: &str) -> Outcome<()> {
   let is_item = is_item_slot(slot);
   let choices: &[&str] = if is_item { &AFTERWARDS } else { &SLOT_AFTERWARDS };

   if slot.has("afterwards") && position(choices, slot.get("afterwards")).is_none() {
      refuse!("{at}.afterwards: one of {}", choices.join(", "));
   }

   if !is_item && slot.has(QUANTITY_KEY) {
      refuse!("{at}.{QUANTITY_KEY}: only an item slot takes a quantity");
   }

   if is_item && slot.given("requires").is_some() {
      refuse!("{at}.requires: an item has no record (a slot's {ITEM_KEY} says which items it takes)");
   }

   if is_item && kind != IMMEDIATE {
      refuse!("{at}.{ITEM_KEY}: a nursery holds records only");
   }

   Ok(())
}

/// The roles of a method's slots.
fn slot_roles_of<'a>(slots: &'a [Json], kind: &str, at: &str) -> Outcome<Vec<&'a str>> {
   let mut roles = Vec::new();

   for (index, slot) in slots.iter().enumerate() {
      let at = format!("{at}.inputs.slots[{index}]");
      check_keys(slot, &SLOT_KEYS, &at)?;
      let role = slot
         .text("role")
         .filter(|role| is_lower_name(role) && !roles.contains(role) && !RESERVED_ROLES.contains(role));
      let Some(role) = role else {
         refuse!(
            "{at}.role: a name of its own (a lower-case identifier; not {})",
            RESERVED_ROLES.join(", ")
         );
      };

      if slot.given("requires").is_some_and(|text| !is_written(text)) {
         refuse!("{at}.requires: an expression over the input's record (or leave it out)");
      }

      check_slot_kind(slot, kind, &at)?;
      roles.push(role);
   }

   Ok(roles)
}

/// Reads the structure's methods, without their expressions.
pub fn method_records<'a>(
   source: Option<&'a Json>,
   most_inputs: i64,
   at: &str,
) -> Outcome<Vec<MethodRecord<'a>>> {
   let Some(source) = source.filter(|source| !source.is_null()) else {
      return Ok(Vec::new());
   };
   let Some(entries) = source
      .as_array()
      .filter(|entries| entries.len() as i64 <= MAX_METHODS)
   else {
      refuse!("{at}: {COMBINE_KEY} must be a list of at most {MAX_METHODS} methods");
   };
   let mut methods: Vec<MethodRecord<'_>> = Vec::new();
   let keys: Vec<&str> = METHOD_KEYS.into_iter().chain([LISTS_KEY]).collect();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: {COMBINE_KEY}[{index}]");
      check_keys(entry, &keys, &at)?;
      let name = entry.text("name").filter(|name| is_lower_name(name));
      let Some(name) = name.filter(|name| !methods.iter().any(|other| other.name == *name)) else {
         refuse!("{at}: needs a name of its own (a lower-case identifier)");
      };
      let label = entry.get("label").cloned().unwrap_or_else(|| name.into());

      if !is_text_up_to(&label, MAX_LABEL_CHARS) {
         refuse!("{at}.label: 1 to {MAX_LABEL_CHARS} letters");
      }

      let kind = match entry.get("kind") {
         None => Some(IMMEDIATE),
         given => position(&KINDS, given).map(|index| KINDS[index]),
      };
      let Some(kind) = kind else {
         refuse!("{at}.kind: one of {}", KINDS.join(", "));
      };
      let inputs = part(entry, "inputs");
      check_keys(inputs, &INPUT_KEYS, &format!("{at}.inputs"))?;
      let (least, most) = input_counts(inputs, most_inputs, &at)?;
      let Some(slots) = inputs.list("slots").filter(|slots| slots.len() as i64 == most) else {
         refuse!("{at}.inputs.slots: one slot per input ({most})");
      };
      methods.push(MethodRecord {
         name,
         label: label.as_text().unwrap_or_default().to_string(),
         kind,
         least,
         most,
         roles: slot_roles_of(slots, kind, &at)?,
         slots,
         records: record_places(slots),
         source: entry,
      });
   }

   Ok(methods)
}

/// The placeholders of messages about methods that take items.
pub fn message_arguments(methods: &[MethodRecord<'_>]) -> MessageArguments {
   let mut arguments = MessageArguments::new();

   for method in methods.iter().filter(|method| method.records.contains(&None)) {
      let messages = part(method.source, "messages").as_object();

      for name in messages
         .into_iter()
         .flatten()
         .filter_map(|(_, name)| name.as_text())
      {
         arguments.insert(name.to_string(), vec![ITEM_KEY]);
      }
   }

   arguments
}

/// The fewest records any method takes.
pub fn fewest_records(methods: &[MethodRecord<'_>]) -> i64 {
   let counts = methods.iter().map(|method| {
      let first = &method.records[..method.least as usize];
      first.iter().flatten().count() as i64
   });
   counts
      .chain([DEFAULT_COUNT])
      .min()
      .unwrap_or(DEFAULT_COUNT)
      .max(1)
}

/// What names the slots of a method: its name, the roles, and each slot's place among those that take a record.
pub type SlotNames<'a> = (&'a str, Vec<&'a str>, &'a [Option<usize>]);

/// What names the slots of compiled methods.
pub fn slot_names<'a>(methods: &'a [MethodRecord<'_>]) -> Vec<SlotNames<'a>> {
   let names = |method: &'a MethodRecord<'_>| (method.name, method.roles.clone(), method.records.as_slice());
   methods.iter().map(names).collect()
}

/// The place of each record role. A role with several places has none.
pub fn slot_roles(methods: &[SlotNames<'_>]) -> IndexMap<String, Option<usize>> {
   let mut roles: IndexMap<String, Option<usize>> = IndexMap::new();

   for (_, own, places) in methods {
      for (role, place) in own.iter().zip(*places) {
         let Some(place) = place else {
            continue;
         };
         roles
            .entry(role.to_string())
            .and_modify(|other| *other = other.filter(|other| other == place))
            .or_insert(Some(*place));
      }
   }

   roles
}

/// The place of each record role with its method's name in front.
pub fn qualified_roles(methods: &[SlotNames<'_>]) -> IndexMap<String, Option<usize>> {
   let mut roles = IndexMap::new();

   for (method, own, places) in methods {
      for (role, place) in own.iter().zip(*places) {
         if place.is_some() {
            roles.insert(format!("{}.{role}", method), *place);
         }
      }
   }

   roles
}

/// The slot of each item role, alone and with its method's name in front.
pub fn item_roles(methods: &[SlotNames<'_>]) -> IndexMap<String, Option<usize>> {
   let mut roles: IndexMap<String, Option<usize>> = IndexMap::new();
   let mut qualified = IndexMap::new();

   for (method, own, places) in methods {
      for (slot, role) in own.iter().enumerate() {
         if places[slot].is_some() {
            continue;
         }

         roles
            .entry(role.to_string())
            .and_modify(|other| *other = other.filter(|other| *other == slot))
            .or_insert(Some(slot));
         qualified.insert(format!("{}.{role}", method), Some(slot));
      }
   }

   roles.extend(qualified);
   roles
}

/// The value of a part of an entry, when it is a text.
fn value<'a>(entry: &'a Json, key: &str) -> Option<&'a str> {
   entry.get(key)?.text("value")
}

/// Every expression of the methods, right or wrong.
pub fn expression_texts(source: Option<&Json>) -> Vec<&str> {
   let mut texts: Vec<Option<&str>> = Vec::new();

   for method in source.and_then(Json::as_array).into_iter().flatten() {
      for slot in part(method, "inputs").entries("slots") {
         texts.extend([slot.text("requires"), slot.text(QUANTITY_KEY)]);
      }

      texts.extend([value(method, "odds"), value(method, "fee"), method.text("level")]);

      for rule in method.entries("results") {
         texts.extend([rule.text("when"), value(rule, "chance"), rule.text("weight")]);
         texts.extend(rule.entries("recipe").iter().map(|matcher| matcher.text("when")));
         let pick = part(rule, "pick");
         texts.extend([pick.as_text().or(pick.text("where")), rule.text("expression")]);
      }

      texts.extend(method.entries(LISTS_KEY).iter().map(|list| list.text("amount")));
   }

   texts.into_iter().flatten().collect()
}

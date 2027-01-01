//! The tables of an encounter file and their entries.

use super::shown_plainly;
use crate::compilers::encounter_compiler::{
   MAX_ENTRIES, MAX_MODIFIERS, MAX_SLOTS, MAX_WEIGHT, Rate, read_multiplier, read_rate,
};
use crate::compilers::manifests::shown;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::python_text::{DECIMAL, decimal_number, stripped, whole_number};
use crate::refuse;

/// The rate of a new table.
pub const DEFAULT_RATE: &str = "1/10";

/// The highest level an entry may give.
const MAX_LEVEL: i64 = 255;

/// What the engine's messages about a rate begin with, which says nothing here.
const RATE_PLACE: &str = "rate: ";

/// Digits a percentage is shown with.
const SHOWN_DIGITS: i32 = 3;

/// A file's tables.
pub fn tables(file: &Json) -> &[Json] {
   file.entries("tables")
}

/// The place of an index in a list; nothing outside it.
fn place(index: i64, count: usize) -> Option<usize> {
   usize::try_from(index).ok().filter(|index| *index < count)
}

/// One table.
pub fn table(file: &Json, index: i64) -> Outcome<&Json> {
   match place(index, tables(file).len()) {
      Some(place) => Ok(&tables(file)[place]),
      None => refuse!("no table {index}"),
   }
}

fn table_mut(file: &mut Json, index: i64) -> Outcome<&mut Json> {
   table(file, index)?;
   Ok(&mut file.list_or_new("tables")[index as usize])
}

/// Checks a rate as the engine does: "1/10", "12.5%", a pair or a number.
pub fn check_rate(rate: Option<&Json>) -> Outcome<()> {
   match read_rate(rate, "rate") {
      Ok(_) => Ok(()),
      Err(e) => Err(StudioError::new(e.message().replace(RATE_PLACE, ""))),
   }
}

/// A rate for display: "1/10 (10%)".
pub fn format_rate(rate: Option<&Json>) -> String {
   let Some(rate) = rate.filter(|rate| !rate.is_null()) else {
      return "-".to_string();
   };

   match read_rate(Some(rate), "rate") {
      Ok(odds) => format!("{}/{} ({}%)", odds.0, odds.1, percentage(odds)),
      Err(_) => format!("{} (invalid)", repr(rate)),
   }
}

/// A rate in percent with three digits, without zeros at its end.
fn percentage((over, under): Rate) -> String {
   let percent = 100.0 * over as f64 / under as f64;

   if percent == 0.0 {
      return "0".to_string();
   }

   let rounded = format!("{percent:.*e}", SHOWN_DIGITS as usize - 1);
   let exponent = rounded.split_once('e').and_then(|(_, power)| power.parse().ok());
   let decimals = (SHOWN_DIGITS - 1 - exponent.unwrap_or(0)).max(0);
   let text = format!("{percent:.*}", decimals as usize);

   if text.contains('.') {
      text.trim_end_matches('0').trim_end_matches('.').to_string()
   } else {
      text
   }
}

/// A table's label, which only the editors show.
pub fn label(table: &Json) -> String {
   let label = table.get("editor").and_then(|editor| editor.get("label"));
   label.map(crate::json::plain).unwrap_or_default()
}

fn check_place(file: &Json, this: Option<usize>, slot: Option<&Json>, method: Option<&Json>) -> Outcome<()> {
   if !slot
      .and_then(Json::as_integer)
      .is_some_and(|slot| (0..MAX_SLOTS).contains(&slot))
   {
      refuse!("slots are 0-{}", MAX_SLOTS - 1);
   }

   let is_same = |(index, other): (usize, &Json)| {
      Some(index) != this && other.get("slot") == slot && other.get("method") == method
   };

   if tables(file).iter().enumerate().any(is_same) {
      refuse!(
         "slot {} has a {} table already",
         shown_plainly(slot),
         shown(method)
      );
   }

   Ok(())
}

/// Adds a table to a map's file: with its own entries (none yet), or using a shared table. Only then the rate can be
/// left out. Gives its index.
pub fn add_table(
   file: &mut Json,
   slot: i64,
   method: &str,
   rate: Option<Json>,
   label: Option<&str>,
   shared: Option<&str>,
) -> Outcome<usize> {
   let mut table = Json::object([("slot", slot.into()), ("method", method.into())]);
   check_place(file, None, table.get("slot"), table.get("method"))?;

   if let Some(label) = label.filter(|label| !label.is_empty()) {
      table.set("editor", Json::object([("label", label.into())]));
   }

   if let Some(shared) = shared {
      table.set("table", shared);
   }

   if shared.is_none() || rate.is_some() {
      check_rate(rate.as_ref())?;
      table.set("rate", rate);
   }

   if shared.is_none() {
      table.set("entries", Json::Array(Vec::new()));
   }

   let tables = file.list_or_new("tables");
   tables.push(table);
   Ok(tables.len() - 1)
}

/// Adds a shared table and gives its index.
pub fn add_shared(file: &mut Json, name: &str, rate: Json) -> Outcome<usize> {
   if stripped(name).is_empty() {
      refuse!("a shared table needs a name");
   }

   if tables(file).iter().any(|table| table.text("name") == Some(name)) {
      refuse!("there is a shared table {} already", repr_text(name));
   }

   check_rate(Some(&rate))?;
   let tables = file.list_or_new("tables");
   tables.push(Json::object([
      ("name", name.into()),
      ("rate", rate),
      ("entries", Json::Array(Vec::new())),
   ]));
   Ok(tables.len() - 1)
}

/// Removes a map's table.
pub fn remove_table(file: &mut Json, index: i64) -> Outcome<()> {
   table(file, index)?;
   file.list_or_new("tables").remove(index as usize);
   Ok(())
}

/// Changes a shared table's rate.
pub fn set_shared_rate(file: &mut Json, index: i64, rate: Json) -> Outcome<()> {
   check_rate(Some(&rate))?;
   table_mut(file, index)?.set("rate", rate);
   Ok(())
}

/// What to change of a map's table; what is left out stays.
#[derive(Clone, Debug, Default)]
pub struct TableChange {
   /// The slot.
   pub slot: Option<i64>,
   /// The method.
   pub method: Option<String>,
   /// The rate; none inside: a table that uses a shared one has its rate again.
   pub rate: Option<Option<Json>>,
   /// The label; an empty one is taken off.
   pub label: Option<String>,
}

/// Changes a map's table.
pub fn set_table(file: &mut Json, index: i64, change: &TableChange) -> Outcome<()> {
   let old = table(file, index)?;
   let slot = change.slot.map(Json::from).or(old.get("slot").cloned());
   let method = change
      .method
      .clone()
      .map(Json::from)
      .or(old.get("method").cloned());
   check_place(file, Some(index as usize), slot.as_ref(), method.as_ref())?;
   let table = table_mut(file, index)?;

   if let Some(slot) = slot {
      table.set("slot", slot);
   }

   if let Some(method) = method {
      table.set("method", method);
   }

   match &change.rate {
      None => {}
      Some(None) if !table.has("table") => refuse!("a table with its own entries needs a rate"),
      Some(None) => {
         table.remove("rate");
      }
      Some(rate) => {
         check_rate(rate.as_ref())?;
         table.set("rate", rate.clone());
      }
   }

   match change.label.as_deref() {
      None => {}
      Some("") => {
         let editor = table.get_mut("editor");
         let is_empty = editor.is_some_and(|editor| {
            editor.remove("label");
            editor.as_object().is_some_and(|left| left.is_empty())
         });

         if is_empty {
            table.remove("editor");
         }
      }
      Some(label) => table.object_or_new("editor").set("label", label),
   }

   Ok(())
}

/// Makes a map's table use a shared one: its own entries and rate go.
pub fn link_shared(file: &mut Json, index: i64, name: &str) -> Outcome<()> {
   let table = table_mut(file, index)?;
   table.remove("entries");
   table.remove("rate");
   table.set("table", name);
   Ok(())
}

/// Puts a shared table's entries into a table that uses it, and its rate unless it has its own.
pub(super) fn copy_shared(file: &mut Json, index: i64, shared: &Json) -> Outcome<()> {
   let table = table_mut(file, index)?;
   table.remove("table");

   if !table.has("rate") {
      let rate = shared.get("rate").cloned();
      table.set("rate", rate.unwrap_or(DEFAULT_RATE.into()));
   }

   table.set("entries", Json::Array(shared.entries("entries").to_vec()));
   Ok(())
}

// -- entries ----------------------------------------------------------------------------------------------------------

/// A table's own entries. A table that uses a shared one has none.
fn entries_mut(file: &mut Json, index: i64) -> Outcome<&mut Vec<Json>> {
   let table = table_mut(file, index)?;

   if let Some(shared) = table.get("table") {
      refuse!(
         "this table uses the shared table {}: edit that one, or copy it here first",
         repr(shared)
      );
   }

   Ok(table.list_or_new("entries"))
}

/// The entries a table lists itself.
pub fn entry_count(table: &Json) -> usize {
   table.entries("entries").len()
}

/// A level, or the lowest and the highest; one level when both are the same.
fn checked_levels(levels: &Json) -> Outcome<Json> {
   let (lowest, highest) = match levels {
      Json::Integer(_) | Json::BigInteger(_) => (levels, levels),
      Json::Array(range) if range.len() == 2 => (&range[0], &range[1]),
      _ => refuse!("levels are a level or [lowest, highest]"),
   };

   match (lowest.as_integer(), highest.as_integer()) {
      (Some(lowest), Some(highest)) if 1 <= lowest && lowest <= highest && highest <= MAX_LEVEL => {
         let range = Json::array([lowest, highest]);
         Ok(if lowest == highest { lowest.into() } else { range })
      }
      _ => refuse!("levels are 1-{MAX_LEVEL}, lowest first"),
   }
}

/// What to give or change of an entry; what is left out stays, and an empty list is taken off.
#[derive(Clone, Debug, Default)]
pub struct EntryFields {
   /// The species.
   pub species: Option<String>,
   /// A level, or a pair of the lowest and the highest.
   pub levels: Option<Json>,
   /// The weight among the entries.
   pub weight: Option<i64>,
   /// Conditions that must hold.
   pub requires: Option<Vec<String>>,
   /// Conditions that must not hold.
   pub excludes: Option<Vec<String>>,
   /// What changes the weight: {"when", "multiply"} each.
   pub modifiers: Option<Vec<Json>>,
}

/// Adds an entry with a species and levels and gives its index.
pub fn add_entry(file: &mut Json, index: i64, fields: &EntryFields) -> Outcome<usize> {
   let entries = entries_mut(file, index)?;

   if entries.len() >= MAX_ENTRIES {
      refuse!("a table has up to {MAX_ENTRIES} entries");
   }

   let place = entries.len();
   let levels = checked_levels(fields.levels.as_ref().unwrap_or(&Json::Null))?;
   entries.push(Json::object([
      ("species", fields.species.clone().into()),
      ("levels", levels),
      ("weight", 1.into()),
   ]));
   let others = EntryFields {
      species: None,
      levels: None,
      ..fields.clone()
   };
   set_entry(file, index, place as i64, &others)?;
   Ok(place)
}

fn check_modifiers(modifiers: &[Json]) -> Outcome<()> {
   if modifiers.len() > MAX_MODIFIERS {
      refuse!("an entry has up to {MAX_MODIFIERS} modifiers");
   }

   for modifier in modifiers {
      let keys = modifier.as_object().map_or(0, |modifier| modifier.len());

      if keys != 2 || !modifier.has("when") || !modifier.has("multiply") {
         refuse!("a modifier is {{\"when\": condition, \"multiply\": number}}");
      }

      let at = format!("multiplier for {}", shown_plainly(modifier.get("when")));
      read_multiplier(modifier.get("multiply"), &at)?;
   }

   Ok(())
}

/// Changes an entry.
pub fn set_entry(file: &mut Json, index: i64, entry: i64, fields: &EntryFields) -> Outcome<()> {
   let entries = entries_mut(file, index)?;
   let Some(place) = place(entry, entries.len()) else {
      refuse!("no entry {entry}");
   };
   let entry = &mut entries[place];
   let is_blank = |species: &String| stripped(species).is_empty();

   if fields.species.as_ref().is_some_and(is_blank) {
      refuse!("an entry needs a species");
   }

   let levels = fields.levels.as_ref().map(checked_levels).transpose()?;

   if fields
      .weight
      .is_some_and(|weight| !(1..=MAX_WEIGHT).contains(&weight))
   {
      refuse!("weights are 1-{MAX_WEIGHT}");
   }

   check_modifiers(fields.modifiers.as_deref().unwrap_or_default())?;
   let names = |given: &Option<Vec<String>>, key: &str| match given {
      Some(names) => names.iter().cloned().map(Json::from).collect(),
      None => entry.entries(key).to_vec(),
   };
   let excluded = names(&fields.excludes, "excludes");

   if names(&fields.requires, "requires")
      .iter()
      .any(|name| excluded.contains(name))
   {
      refuse!("a condition cannot be both required and excluded");
   }

   if let Some(species) = &fields.species {
      entry.set("species", species.as_str());
   }

   if let Some(levels) = levels {
      entry.set("levels", levels);
   }

   if let Some(weight) = fields.weight {
      entry.set("weight", weight);
   }

   let lists = [
      ("requires", fields.requires.clone().map(Json::array)),
      ("excludes", fields.excludes.clone().map(Json::array)),
      ("modifiers", fields.modifiers.clone().map(Json::from)),
   ];

   for (key, list) in lists {
      match list {
         None => {}
         Some(list) if list.is_true() => entry.set(key, list),
         Some(_) => {
            entry.remove(key);
         }
      }
   }

   Ok(())
}

/// Removes an entry.
pub fn remove_entry(file: &mut Json, index: i64, entry: i64) -> Outcome<()> {
   let entries = entries_mut(file, index)?;
   let Some(place) = place(entry, entries.len()) else {
      refuse!("no entry {entry}");
   };
   entries.remove(place);
   Ok(())
}

/// Moves an entry up (-1) or down (1) and gives where it is now. At an end it stays.
pub fn move_entry(file: &mut Json, index: i64, entry: i64, by: i64) -> Outcome<i64> {
   let entries = entries_mut(file, index)?;
   let count = entries.len();

   match (place(entry, count), place(entry + by, count)) {
      (Some(from), Some(to)) => {
         entries.swap(from, to);
         Ok(to as i64)
      }
      _ => Ok(entry),
   }
}

/// Reads "rain x0, night x2.5": conditions with multipliers, each a number, "1/2" or "50%".
pub fn parse_modifiers(text: &str) -> Outcome<Vec<Json>> {
   let mut modifiers = Vec::new();

   for part in text.split(',').map(stripped).filter(|part| !part.is_empty()) {
      let spaced = part.replace('*', " x");
      let Some((when, multiplier)) = spaced.rsplit_once(" x") else {
         refuse!("modifiers look like 'rain x0, night x2', got {}", repr_text(part));
      };
      let multiplier = stripped(multiplier);
      let whole = whole_number(multiplier, DECIMAL).and_then(|whole| i64::try_from(whole).ok());
      let multiplier = match (whole, decimal_number(multiplier)) {
         (Some(whole), _) => whole.into(),
         (None, Some(number)) => number.into(),
         (None, None) => multiplier.into(),
      };
      modifiers.push(Json::object([
         ("when", stripped(when).into()),
         ("multiply", multiplier),
      ]));
   }

   Ok(modifiers)
}

/// Modifiers as text: "rain x0, night x2".
pub fn format_modifiers(modifiers: &[Json]) -> String {
   let shown = modifiers.iter().map(|modifier| {
      let (when, multiplier) = (modifier.get("when"), modifier.get("multiply"));
      format!("{} x{}", shown_plainly(when), shown_plainly(multiplier))
   });
   shown.collect::<Vec<_>>().join(", ")
}

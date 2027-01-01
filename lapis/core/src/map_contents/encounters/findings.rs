//! What encounter tables come to in the game: how often each entry comes up, what each slot of a map rolls, and what
//! is probably not meant.

use std::collections::{BTreeMap, HashSet};

use super::{
   find_shared, format_rate, label, map_document, rolled_with, shared_document, shown_plainly, step_methods,
   tables,
};
use crate::compilers::encounter_compiler::read_multiplier;
use crate::compilers::manifests::shown;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::worlds::format::CHUNK;
use crate::worlds::map_cells::{chunks, position};
use crate::worlds::{AttributeField, Cell, Diagnostic, Severity, World};

/// Bits of a multiplier's fraction.
const MULTIPLIER_BITS: u32 = 8;

/// Species a slot's description names.
const SPECIES_SHOWN: usize = 4;

/// How often an entry comes up.
#[derive(Clone, Debug)]
pub struct Share {
   /// The entry.
   pub entry: Json,
   /// Its weight; 0 when the conditions leave it out.
   pub weight: i128,
   /// Its part of all entries' weights, from 0 to 1.
   pub part: f64,
}

/// An entry's weight while some conditions hold, as the engine computes it: each multiplier drops what is below 1.
pub fn weight_under(entry: &Json, active: &[String]) -> i128 {
   let is_active = |name: Option<&Json>| {
      let name = name.and_then(Json::as_text);
      active.iter().any(|active| Some(active.as_str()) == name)
   };
   let requires = entry.entries("requires").iter();
   let mut excludes = entry.entries("excludes").iter();

   if !requires.map(Some).all(is_active) || excludes.any(|name| is_active(Some(name))) {
      return 0;
   }

   let mut weight: i128 = entry.integer("weight").unwrap_or(0).into();

   for modifier in entry.entries("modifiers") {
      if is_active(modifier.get("when")) {
         let Ok(multiplier) = read_multiplier(modifier.get("multiply"), "multiply") else {
            return 0;
         };
         weight = (weight * i128::from(multiplier)) >> MULTIPLIER_BITS;
      }
   }

   weight
}

/// How often each entry of a table comes up while some conditions hold.
pub fn shares(world: &World, table: &Json, active: &[String]) -> Outcome<Vec<Share>> {
   let (_, entries) = rolled_with(world, table)?;
   let weights: Vec<i128> = entries.iter().map(|entry| weight_under(entry, active)).collect();
   let total: i128 = weights.iter().sum();
   let share = |(entry, weight): (Json, i128)| Share {
      entry,
      weight,
      part: if total == 0 {
         0.0
      } else {
         weight as f64 / total as f64
      },
   };
   Ok(entries.into_iter().zip(weights).map(share).collect())
}

/// The cells of a map where encounters happen, by their slot.
pub fn slot_cells(map: &Json) -> BTreeMap<i64, Vec<Cell>> {
   let size = CHUNK as i32;
   let mut cells: BTreeMap<i64, Vec<Cell>> = BTreeMap::new();

   for chunk in chunks(map) {
      let Some(at) = position(chunk) else {
         continue;
      };

      for (y, row) in chunk.entries("cells").iter().enumerate() {
         let row = row.as_array().into_iter().flatten().enumerate();

         for (x, value) in row {
            let Some(value) = value
               .as_integer()
               .filter(|v| AttributeField::Encounter.get(*v) != 0)
            else {
               continue;
            };
            let cell = Cell::new(at.x * size + x as i32, at.y * size + y as i32);
            cells
               .entry(AttributeField::Slot.get(value))
               .or_default()
               .push(cell);
         }
      }
   }

   cells
}

/// A slot's tables, each with its method.
pub type SlotTables = Vec<(Option<Json>, Vec<Json>)>;

/// A map's tables by their slot, in the order of the slots; tables without one come last.
pub fn slot_tables(world: &World, map: &str) -> Outcome<SlotTables> {
   let Some(document) = map_document(world, map)? else {
      return Ok(Vec::new());
   };
   let mut slots = SlotTables::new();

   for table in tables(&document.data()) {
      let slot = table.given("slot");

      match slots.iter_mut().find(|(own, _)| own.as_ref() == slot) {
         Some((_, tables)) => tables.push(table.clone()),
         None => slots.push((slot.cloned(), vec![table.clone()])),
      }
   }

   slots.sort_by_key(|(slot, _)| (slot.is_none(), slot.as_ref().and_then(Json::as_integer)));
   Ok(slots)
}

/// A slot's tables in one line: their methods, rates and species.
pub fn describe_slot(world: &World, map: &str, slot: i64) -> Outcome<String> {
   let slots = slot_tables(world, map)?;
   let Some((_, tables)) = slots.iter().find(|(own, _)| *own == Some(slot.into())) else {
      return Ok(format!("slot {slot}: no encounter table"));
   };
   let mut parts = Vec::new();

   for table in tables {
      let (rate, entries) = rolled_with(world, table)?;
      let mut species: Vec<String> = Vec::new();

      for name in entries.iter().map(|entry| shown_plainly(entry.get("species"))) {
         if !species.contains(&name) {
            species.push(name);
         }
      }

      let more = if species.len() > SPECIES_SHOWN {
         ", ..."
      } else {
         ""
      };
      species.truncate(SPECIES_SHOWN);
      let shared = table.get("table");
      let title = match (label(table), shared) {
         (title, _) if !title.is_empty() => format!(" {}", repr_text(&title)),
         (_, Some(shared)) => format!(
            " {}",
            repr_text(&format!("shared {}", shown_plainly(Some(shared))))
         ),
         _ => String::new(),
      };
      let rate = format_rate(rate.as_ref());
      let odds = rate.split(' ').next().unwrap_or_default();
      let species = match species.is_empty() {
         true => "no entries".to_string(),
         false => species.join(", ") + more,
      };
      parts.push(format!(
         "{}{title} {odds}: {species}",
         shown_plainly(table.get("method"))
      ));
   }

   Ok(format!("slot {slot}: {}", parts.join("; ")))
}

/// What is wrong with a map's encounters, or with the whole world's, besides and including what the engine refuses.
pub fn diagnostics(world: &World, map: Option<&str>) -> Outcome<Vec<Diagnostic>> {
   let mut found = Vec::new();
   let steps = step_methods(&world.file().data());
   let maps = map.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);

   for name in &maps {
      check_map(world, name, &steps, &mut found)?;
   }

   if map.is_none() {
      check_shared(world, &maps, &mut found)?;
   }

   if let Err(refused) = world.check_encounters(map) {
      let message = refused.message();

      if ["encounter", "species", "battle"]
         .iter()
         .any(|word| message.contains(word))
      {
         let place = map.map(str::to_string);
         found.insert(
            0,
            Diagnostic {
               map: place,
               ..Diagnostic::new(Severity::Error, message)
            },
         );
      }
   }

   Ok(found)
}

fn check_map(world: &World, name: &str, steps: &[String], found: &mut Vec<Diagnostic>) -> Outcome<()> {
   let cells = slot_cells(&world.map(name)?.data());
   let slots = slot_tables(world, name)?;
   let is_step = |table: &Json| steps.contains(&shown_plainly(table.get("method")));
   let mut tell = |severity: Severity, text: String, at: Option<Cell>| {
      found.push(Diagnostic::on_map(
         severity,
         format!("map {name}: {text}"),
         name,
         at,
      ));
   };

   for (slot, at) in &cells {
      let own = slots.iter().find(|(own, _)| *own == Some((*slot).into()));

      if !own.is_some_and(|(_, tables)| tables.iter().any(is_step)) {
         let text = format!(
            "{} encounter cell(s) in slot {slot}, which has no step table (nothing rolls there)",
            at.len()
         );
         tell(Severity::Warning, text, at.first().copied());
      }
   }

   for (slot, tables) in &slots {
      let has_cells = slot
         .as_ref()
         .and_then(Json::as_integer)
         .is_some_and(|slot| cells.contains_key(&slot));
      let slot = shown_plainly(slot.as_ref());

      for table in tables {
         let method = shown_plainly(table.get("method"));

         if is_step(table) && !has_cells {
            let text = format!("the {method} table of slot {slot} has no encounter cells");
            tell(Severity::Info, text, None);
         }

         let shared = table.get("table");
         let entries = rolled_with(world, table)?.1;

         if shared.is_some() && find_shared(world, shared)?.is_none() {
            let text = format!(
               "slot {slot} uses shared table {}, which does not exist",
               shown(shared)
            );
            tell(Severity::Error, text, None);
         } else if entries.is_empty() {
            let text =
               format!("the {method} table of slot {slot} has no entries (it never starts an encounter)");
            tell(Severity::Warning, text, None);
         } else if entries
            .iter()
            .all(|entry| entry.get("requires").is_some_and(Json::is_true))
         {
            let text = format!(
               "every entry of the {method} table of slot {slot} needs a condition (no encounter without one)"
            );
            tell(Severity::Info, text, None);
         }
      }
   }

   Ok(())
}

/// Tells of the shared tables no map uses.
fn check_shared(world: &World, maps: &[String], found: &mut Vec<Diagnostic>) -> Outcome<()> {
   let mut used = HashSet::new();

   for map in maps {
      if let Some(document) = map_document(world, map)? {
         let data = document.data();
         used.extend(
            tables(&data)
               .iter()
               .filter_map(|table| table.get("table"))
               .map(crate::json::repr),
         );
      }
   }

   if let Some(shared) = shared_document(world)? {
      for table in tables(&shared.data()) {
         let name = shown(table.get("name"));

         if !used.contains(&name) {
            let text = format!("shared table {name} is used by no map");
            found.push(Diagnostic::new(Severity::Info, text));
         }
      }
   }

   Ok(())
}

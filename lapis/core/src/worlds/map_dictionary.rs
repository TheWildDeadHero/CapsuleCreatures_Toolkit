//! A map's metatile dictionary (the "tileset/metatile" names its cells index), the tilesets it draws from and its
//! behavior dictionary. A dictionary lists the metatiles painted, or is "all": every metatile of the map's tilesets.

use std::collections::{HashMap, HashSet};

use super::format::{ALL_METATILES, AttributeField, DEFAULT_BEHAVIOR, MAX_BEHAVIORS, MAX_METATILES};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray, repr_text};
use crate::refuse;

/// A tileset's metatile names in order (none for a tileset the world does not have).
pub type MetatileNames<'a> = &'a dyn Fn(&str) -> Vec<String>;

/// Parts the tileset from the metatile in a name.
const SEPARATOR: char = '/';

/// The behavior shown for a number past the dictionary.
const UNKNOWN_BEHAVIOR: &str = "?";

/// The tileset of a "tileset/metatile" name.
pub fn tileset_of(name: &str) -> &str {
   name.split(SEPARATOR).next().unwrap_or_default()
}

/// Whether a map's dictionary is every metatile of its tilesets.
pub fn uses_all(map: &Json) -> bool {
   map.text("metatiles") == Some(ALL_METATILES)
}

/// The texts among the entries of a list.
fn texts(values: &[Json]) -> Vec<String> {
   values
      .iter()
      .filter_map(Json::as_text)
      .map(str::to_string)
      .collect()
}

/// Values without repeats, in order of their first place.
pub(crate) fn distinct(values: impl IntoIterator<Item = String>) -> Vec<String> {
   let mut seen = HashSet::new();
   values
      .into_iter()
      .filter(|value| seen.insert(value.clone()))
      .collect()
}

fn listed_names(map: &Json) -> Vec<String> {
   texts(map.entries("metatiles"))
}

/// The tilesets a map draws from: its list, or without one the tilesets its dictionary uses, in the world's order.
pub fn tilesets(map: &Json, world_tilesets: &[String]) -> Vec<String> {
   if let Some(listed) = map.list("tilesets") {
      return texts(listed);
   }

   let names = listed_names(map);
   let mut used = distinct(
      names
         .iter()
         .map(|name| tileset_of(name).to_string())
         .filter(|t| !t.is_empty()),
   );
   used.sort_by_key(|t| {
      world_tilesets
         .iter()
         .position(|known| known == t)
         .unwrap_or(world_tilesets.len())
   });
   used
}

fn every_metatile(tilesets: &[String], metatiles: MetatileNames) -> Vec<String> {
   tilesets
      .iter()
      .flat_map(|t| {
         metatiles(t)
            .into_iter()
            .map(move |m| format!("{t}{SEPARATOR}{m}"))
      })
      .collect()
}

/// A map's dictionary, resolved.
pub fn names(map: &Json, metatiles: MetatileNames) -> Vec<String> {
   if uses_all(map) {
      every_metatile(&tilesets(map, &[]), metatiles)
   } else {
      listed_names(map)
   }
}

/// The dictionary index of a metatile, added when missing. A map that lists its tilesets takes only theirs.
pub fn index_of(map: &mut Json, name: &str, metatiles: MetatileNames) -> Outcome<usize> {
   if let Some(listed) = map.list("tilesets").map(|listed| texts(listed))
      && !listed.iter().any(|t| t == tileset_of(name))
   {
      let offered = if listed.is_empty() {
         "none".to_string()
      } else {
         listed.join(", ")
      };
      refuse!(
         "{} is not from one of this map's tilesets ({offered})",
         repr_text(name)
      );
   }

   if uses_all(map) {
      let found = names(map, metatiles).iter().position(|known| known == name);
      return found.ok_or_else(|| {
         StudioError::new(format!(
            "{} is not a metatile of this map's tilesets",
            repr_text(name)
         ))
      });
   }

   let dictionary = map.list_or_new("metatiles");

   if let Some(found) = dictionary.iter().position(|known| known.as_text() == Some(name)) {
      return Ok(found);
   }

   if dictionary.len() >= MAX_METATILES {
      refuse!("the map's metatile dictionary is full ({MAX_METATILES} entries)");
   }

   dictionary.push(name.into());
   Ok(dictionary.len() - 1)
}

/// Drops dictionary entries no layer or border uses, renumbering the cells.
pub fn compact(map: &mut Json) -> Outcome<()> {
   let Some(count) = map.list("metatiles").map(Vec::len) else {
      return Ok(());
   };

   let mut used = HashSet::new();
   each_entry(map, |value| {
      used.insert(value);
      Ok(value)
   })?;
   let kept: Vec<usize> = (0..count).filter(|&i| used.contains(&(i as i64))).collect();

   if kept.len() == count {
      return Ok(());
   }

   let new_index: HashMap<i64, i64> = kept
      .iter()
      .enumerate()
      .map(|(new, &old)| (old as i64, new as i64))
      .collect();
   each_entry(map, |value| {
      new_index.get(&value).copied().ok_or_else(|| {
         StudioError::new(format!(
            "the map is damaged: a cell shows metatile {value}, past its dictionary"
         ))
      })
   })?;

   let names = map.list_or_new("metatiles");
   *names = kept.iter().map(|&i| names[i].clone()).collect();
   Ok(())
}

/// Sets the tilesets a map draws from. Refused while metatiles of a tileset left out are still painted. An "all"
/// dictionary is renumbered, so the map shows the same metatiles.
pub fn set_tilesets(
   map: &mut Json,
   new_tilesets: &[String],
   world_tilesets: &[String],
   metatiles: MetatileNames,
) -> Outcome<()> {
   let chosen = distinct(new_tilesets.iter().cloned());

   if let Some(unknown) = chosen.iter().find(|t| !world_tilesets.contains(t)) {
      refuse!("the world has no tileset {}", repr_text(unknown));
   }

   if uses_all(map) {
      let old = names(map, metatiles);
      renumber(map, &old, &every_metatile(&chosen, metatiles))?;
   } else {
      compact(map)?;
      let mut painted = distinct(listed_names(map).iter().map(|name| tileset_of(name).to_string()));
      painted.retain(|t| !chosen.contains(t));
      painted.sort();

      if !painted.is_empty() {
         refuse!(
            "metatiles of {} are still painted on this map; erase them first",
            painted.join(", ")
         );
      }
   }

   map.set("tilesets", Json::array(chosen));
   Ok(())
}

/// Makes a map's dictionary "all", or the list of metatiles painted; the map looks the same.
pub fn set_uses_all(map: &mut Json, all: bool, metatiles: MetatileNames) -> Outcome<()> {
   if all == uses_all(map) {
      return Ok(());
   }

   if !all {
      map.set("metatiles", Json::array(names(map, metatiles)));
      return compact(map);
   }

   if map.list("tilesets").is_none() {
      refuse!("an \"all\" dictionary needs the map's tilesets (choose them first)");
   }

   let old = listed_names(map);
   renumber(map, &old, &every_metatile(&tilesets(map, &[]), metatiles))?;
   map.set("metatiles", ALL_METATILES);
   Ok(())
}

/// Keeps a map whose dictionary is every metatile of its tilesets showing the same metatiles, after one of them was
/// changed from the metatiles before.
pub fn follow_order(
   map: &mut Json,
   tileset: &str,
   before: &[String],
   metatiles: MetatileNames,
) -> Outcome<()> {
   if !uses_all(map) {
      return Ok(());
   }

   let used = tilesets(map, &[]);
   let old = every_metatile(&used, &|name| {
      if name == tileset {
         before.to_vec()
      } else {
         metatiles(name)
      }
   });
   renumber(map, &old, &every_metatile(&used, metatiles))
}

/// Whether a map's list of painted metatiles has one.
pub fn lists(map: &Json, name: &str) -> bool {
   map.entries("metatiles")
      .iter()
      .any(|listed| listed.as_text() == Some(name))
}

/// Renames a metatile in a map's list of painted ones.
pub fn rename(map: &mut Json, old: &str, new: &str) {
   let listed = map.list_mut("metatiles").into_iter().flatten();

   for name in listed.filter(|name| name.as_text() == Some(old)) {
      *name = new.into();
   }
}

// -- behaviors -------------------------------------------------------------------------------------------------------

/// A map's behavior dictionary; without one it is the world's first behavior.
pub fn behaviors(map: &Json, world_behaviors: &[String]) -> Vec<String> {
   match map.list("behaviors") {
      Some(listed) if !listed.is_empty() => texts(listed),
      _ => vec![
         world_behaviors
            .first()
            .map_or(DEFAULT_BEHAVIOR, String::as_str)
            .to_string(),
      ],
   }
}

/// The behavior name of a painted cell ("?" past the dictionary).
pub fn behavior_name(map: &Json, cell: i64, world_behaviors: &[String]) -> String {
   let index = AttributeField::Behavior.get(cell) as usize;
   behaviors(map, world_behaviors)
      .into_iter()
      .nth(index)
      .unwrap_or_else(|| UNKNOWN_BEHAVIOR.to_string())
}

/// The behavior dictionary index of a world behavior, added when missing.
pub fn behavior_index(map: &mut Json, name: &str, world_behaviors: &[String]) -> Outcome<i64> {
   if !world_behaviors.iter().any(|known| known == name) {
      refuse!("the world has no behavior {}", repr_text(name));
   }

   let mut listed = behaviors(map, world_behaviors);
   let index = listed
      .iter()
      .position(|known| known == name)
      .unwrap_or(listed.len());

   if index == listed.len() {
      if index >= MAX_BEHAVIORS {
         refuse!("the map's behavior dictionary is full ({MAX_BEHAVIORS} entries)");
      }

      listed.push(name.to_string());
   }

   map.set("behaviors", Json::array(listed));
   Ok(index as i64)
}

/// Drops behavior entries no cell uses, renumbering the cells. Entry 0 always stays: new cells have it.
pub fn compact_behaviors(map: &mut Json) -> Outcome<()> {
   let listed = map.entries("behaviors").to_vec();

   if listed.len() <= 1 {
      return Ok(());
   }

   let mut used = HashSet::from([0]);
   each_attribute(map, |cell| {
      used.insert(AttributeField::Behavior.get(cell));
      Ok(cell)
   })?;
   let kept: Vec<i64> = (0..listed.len() as i64).filter(|i| used.contains(i)).collect();

   if kept.len() == listed.len() {
      return Ok(());
   }

   map.set(
      "behaviors",
      Json::array(kept.iter().map(|&i| listed[i as usize].clone())),
   );
   each_attribute(map, |cell| {
      let old = AttributeField::Behavior.get(cell);
      let new = kept.iter().position(|&i| i == old);
      new.map_or_else(
         || {
            Err(StudioError::new(format!(
               "the map is damaged: a cell has behavior {old}, past its dictionary"
            )))
         },
         |new| AttributeField::Behavior.with(cell, new as i64),
      )
   })
}

// -- helpers ---------------------------------------------------------------------------------------------------------

/// Renumbers a map's cells from one dictionary to another, by name.
fn renumber(map: &mut Json, old: &[String], next: &[String]) -> Outcome<()> {
   if next.len() > MAX_METATILES {
      refuse!(
         "the map's tilesets offer {} metatiles; a dictionary holds {MAX_METATILES}",
         next.len()
      );
   }

   if old == next {
      return Ok(());
   }

   let position: HashMap<&str, i64> = next
      .iter()
      .enumerate()
      .map(|(i, name)| (name.as_str(), i as i64))
      .collect();
   each_entry(map, |value| {
      let name = usize::try_from(value).ok().and_then(|i| old.get(i));
      name
         .and_then(|name| position.get(name.as_str()).copied())
         .ok_or_else(|| {
            let shown = name.map_or_else(|| value.to_string(), |name| repr_text(name));
            StudioError::new(format!(
               "metatile {shown} is painted on this map but leaves its dictionary; erase it first"
            ))
         })
   })
}

fn replace(row: &mut JsonArray, change: &mut dyn FnMut(i64) -> Outcome<i64>) -> Outcome<()> {
   for value in row.iter_mut() {
      if let Json::Integer(old) = value {
         *old = change(*old)?;
      }
   }

   Ok(())
}

/// Changes every attribute cell.
fn each_attribute(map: &mut Json, mut change: impl FnMut(i64) -> Outcome<i64>) -> Outcome<()> {
   for chunk in map.list_mut("chunks").into_iter().flatten() {
      for row in chunk
         .list_mut("cells")
         .into_iter()
         .flatten()
         .filter_map(Json::as_array_mut)
      {
         replace(row, &mut change)?;
      }
   }

   Ok(())
}

/// Changes every dictionary index: the border's patterns, then the chunks' grids.
fn each_entry(map: &mut Json, mut change: impl FnMut(i64) -> Outcome<i64>) -> Outcome<()> {
   let border = map.get_mut("border").and_then(|border| border.list_mut("layers"));

   for pattern in border.into_iter().flatten().filter_map(Json::as_array_mut) {
      replace(pattern, &mut change)?;
   }

   for chunk in map.list_mut("chunks").into_iter().flatten() {
      for grid in chunk
         .list_mut("layers")
         .into_iter()
         .flatten()
         .filter_map(Json::as_array_mut)
      {
         for row in grid.iter_mut().filter_map(Json::as_array_mut) {
            replace(row, &mut change)?;
         }
      }
   }

   Ok(())
}

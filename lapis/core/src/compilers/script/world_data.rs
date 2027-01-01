//! What scripts read of the world: its maps, places, levels and vehicles, and the flags and variables its maps use.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use indexmap::IndexMap;

use super::super::manifests::{asset_key, shown};
use super::super::map_compiler;
use super::super::world::rules::{FlightPoint, ON_FOOT, plain_text, read_flight_points};
use super::battle_data::file_name;
use super::language::{LEVEL_WORDS, index_in};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json};
use crate::python_text::words;
use crate::refuse;

/// The names of the world's vehicle classes as the scripts' compiler lists them: an entry that is no class by what it
/// holds, since the world's own compiler is the one that refuses it.
pub fn vehicle_names(world: &Json) -> Vec<String> {
   let name = |class: &Json| match class {
      Json::Object(_) => plain_text(class.get("name").unwrap_or(&Json::Null)),
      other => plain_text(other),
   };

   match world.get("vehicle_classes") {
      None => vec![ON_FOOT.to_string()],
      Some(listed) => listed.as_array().into_iter().flatten().map(name).collect(),
   }
}

/// Most object kinds of a world.
const MAX_OBJECT_KINDS: usize = 0xFE;

/// The world's list of worlds, regions and subregions.
const TREE_KEY: &str = "worlds";

/// Something flags or variables are named by: whether it is a flag, and its name.
pub type StateName = (bool, String);

/// What scripts read of a world.
#[derive(Clone, Debug, Default)]
pub struct WorldData {
   /// The maps, in order.
   pub maps: Vec<String>,
   /// The behaviors' names.
   pub behaviors: Vec<String>,
   /// The kinds of objects.
   pub object_kinds: Vec<String>,
   /// The map tags.
   pub map_tags: Vec<String>,
   /// The flight points.
   pub flight_points: Vec<FlightPoint>,
   /// Whether a map records an escape point.
   pub has_escape: bool,
   /// The darkest level.
   pub darkest: i64,
   /// Whether a map starts dark.
   pub is_dark: bool,
   /// The places plants grow at.
   pub plot_places: Vec<String>,
   /// The plants.
   pub crops: Vec<String>,
   /// Every map's override sets.
   pub override_sets: Vec<String>,
   /// The flags and variables the override sets last by.
   pub override_states: Vec<StateName>,
   /// The names of the levels of the worlds tree with their numbers, by [`LEVEL_WORDS`].
   pub levels: [IndexMap<String, usize>; LEVEL_WORDS.len()],
}

/// A file as it was last read: when it was written, its size and what it holds.
type Remembered = (SystemTime, u64, Rc<Json>);

thread_local! {
   /// The world and map manifests read so far, so a compile does not parse every map again.
   static FILES: RefCell<HashMap<PathBuf, Remembered>> = RefCell::default();
}

/// Reads a JSON file, or gives what it held when it has not changed since.
pub fn read_unchanged(path: &Path) -> Outcome<Rc<Json>> {
   let failed = |e: std::io::Error| StudioError::new(super::super::text_encoder::system_reason(&e));
   let facts = fs::metadata(path).map_err(failed)?;
   let written = facts.modified().map_err(failed)?;

   let known = FILES.with_borrow(|files| {
      files
         .get(path)
         .filter(|(when, size, _)| *when == written && *size == facts.len())
         .map(|(.., value)| value.clone())
   });

   if let Some(value) = known {
      return Ok(value);
   }

   let value = Rc::new(json::parse(&fs::read_to_string(path).map_err(failed)?)?);
   FILES.with_borrow_mut(|files| files.insert(path.to_path_buf(), (written, facts.len(), value.clone())));
   Ok(value)
}

/// A value as text: texts as they are, anything else as messages show it.
fn plain(value: Option<&Json>) -> String {
   match value {
      Some(Json::Text(text)) => text.clone(),
      other => shown(other),
   }
}

fn names_in(list: &[Json], key: &str) -> Vec<String> {
   let objects = list.iter().filter(|entry| entry.as_object().is_some());
   objects.map(|entry| plain(entry.get(key))).collect()
}

/// The maps of a world that can be read.
fn read_maps<'a>(world: &'a Json, folder: &'a Path) -> impl Iterator<Item = (PathBuf, Rc<Json>)> + 'a {
   let maps = world.get("maps").and_then(Json::as_object);
   maps.into_iter().flatten().filter_map(|(_, relative)| {
      let path = folder.join(plain(Some(relative)));
      let map = read_unchanged(&path).ok()?;
      Some((path, map))
   })
}

impl WorldData {
   /// Reads a world manifest and its maps. Maps that cannot be read are passed over: the map compiler reports them.
   pub fn load(path: &Path) -> Outcome<Self> {
      let file = file_name(path);
      let world = read_unchanged(path)?;

      if world.as_object().is_none() {
         refuse!("{file}: not a world manifest");
      }

      let in_file = |e: StudioError| StudioError::new(format!("{file}: {e}"));
      let maps: Vec<String> = world
         .get("maps")
         .and_then(Json::as_object)
         .map(|maps| maps.keys().cloned().collect())
         .unwrap_or_default();
      let rules = map_compiler::rules_of(&world);
      let plots = world.get("plots").filter(|plots| plots.as_object().is_some());
      let plot_names =
         |list: &str, key: &str| plots.map_or(Vec::new(), |plots| names_in(plots.entries(list), key));
      let behaviors = match world.has("behaviors") {
         true => names_in(world.entries("behaviors"), "name"),
         false => vec!["normal".to_string()],
      };
      let mut data = Self {
         behaviors,
         object_kinds: map_compiler::name_list(&world, "object_kinds", MAX_OBJECT_KINDS).map_err(in_file)?,
         map_tags: rules.as_ref().map(|rules| rules.tags.clone()).unwrap_or_default(),
         flight_points: read_flight_points(&world, &maps).map_err(in_file)?,
         darkest: rules.map_err(in_file)?.darkest,
         plot_places: plot_names("places", "name"),
         crops: plot_names("crops", "id"),
         levels: level_names(&world),
         maps,
         ..Self::default()
      };

      for (_, map) in read_maps(&world, path.parent().unwrap_or(Path::new(""))) {
         data.add_map(&map);
      }

      for level in levels(&world) {
         let field = level.get("rules").and_then(|rules| rules.get("field"));
         data.add_field_rules(field);
      }

      Ok(data)
   }

   /// The names of a level of the worlds tree with their numbers.
   pub fn level(&self, word: &str) -> &IndexMap<String, usize> {
      &self.levels[index_in(&LEVEL_WORDS, word).unwrap_or(0)]
   }

   fn add_field_rules(&mut self, rules: Option<&Json>) {
      let Some(rules) = rules else {
         return;
      };
      self.has_escape |= rules.get("escape_point").and_then(Json::as_bool) == Some(true);
      self.is_dark |= rules.integer("darkness").is_some_and(|level| level > 0);
   }

   fn add_map(&mut self, map: &Json) {
      self.add_field_rules(Some(map));
      let sets = map.entries("override_sets").iter();

      for set in sets.filter(|set| set.as_object().is_some()) {
         self.override_sets.push(plain(set.get("name")));

         for (key, is_flag) in [("flag", true), ("var", false)] {
            if let Some(name) = set.get("persist").and_then(|persist| persist.get(key)) {
               self.override_states.push((is_flag, plain(Some(name))));
            }
         }
      }
   }
}

/// Every level of the worlds tree: worlds first, then regions, then subregions.
fn levels(world: &Json) -> Vec<&Json> {
   let is_object = |level: &&Json| level.as_object().is_some();
   let worlds: Vec<&Json> = world.entries(TREE_KEY).iter().filter(is_object).collect();
   let regions: Vec<&Json> = worlds
      .iter()
      .flat_map(|level| level.entries("regions"))
      .filter(is_object)
      .collect();
   let subregions: Vec<&Json> = regions
      .iter()
      .flat_map(|level| level.entries("subregions"))
      .filter(is_object)
      .collect();
   [worlds, regions, subregions].concat()
}

/// The names of the levels with their numbers.
fn level_names(world: &Json) -> [IndexMap<String, usize>; LEVEL_WORDS.len()] {
   let mut names: [IndexMap<String, usize>; LEVEL_WORDS.len()] = Default::default();

   fn add(names: &mut IndexMap<String, usize>, level: &Json) {
      let next = names.len();
      names.entry(plain(level.get("name"))).or_insert(next);
   }

   let is_object = |level: &&Json| level.as_object().is_some();

   for tree in world.entries(TREE_KEY).iter().filter(is_object) {
      add(&mut names[0], tree);

      for region in tree.entries("regions").iter().filter(is_object) {
         add(&mut names[1], region);

         for subregion in region.entries("subregions").iter().filter(is_object) {
            add(&mut names[2], subregion);
         }
      }
   }

   names
}

/// The flags and variables the maps of a world use in their events and objects, and the maps read.
pub fn state_uses(world: &Json, folder: &Path) -> (HashSet<StateName>, Vec<PathBuf>) {
   let mut uses = HashSet::new();
   let mut files = Vec::new();

   for (path, map) in read_maps(world, folder) {
      files.push(path);
      let events = map.get("events");
      let events = ["triggers", "signs"]
         .into_iter()
         .flat_map(|kind| events.map_or(&[][..], |events| events.entries(kind)));

      for event in events {
         add_uses(event, &mut uses);
      }

      for object in map.entries("objects") {
         add_uses(object, &mut uses);

         if let Some(until) = object.get("spotter").and_then(|spotter| spotter.text("until")) {
            uses.insert((true, until.to_string()));
         }

         for page in object.entries("pages") {
            if let Some(when) = page.get("when") {
               add_uses(when, &mut uses);
            }
         }

         let steps = object
            .get("route")
            .map_or(&[][..], |route| route.entries("steps"));

         for step in steps.iter().filter_map(Json::as_text) {
            if let ["set" | "clear", flag] = words(step)[..] {
               uses.insert((true, flag.to_string()));
            }
         }
      }
   }

   (uses, files)
}

fn add_uses(item: &Json, uses: &mut HashSet<StateName>) {
   for (key, is_flag) in [("flag", true), ("var", false)] {
      if let Some(name) = item.text(key) {
         uses.insert((is_flag, name.to_string()));
      }
   }
}

/// The key of a map.
pub fn map_key(name: &str) -> u32 {
   asset_key("map", name, "map").unwrap_or_default()
}

#[cfg(test)]
mod tests {
   use super::*;

   fn named(world: &str) -> Vec<String> {
      vehicle_names(&json::parse(world).expect("a world"))
   }

   #[test]
   fn vehicle_classes_are_listed_even_when_they_are_damaged() {
      assert_eq!(named("{}"), ["foot"]);
      assert_eq!(named(r#"{"vehicle_classes": "x"}"#), [""; 0]);
      assert_eq!(
         named(r#"{"vehicle_classes": ["foot", {"name": "bike"}, 5, {}]}"#),
         ["foot", "bike", "5", "None"]
      );
   }
}

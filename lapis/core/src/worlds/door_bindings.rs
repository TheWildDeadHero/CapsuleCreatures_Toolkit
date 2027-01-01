//! The world's doors by metatile: which door opens on every cell that shows a metatile.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::{Cell, World, game_file};
use crate::compilers::compiled_map::UNPAINTED;
use crate::compilers::world::rules::plain_text;
use crate::compilers::world::settings::{self, ANY_TILESET};
use crate::error::Outcome;
use crate::json::{self, Json};
use crate::refuse;

const BINDINGS_KEY: &str = "doors";

/// The key of a warp's own door.
const WARP_DOOR_KEY: &str = "door";

/// The project's key of the asset manifest.
const ASSETS_KEY: &str = "assets";

/// The name of an asset manifest near a world that no project names.
const ASSETS_FILE: &str = "assets.json";

/// The kind of a door asset.
const DOOR_KIND: &str = "door";

/// The fields of a binding.
pub const FIELDS: [&str; 3] = ["tileset", "metatile", "door"];

/// A cell of a map with a door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorCell {
   /// The cell.
   pub cell: Cell,
   /// The door, as "door:NAME".
   pub door: String,
   /// What gives it the door: "warp N" or "metatile TILESET/NAME".
   pub source: String,
}

/// The bindings.
pub fn of(world: &Json) -> &[Json] {
   world.entries(BINDINGS_KEY)
}

fn store(world: &mut Json, bindings: Vec<Json>) -> Outcome<()> {
   let bindings = Json::object([(BINDINGS_KEY, Json::Array(bindings))]);
   settings::read_doors(&bindings, &IndexMap::new(), &IndexMap::new())?;
   world.set(
      BINDINGS_KEY,
      bindings.get(BINDINGS_KEY).cloned().unwrap_or_default(),
   );
   Ok(())
}

/// Binds a door to every cell that shows a metatile, of a tileset or ("*") of any. Gives the binding's place.
pub fn add(world: &mut Json, tileset: &str, metatile: &str, door: &str) -> Outcome<usize> {
   let mut bindings = of(world).to_vec();
   bindings.push(Json::object([
      (FIELDS[0], tileset.into()),
      (FIELDS[1], metatile.into()),
      (FIELDS[2], door.into()),
   ]));
   let place = bindings.len() - 1;
   store(world, bindings)?;
   Ok(place)
}

fn known(world: &Json, index: i64) -> Outcome<usize> {
   let count = of(world).len();

   match usize::try_from(index).ok().filter(|index| *index < count) {
      Some(index) => Ok(index),
      None => refuse!("no door binding {index}"),
   }
}

/// Changes fields of a binding.
pub fn set(world: &mut Json, index: i64, fields: &[(&str, &str)]) -> Outcome<()> {
   let index = known(world, index)?;
   let mut bindings = of(world).to_vec();
   fields
      .iter()
      .for_each(|(key, value)| bindings[index].set(key, *value));
   store(world, bindings)
}

/// Removes a binding.
pub fn remove(world: &mut Json, index: i64) -> Outcome<()> {
   let index = known(world, index)?;
   let bindings = world.list_or_new(BINDINGS_KEY);
   bindings.remove(index);

   if bindings.is_empty() {
      world.remove(BINDINGS_KEY);
   }

   Ok(())
}

/// The doors of a map's warps.
fn warp_doors(map: &Json) -> Vec<DoorCell> {
   let warps = map
      .get("events")
      .map(|events| events.entries("warps"))
      .unwrap_or_default();
   let door = |(i, warp): (usize, &Json)| {
      let door = warp.get(WARP_DOOR_KEY)?;
      let [x, y] = warp.entries("at") else {
         return None;
      };
      let cell = Cell::new(
         i32::try_from(x.as_integer()?).ok()?,
         i32::try_from(y.as_integer()?).ok()?,
      );
      Some(DoorCell {
         cell,
         door: plain_text(door),
         source: format!("warp {i}"),
      })
   };
   warps.iter().enumerate().filter_map(door).collect()
}

/// The cells of a map that have a door (or one door): its warps' first, then those that show a bound metatile. While
/// the map does not compile, its warps' only.
pub fn cells(world: &World, map_name: &str, door: Option<&str>) -> Outcome<Vec<DoorCell>> {
   let mut found = warp_doors(&world.map(map_name)?.data());
   found.retain(|cell| door.is_none_or(|door| cell.door == door));

   let file = world.file().data();
   let rules: Vec<&Json> = of(&file)
      .iter()
      .filter(|binding| door.is_none_or(|door| binding.text(FIELDS[2]) == Some(door)))
      .collect();
   let Ok(map) = world.compiled_map(map_name) else {
      return Ok(found);
   };
   let mut bound: HashMap<u16, (&str, &str)> = HashMap::new();

   for (id, name) in (0u16..).zip(&map.dictionary) {
      let Some((tileset, metatile)) = name.split_once('/') else {
         continue;
      };
      let rule = rules.iter().find(|rule| {
         let of = rule.text(FIELDS[0]);
         rule.text(FIELDS[1]) == Some(metatile) && (of == Some(ANY_TILESET) || of == Some(tileset))
      });

      if let Some(door) = rule.and_then(|rule| rule.text(FIELDS[2])) {
         bound.insert(id, (door, name));
      }
   }

   if bound.is_empty() {
      return Ok(found);
   }

   let taken: HashSet<Cell> = found.iter().map(|door| door.cell).collect();
   let free = map
      .cell_area()
      .cells()
      .filter(|cell| !taken.contains(cell) && map.attribute_at(*cell) != UNPAINTED);

   for cell in free {
      let mut shown = (0..map.layers.len()).filter_map(|layer| bound.get(&map.metatile_at(layer, cell)));

      if let Some((door, name)) = shown.next() {
         found.push(DoorCell {
            cell,
            door: door.to_string(),
            source: format!("metatile {name}"),
         });
      }
   }

   Ok(found)
}

/// A cell a door is bound to, for previews: on a preferred map when it has one, else on the first map that does.
pub fn anchor(world: &World, door: &str, preferred: Option<&str>) -> Option<(String, DoorCell)> {
   let tilesets: Vec<String> = {
      let file = world.file().data();
      let bindings = of(&file).iter();
      bindings
         .filter(|binding| binding.text(FIELDS[2]) == Some(door))
         .filter_map(|binding| binding.text(FIELDS[0]))
         .map(str::to_string)
         .collect()
   };
   let any = tilesets.iter().any(|tileset| tileset == ANY_TILESET);
   let names = world.map_names();
   let first = names.iter().filter(|name| preferred == Some(name));
   let others = names.iter().filter(|name| {
      let draws = || {
         let used = world.map_head(name).tilesets;
         used.iter().any(|tileset| tilesets.contains(tileset))
      };
      preferred != Some(name) && (any || draws())
   });
   first.chain(others).find_map(|name| {
      let found = cells(world, name, Some(door)).ok()?.into_iter().next()?;
      Some((name.clone(), found))
   })
}

/// Files of a name in the folder of a file and the one above, and in the folders in them, the nearest first.
pub fn nearby(file: &Path, name: &str) -> Vec<PathBuf> {
   let mut found: Vec<PathBuf> = Vec::new();

   for folder in file.ancestors().skip(1).take(2) {
      let inside = std::fs::read_dir(folder).into_iter().flatten().flatten();
      let mut folders: Vec<PathBuf> = inside
         .map(|entry| entry.path())
         .filter(|path| path.is_dir())
         .collect();
      folders.sort();
      folders.insert(0, folder.to_path_buf());

      for path in folders.into_iter().map(|folder| folder.join(name)) {
         if path.is_file() && !found.contains(&path) {
            found.push(path);
         }
      }
   }

   found
}

/// The asset manifests a world's doors come from: its game's, or those near the world.
pub fn asset_manifests(world: &World) -> Vec<PathBuf> {
   let path = world.file().path();

   match game_file::named_by_game(path, ASSETS_KEY) {
      Some(named) => vec![named],
      None => nearby(path, ASSETS_FILE),
   }
}

/// The doors a world can bind: the door assets of its game and the ones it names already.
pub fn door_keys(world: &World) -> Vec<String> {
   let mut keys: BTreeSet<String> = of(&world.file().data())
      .iter()
      .filter_map(|binding| binding.text(FIELDS[2]))
      .map(str::to_string)
      .collect();

   for manifest in asset_manifests(world)
      .iter()
      .filter_map(|path| json::load(path).ok())
   {
      let assets = manifest.entries("assets").iter();
      let doors = assets.filter(|asset| asset.text("kind") == Some(DOOR_KIND));
      keys.extend(doors.filter_map(|asset| asset.text("key")).map(str::to_string));
   }

   keys.into_iter().collect()
}

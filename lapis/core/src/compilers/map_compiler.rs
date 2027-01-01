//! Compiles a map manifest (capsule.map/2) against its tilesets: tiles without repeats, palette banks, chunks and the
//! border. It refuses what the engine's map compiler refuses.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};

use super::colors::Color5;
use super::compiled_map::{
   CompiledChunk, CompiledLayer, CompiledMap, ENTRY_BANK_SHIFT, MapAnimation, NO_METATILE, OverrideCell,
   OverrideLook, OverrideSet, UNPAINTED,
};
use super::manifests::{
   asset_key, check_keys, flag, integer, integer_or, list, map_without_extensions, shown, strip,
};
use super::quantizer::MAX_COLORS;
use super::tile::Tile;
use super::tileset::{Metatile, Palette, Sheet, TileRef, Tileset};
use super::tileset_compiler::{MAX_ANIMATION_TARGETS, MAX_ENTRY};
use super::world::rules::read_darkness;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::format::{
   ALL_METATILES, AttributeField, CELL_BITS, CHUNK, CHUNK_CELLS, Cell, CellArea, DEFAULT_BACKDROP,
   DEFAULT_BEHAVIOR, DEFAULT_PURPOSE, LAYER_CONTENT, MAP_SCHEMA, MAX_ANIMATIONS, MAX_BEHAVIORS, MAX_BG,
   MAX_BORDER_SIZE, MAX_LAYERS, MAX_MAP_TAGS, MAX_METATILES, MAX_PALETTES, MAX_PRIORITY, MAX_TILES,
   METATILE_TILES, PURPOSES,
};
use crate::worlds::map_cells;

mod overrides;
mod tiles;

const MIN_CHUNK_POSITION: i64 = -2048;
const MAX_CHUNK_POSITION: i64 = 2047;

/// Chunk positions the rectangle around a map's chunks may hold (64 x 64).
const MAX_CHUNK_POSITIONS: i32 = 4096;

const MIN_COORDINATE: i64 = i16::MIN as i64;
const MAX_COORDINATE: i64 = i16::MAX as i64;

/// Farthest side of the area around the player that objects appear in, in cells.
pub const MAX_VIEW_CELLS: i64 = 127;

const VIEW_SIDES: usize = 4;

/// Most override sets of a map.
pub const MAX_OVERRIDE_SETS: usize = 32;

/// Lowest and highest value of a variable an override set lasts through.
pub const OVERRIDE_VALUES: (i64, i64) = (i16::MIN as i64, i16::MAX as i64);

/// Map kinds a world may name.
pub const MAX_MAP_KINDS: usize = 254;

/// Map flag: running is off.
const NO_RUN: i64 = 1;

/// Map flag: an escape point.
const ESCAPE_POINT: i64 = 2;

const MAP_KEYS: &[&str] = &[
   "schema",
   "id",
   "tilesets",
   "layers",
   "metatiles",
   "behaviors",
   "chunks",
   "border",
   "backdrop",
   "encounters",
   "area",
   "events",
   "objects",
   "location",
   "can_run",
   "darkness",
   "tags",
   "kind",
   "escape_point",
   "object_view",
   "stacked_objects",
   "unpainted_events",
   "override_sets",
];

/// Keys only the world's tree of worlds, regions and subregions reads; a world without that tree refuses them.
pub const TREE_ONLY_MAP_KEYS: &[&str] = &["flight_menu", "rule_modules", "transition", "fade_rules"];
const LAYER_KEYS: &[&str] = &["bg", "priority", "content", "purpose"];
const CHUNK_KEYS: &[&str] = &["at", "cells", "layers"];
const BORDER_KEYS: &[&str] = &["size", "layers", "phase"];
const OVERRIDE_SET_KEYS: &[&str] = &["name", "persist", "cells"];
const PERSIST_KEYS: &[&str] = &["flag", "var", "value"];
const OVERRIDE_CELL_KEYS: &[&str] = &["cell", "layer", "metatile", "entries"];

/// Layer purposes in the order the engine's message lists them.
const PURPOSE_LIST: &str = "unused, terrain, geometry, canopy, infrastructure, backdrop, environment_effect";

/// The compiled tilesets a map may use, by name.
pub type Tilesets = IndexMap<String, Rc<Tileset>>;

/// What a map's compile takes from its world.
#[derive(Clone, Debug)]
pub struct WorldRules {
   /// The world's behavior names, in order.
   pub behaviors: Vec<String>,
   /// The world's map tags.
   pub tags: Vec<String>,
   /// The world's darkest level.
   pub darkest: i64,
   /// The world's map kinds.
   pub kinds: Vec<String>,
}

/// Reads what a map's compile takes from its world.
pub fn rules_of(world: &Json) -> Outcome<WorldRules> {
   let objects = world
      .entries("behaviors")
      .iter()
      .filter(|behavior| behavior.as_object().is_some());
   let mut behaviors: Vec<String> = objects
      .map(|b| b.text("name").unwrap_or("?").to_string())
      .collect();

   if behaviors.is_empty() {
      behaviors.push(DEFAULT_BEHAVIOR.to_string());
   }

   let darkest = read_darkness(world)?.len();

   Ok(WorldRules {
      behaviors,
      tags: name_list(world, "map_tags", MAX_MAP_TAGS)?,
      darkest: darkest as i64,
      kinds: name_list(world, "map_kinds", MAX_MAP_KINDS)?,
   })
}

/// A list of distinct names of the world.
pub(super) fn name_list(world: &Json, key: &str, most: usize) -> Outcome<Vec<String>> {
   let message = format!("world: {key} must be a list of at most {most} distinct names");
   let listed = list(world, key, &message)?;
   let names: IndexSet<String> = listed
      .iter()
      .filter_map(Json::as_text)
      .filter(|name| !name.is_empty())
      .map(str::to_string)
      .collect();

   if listed.len() > most || names.len() != listed.len() {
      refuse!("{message}");
   }

   Ok(names.into_iter().collect())
}

/// Compiles a map by its name in the world.
pub fn compile(name: &str, source: &Json, tilesets: &Tilesets, rules: &WorldRules) -> Outcome<CompiledMap> {
   let at = format!("map {}", repr_text(name));
   let map = map_without_extensions(strip(source));

   if let Some(key) = TREE_ONLY_MAP_KEYS.iter().find(|key| map.has(key)) {
      refuse!("{at}: {key} needs the world's worlds tree");
   }

   check_keys(Some(&map), MAP_KEYS, &at)?;

   if map.text("schema") != Some(MAP_SCHEMA) {
      refuse!("{at}: schema must be '{MAP_SCHEMA}'");
   }

   let mut compiler = MapCompiler {
      at: &at,
      map: &map,
      tilesets,
      rules,
      layers: Vec::new(),
      dictionary: Vec::new(),
      metatiles: Vec::new(),
      behaviors: Vec::new(),
      tiles: Vec::new(),
      animations: Vec::new(),
      banks: IndexSet::new(),
   };
   compiler.run(name)
}

struct MapCompiler<'a> {
   at: &'a str,
   map: &'a Json,
   tilesets: &'a Tilesets,
   rules: &'a WorldRules,
   layers: Vec<CompiledLayer>,
   dictionary: Vec<String>,
   metatiles: Vec<(&'a Tileset, &'a Metatile)>,
   behaviors: Vec<usize>,
   tiles: Vec<Tile>,
   animations: Vec<MapAnimation>,
   /// Palette groups by bank.
   banks: IndexSet<String>,
}

impl<'a> MapCompiler<'a> {
   fn run(&mut self, name: &str) -> Outcome<CompiledMap> {
      let at = self.at;
      let uses = self.read_tilesets()?;
      self.read_layers()?;
      self.read_dictionary(uses.as_deref())?;
      self.read_behaviors()?;

      let places_tiles = |t: &String| self.tilesets[t].place.is_some();
      let is_placed = uses.iter().flatten().any(places_tiles)
         || self.metatiles.iter().any(|(tileset, _)| tileset.place.is_some());
      let (entries, palettes) = if is_placed {
         let palettes = self.load_fixed(uses.as_deref())?;
         self.check_animations()?;
         let fixed = self.metatiles.iter().map(|(_, metatile)| match metatile {
            Metatile::Fixed(entries) => *entries,
            Metatile::Packed(_) => [0; METATILE_TILES],
         });
         (fixed.collect(), palettes)
      } else {
         let entries = self.pack_tiles()?;
         let palette_of = |group: &String| {
            let tileset = group.split('/').next().unwrap_or_default();
            self.tilesets[tileset].palettes[group]
         };
         (entries, self.banks.iter().map(palette_of).collect())
      };

      if self.tiles.len() > MAX_TILES {
         refuse!(
            "{at}: {} unique tiles; the map's VRAM holds {MAX_TILES}",
            self.tiles.len()
         );
      }

      let chunks = self.read_chunks()?;
      let chunk_index: HashMap<Cell, usize> = chunks
         .iter()
         .enumerate()
         .map(|(i, chunk)| (chunk.at, i))
         .collect();
      let grid = self.chunk_grid(&chunks)?;
      let (border_area, border) = self.read_border()?;
      let default_backdrop = Json::from(DEFAULT_BACKDROP);
      let backdrop = self.map.get("backdrop").unwrap_or(&default_backdrop);
      let backdrop = Color5::parse(Some(backdrop), &format!("{at} backdrop"))?;
      let can_run = flag(self.map, "can_run", true, at)?;
      let darkness = integer_or(
         self.map,
         "darkness",
         0,
         (0, self.rules.darkest),
         &format!("{at} darkness"),
      )?;
      let tags = read_tags(self.map, &self.rules.tags, at)?;
      let escape_point = flag(self.map, "escape_point", false, at)?;
      let kind = read_kind(self.map, &self.rules.kinds, at)?;

      Ok(CompiledMap {
         object_view: self.read_object_view()?,
         override_sets: self.read_override_sets(&chunk_index)?,
         key: asset_key("map", name, at)?,
         layers: std::mem::take(&mut self.layers),
         dictionary: std::mem::take(&mut self.dictionary),
         metatiles: entries,
         tiles: std::mem::take(&mut self.tiles),
         palettes,
         animations: std::mem::take(&mut self.animations),
         chunks,
         chunk_index,
         grid,
         border_area,
         border,
         backdrop,
         flags: if can_run { 0 } else { NO_RUN } | if escape_point { ESCAPE_POINT } else { 0 },
         darkness,
         tags,
         kind,
      })
   }

   // -- what the map uses --------------------------------------------------------------------------------------------

   fn read_tilesets(&self) -> Outcome<Option<Vec<String>>> {
      let Some(raw) = self.map.given("tilesets") else {
         return Ok(None);
      };
      let names: Option<IndexSet<&str>> = raw
         .as_array()
         .and_then(|listed| listed.iter().map(Json::as_text).collect());
      let Some(names) = names.filter(|names| Some(names.len()) == raw.as_array().map(Vec::len)) else {
         refuse!("{}: tilesets lists tileset names, each once", self.at);
      };

      if let Some(unknown) = names.iter().find(|name| !self.tilesets.contains_key(**name)) {
         refuse!("{}: tilesets: unknown tileset {}", self.at, repr_text(unknown));
      }

      Ok(Some(names.into_iter().map(str::to_string).collect()))
   }

   fn read_layers(&mut self) -> Outcome<()> {
      let message = format!("{}: layers lists up to {MAX_LAYERS} tile layers", self.at);
      let listed = list(self.map, "layers", &message)?;

      if listed.len() > MAX_LAYERS {
         refuse!("{message}");
      }

      for (i, layer) in listed.iter().enumerate() {
         let at = format!("{} layer {i}", self.at);
         check_keys(Some(layer), LAYER_KEYS, &at)?;
         let bg = integer(layer.get("bg"), 0, MAX_BG, &format!("{at} bg"))?;

         if self.layers.iter().any(|other| other.bg == bg) {
            refuse!("{at}: BG{bg} already holds another layer");
         }

         if layer.has("content") && layer.text("content") != Some(LAYER_CONTENT) {
            refuse!("{at}: content must be one of {LAYER_CONTENT} (other kinds come later)");
         }

         let purpose = if layer.has("purpose") {
            layer.text("purpose")
         } else {
            Some(DEFAULT_PURPOSE)
         };

         if !purpose.is_some_and(|purpose| PURPOSES.contains(&purpose)) {
            refuse!("{at}: purpose must be one of {PURPOSE_LIST}");
         }

         let priority = integer_or(
            layer,
            "priority",
            bg,
            (0, MAX_PRIORITY),
            &format!("{at} priority"),
         )?;
         self.layers.push(CompiledLayer { bg, priority });
      }

      Ok(())
   }

   fn read_dictionary(&mut self, uses: Option<&[String]>) -> Outcome<()> {
      let at = self.at;
      let raw = self.map.get("metatiles");
      let every: Vec<Json>;
      let listed = if raw.and_then(Json::as_text) == Some(ALL_METATILES) {
         let Some(uses) = uses else {
            refuse!("{at}: metatiles \"all\" needs the map's tilesets");
         };
         let names = uses
            .iter()
            .flat_map(|t| self.tilesets[t].metatiles.keys().map(move |m| format!("{t}/{m}")));
         every = names.map(Json::from).collect();
         Some(&every)
      } else {
         every = Vec::new();
         raw.map_or(Some(&every), Json::as_array)
      };
      let Some(listed) = listed.filter(|listed| listed.len() <= MAX_METATILES) else {
         refuse!("{at}: metatiles needs up to {MAX_METATILES} \"tileset/metatile\" names");
      };

      for (i, value) in listed.iter().enumerate() {
         let at = format!("{at} metatiles {i}");
         let parts = value
            .as_text()
            .and_then(|full| full.split_once('/'))
            .filter(|(_, name)| !name.contains('/'));
         let Some((from, metatile)) = parts else {
            refuse!("{at}: expected \"tileset/metatile\", got {}", shown(Some(value)));
         };
         let Some(tileset) = self.tilesets.get(from) else {
            refuse!("{at}: unknown tileset {}", repr_text(from));
         };

         if let Some(uses) = uses.filter(|uses| !uses.iter().any(|t| t == from)) {
            let offered = if uses.is_empty() {
               "none".to_string()
            } else {
               uses.join(", ")
            };
            refuse!(
               "{at}: {} is from tileset {}, which the map's tilesets ({offered}) leave out",
               shown(Some(value)),
               repr_text(from)
            );
         }

         let Some(found) = tileset.metatiles.get(metatile) else {
            refuse!(
               "{at}: tileset {} has no metatile {}",
               repr_text(from),
               repr_text(metatile)
            );
         };
         self.dictionary.push(format!("{from}/{metatile}"));
         self.metatiles.push((tileset, found));
      }

      Ok(())
   }

   fn read_behaviors(&mut self) -> Outcome<()> {
      let Some(raw) = self.map.get("behaviors") else {
         self.behaviors.push(0);
         return Ok(());
      };
      let Some(listed) = raw
         .as_array()
         .filter(|listed| (1..=MAX_BEHAVIORS).contains(&listed.len()))
      else {
         refuse!(
            "{}: behaviors lists 1-{MAX_BEHAVIORS} world behavior names",
            self.at
         );
      };
      let known = &self.rules.behaviors;

      for (i, value) in listed.iter().enumerate() {
         let Some(index) = known.iter().position(|name| value.as_text() == Some(name)) else {
            let (at, value) = (self.at, shown(Some(value)));
            refuse!(
               "{at} behaviors {i}: unknown behavior {value} (the world's: {})",
               known.join(", ")
            );
         };
         self.behaviors.push(index);
      }

      Ok(())
   }

   // -- tiles and palettes -------------------------------------------------------------------------------------------

   // -- chunks and border --------------------------------------------------------------------------------------------

   fn read_chunks(&self) -> Outcome<Vec<CompiledChunk>> {
      let listed = list(self.map, "chunks", &format!("{}: chunks must be a list", self.at))?;
      let mut seen: HashMap<Cell, usize> = HashMap::new();
      let mut chunks = Vec::with_capacity(listed.len());

      for (i, chunk) in listed.iter().enumerate() {
         let at = format!("{} chunk {i}", self.at);
         check_keys(Some(chunk), CHUNK_KEYS, &at)?;
         let [x, y] = chunk.entries("at") else {
            refuse!("{at}: at must be [chunk x, chunk y]");
         };
         let cell = Cell::new(
            integer(Some(x), MIN_CHUNK_POSITION, MAX_CHUNK_POSITION, &at)? as i32,
            integer(Some(y), MIN_CHUNK_POSITION, MAX_CHUNK_POSITION, &at)? as i32,
         );

         if let Some(first) = seen.insert(cell, i) {
            refuse!(
               "{at}: chunk {},{} appears twice (also chunk {first})",
               cell.x,
               cell.y
            );
         }

         let message = format!("{at}: cells must be {CHUNK} rows of {CHUNK} attribute cells or null");
         let cells = grid_values(chunk.get("cells"), &at, &message, |value, at| {
            self.attribute(value, at)
         })?;
         let message = format!(
            "{at}: layers holds one grid per tile layer ({})",
            self.layers.len()
         );
         let grids = list(chunk, "layers", &message)?;

         if grids.len() > self.layers.len() {
            refuse!("{message}");
         }

         let layers =
            (0..self.layers.len()).map(|k| self.tile_grid(grids.get(k), &format!("{at} layer {k}")));
         chunks.push(CompiledChunk {
            at: cell,
            cells,
            layers: layers.collect::<Outcome<_>>()?,
         });
      }

      if chunks.is_empty() {
         // A blank map is one unpainted chunk.
         let layers = self
            .layers
            .iter()
            .map(|_| vec![NO_METATILE; CHUNK_CELLS])
            .collect();
         chunks.push(CompiledChunk {
            at: Cell::new(0, 0),
            cells: vec![UNPAINTED; CHUNK_CELLS],
            layers,
         });
      }

      chunks.sort_by_key(|chunk| (chunk.at.y, chunk.at.x));
      Ok(chunks)
   }

   /// An attribute cell with the map's behavior number replaced by the world's.
   fn attribute(&self, value: &Json, at: &str) -> Outcome<u32> {
      if value.is_null() {
         return Ok(UNPAINTED);
      }

      let cell = integer(Some(value), 0, CELL_BITS, at)?;
      let behavior = AttributeField::Behavior.get(cell);
      let Some(&world_behavior) = self.behaviors.get(behavior as usize) else {
         refuse!(
            "{at}: behavior index {behavior} is past the map's behaviors ({})",
            self.behaviors.len()
         );
      };
      Ok(AttributeField::Behavior.with(cell, world_behavior as i64)? as u32)
   }

   fn tile_grid(&self, value: Option<&Json>, at: &str) -> Outcome<Vec<u16>> {
      let Some(value) = value.filter(|value| !value.is_null()) else {
         return Ok(vec![NO_METATILE; CHUNK_CELLS]);
      };
      let message = format!("{at}: needs {CHUNK} rows of {CHUNK} dictionary indices or null");
      grid_values(Some(value), at, &message, |value, at| {
         let note = if self.dictionary.is_empty() {
            " (the map has no metatiles)"
         } else {
            ""
         };
         self.metatile(value, &format!("{at}{note}"))
      })
   }

   fn metatile(&self, value: &Json, at: &str) -> Outcome<u16> {
      if value.is_null() {
         return Ok(NO_METATILE);
      }

      Ok(integer(Some(value), 0, self.dictionary.len() as i64 - 1, at)? as u16)
   }

   fn chunk_grid(&self, chunks: &[CompiledChunk]) -> Outcome<CellArea> {
      let span = CellArea::around(chunks.iter().map(|chunk| chunk.at)).unwrap_or(CellArea::new(0, 0, 1, 1));

      if span.w * span.h > MAX_CHUNK_POSITIONS {
         let (at, w, h) = (self.at, span.w, span.h);
         refuse!("{at}: chunks span {w}x{h}; at most {MAX_CHUNK_POSITIONS} chunk positions (64x64)");
      }

      Ok(span)
   }

   fn read_border(&self) -> Outcome<(CellArea, Vec<Vec<u16>>)> {
      let at = format!("{} border", self.at);
      let empty = Json::object([]);
      let border = self.map.get("border").unwrap_or(&empty);
      check_keys(Some(border), BORDER_KEYS, &at)?;
      let [w, h] = read_pair(border, "size", 1, &at, [(1, MAX_BORDER_SIZE); 2])?;
      let message = format!(
         "{at}: layers holds one pattern per tile layer ({})",
         self.layers.len()
      );
      let listed = list(border, "layers", &message)?;

      if listed.len() > self.layers.len() {
         refuse!("{message}");
      }

      let count = (w * h) as usize;
      let mut patterns = Vec::new();

      for k in 0..self.layers.len() {
         let at = format!("{at} layer {k}");
         let Some(cells) = listed.get(k) else {
            patterns.push(vec![NO_METATILE; count]);
            continue;
         };
         let Some(cells) = cells.as_array().filter(|cells| cells.len() == count) else {
            refuse!("{at}: needs {count} dictionary indices or null");
         };
         patterns.push(
            cells
               .iter()
               .map(|value| self.metatile(value, &at))
               .collect::<Outcome<_>>()?,
         );
      }

      let [x, y] = read_pair(border, "phase", 0, &at, [(0, w - 1), (0, h - 1)])?;
      Ok((CellArea::new(x as i32, y as i32, w as i32, h as i32), patterns))
   }

   // -- the map's rules ----------------------------------------------------------------------------------------------

   fn read_object_view(&self) -> Outcome<Vec<i64>> {
      let at = format!("{} object_view", self.at);
      let Some(raw) = self.map.given("object_view") else {
         return Ok(vec![0; VIEW_SIDES]);
      };
      let Some(listed) = raw.as_array().filter(|listed| listed.len() == VIEW_SIDES) else {
         refuse!("{}: object_view must be [left, right, up, down]", self.at);
      };
      let sides: Vec<i64> = listed
         .iter()
         .map(|side| integer(Some(side), 0, MAX_VIEW_CELLS, &at))
         .collect::<Outcome<_>>()?;

      if sides.iter().all(|&side| side == 0) {
         let at = self.at;
         refuse!("{at}: object_view needs a cell on some side (leave it out to spawn every object)");
      }

      Ok(sides)
   }

   // -- override sets ------------------------------------------------------------------------------------------------
}

fn grid_values<T>(
   value: Option<&Json>,
   at: &str,
   message: &str,
   convert: impl Fn(&Json, &str) -> Outcome<T>,
) -> Outcome<Vec<T>> {
   let rows: Option<Vec<&Vec<Json>>> = value
      .and_then(Json::as_array)
      .filter(|rows| rows.len() == CHUNK)
      .and_then(|rows| {
         rows
            .iter()
            .map(|row| row.as_array().filter(|cells| cells.len() == CHUNK))
            .collect()
      });
   let rows = rows.ok_or_else(|| StudioError::new(message))?;
   let cells = rows
      .iter()
      .enumerate()
      .flat_map(|(y, row)| row.iter().enumerate().map(move |(x, v)| (x, y, v)));
   cells
      .map(|(x, y, value)| convert(value, &format!("{at} cell {x},{y}")))
      .collect()
}

fn read_pair(from: &Json, key: &str, missing: i64, at: &str, ranges: [(i64, i64); 2]) -> Outcome<[i64; 2]> {
   let Some(given) = from.get(key) else {
      return Ok([missing; 2]);
   };
   let Some([first, second, ..]) = given.as_array().map(Vec::as_slice) else {
      refuse!("{at}: {key} must be two whole numbers");
   };
   Ok([
      integer(Some(first), ranges[0].0, ranges[0].1, at)?,
      integer(Some(second), ranges[1].0, ranges[1].1, at)?,
   ])
}

fn is_identifier(text: &str) -> bool {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';
   text.chars().next().is_some_and(|first| !first.is_numeric()) && text.chars().all(is_word)
}

/// A map's tags, as a mask over the world's.
fn read_tags(map: &Json, known: &[String], at: &str) -> Outcome<i64> {
   let message = format!(
      "{at}: tags lists the world's map_tags ({}), each once",
      offered(known)
   );
   let mut bits = 0;

   for tag in list(map, "tags", &message)? {
      let index = known.iter().position(|name| tag.as_text() == Some(name));
      let bit = index.map_or(0, |i| 1 << i);

      if bit == 0 || bits & bit != 0 {
         refuse!("{message}");
      }

      bits |= bit;
   }

   Ok(bits)
}

/// A map's kind: its number + 1, or 0.
pub fn read_kind(map: &Json, kinds: &[String], at: &str) -> Outcome<usize> {
   let Some(kind) = map.given("kind") else {
      return Ok(0);
   };

   match kinds.iter().position(|known| kind.as_text() == Some(known)) {
      Some(found) => Ok(found + 1),
      None => refuse!(
         "{at}: kind {} is not one of the world's map_kinds ({})",
         shown(Some(kind)),
         offered(kinds)
      ),
   }
}

/// Checks what a map says to field actions: its darkness, its tags and whether it is an escape point.
pub fn check_field_traits(map: &Json, tags: &[String], darkest: i64, at: &str) -> Outcome<()> {
   integer_or(map, "darkness", 0, (0, darkest), &format!("{at} darkness"))?;
   read_tags(map, tags, at)?;
   flag(map, "escape_point", false, at)?;
   Ok(())
}

/// The names to choose from, for messages.
fn offered(names: &[String]) -> String {
   if names.is_empty() {
      "none declared".to_string()
   } else {
      names.join(", ")
   }
}

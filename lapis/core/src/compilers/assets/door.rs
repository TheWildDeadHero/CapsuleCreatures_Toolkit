//! Doors: the frames a door on a map plays when it opens and closes.

use std::path::Path;

use super::super::manifest_paths::{is_absolute, resolved};
use super::super::manifests::{check_keys, reference_key, shown};
use super::super::pixel_image::IndexedImage;
use super::super::png_file;
use super::super::quantizer::MAX_COLORS;
use super::super::shape_canvas;
use super::super::tile::{FLIP_H, FLIP_V, TILE_SIZE, Tile};
use super::images::{has_16_colors, located, shapes_of, tiled_size};
use super::sprite::{MAX_ANIMATION_FRAMES, MAX_FRAME_DURATION};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;

/// The directions a walker faces, in the engine's order.
pub const DIRECTIONS: [&str; 4] = ["down", "up", "left", "right"];

/// The step that shows the closed door.
pub const DOOR_CLOSED: u8 = 0xFF;

/// Tiles a map's tile area holds.
pub const MAP_TILES: i64 = 1024;

/// Most cells of a door across or down.
pub const MAX_DOOR_CELLS: i64 = 4;

/// Tile layers of a map.
pub const MAX_MAP_LAYERS: i64 = 4;

/// Map entries of a cell on one layer.
const CELL_ENTRIES: usize = 4;

/// Highest map entry.
const MAX_MAP_ENTRY: i64 = 0xFFFF;

/// Where a map entry has its palette bank.
const PALETTE_SHIFT: u32 = 12;

/// Highest palette bank of a map entry.
const MAX_PALETTE: i64 = 15;

/// The flips a door's entry names.
const FLIPS: [(&str, u16); 4] = [("", 0), ("h", FLIP_H), ("v", FLIP_V), ("hv", FLIP_H | FLIP_V)];

/// Values of a pair.
const PAIR: usize = 2;

/// How a door's frames show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorShow {
   /// Its tiles are loaded into the map's tile area.
   Tiles,
   /// Each frame is a set of map entries.
   Override,
}

/// One step of a door that opens or closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorStep {
   /// The frame shown, or [`DOOR_CLOSED`].
   pub frame: u8,
   /// Display frames it shows.
   pub ticks: u8,
}

/// A compiled door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledDoor {
   /// The asset's key.
   pub key: String,
   /// How its frames show.
   pub show: DoorShow,
   /// Its frames' tiles, frame by frame.
   pub tiles: Vec<Tile>,
   /// Map entries: per frame that has its own, per cell, per layer, four.
   pub entries: Vec<u16>,
   /// The steps it opens with.
   pub open: Vec<DoorStep>,
   /// The steps it closes with.
   pub close: Vec<DoorStep>,
   /// The sounds of opening and closing: their keys and names.
   pub sounds: [Option<(u32, String)>; PAIR],
   /// The map tile its tiles are loaded at.
   pub load_at: usize,
   /// Frames.
   pub frame_count: usize,
   /// Tiles of a frame.
   pub frame_tiles: usize,
   /// Cells across.
   pub width: usize,
   /// Cells down.
   pub height: usize,
   /// Layers of a cell.
   pub layers: usize,
   /// Frames with their own entries.
   pub entry_frames: usize,
   /// The direction a walker leaves it in, of [`DIRECTIONS`].
   pub exit: usize,
}

/// The tiles of a door's sheet: a palette image, or shapes.
pub fn sheet_tiles(sheet: Option<&Json>, folder: Option<&Path>, at: &str) -> Outcome<Vec<Tile>> {
   let Some(sheet) = sheet.filter(|sheet| sheet.as_object().is_some()) else {
      refuse!("{at}: sheet is an indexed image or shapes");
   };
   check_keys(Some(sheet), &["image", "indexed", "size", "shapes"], at)?;

   if !sheet.has("image") {
      let sides = sheet
         .list("size")
         .filter(|size| size.len() == PAIR)
         .and_then(|size| tiled_size(size.first(), size.get(1)));
      let Some((w, h)) = sides else {
         refuse!("{at}: a shapes sheet needs \"size\": [w, h], multiples of 8 pixels");
      };
      let mut image = IndexedImage::new(w, h);

      for (i, shape) in shapes_of(sheet, at)?.iter().enumerate() {
         shape_canvas::draw(&mut image, shape, MAX_COLORS, &format!("{at} shape {i}"))?;
      }

      return Ok(image.tiles());
   }

   if sheet.get("indexed").and_then(Json::as_bool) != Some(true) || sheet.has("shapes") || sheet.has("size") {
      refuse!("{at}: an image sheet is indexed (\"indexed\": true) and has no size or shapes");
   }

   let path = sheet
      .text("image")
      .filter(|path| !is_absolute(path) && !path.contains('\\'));
   let Some((path, folder)) = path.zip(folder) else {
      refuse!(
         "{at}: image paths are relative, with '/' separators: {}",
         shown(sheet.get("image"))
      );
   };
   let image = located(png_file::read_indices(&resolved(&folder.join(path))), at)?;

   if image.w % TILE_SIZE != 0 || image.h % TILE_SIZE != 0 || !has_16_colors(&image) {
      refuse!("{at}: {path} must be multiples of 8 pixels with palette indices 0-15");
   }

   Ok(image.tiles())
}

/// A tiles door's place for its tiles: what an entry may name.
#[derive(Clone, Copy)]
struct TileArea {
   load_at: i64,
   frame_tiles: i64,
}

/// One map entry: a number, or a tile of the frame with a palette bank and a flip.
fn read_entry(value: &Json, area: Option<TileArea>, at: &str) -> Outcome<u16> {
   if let Some(entry) = value.as_integer() {
      if !(0..=MAX_MAP_ENTRY).contains(&entry) {
         refuse!("{at}: a map entry is 0-{MAX_MAP_ENTRY}");
      }

      return Ok(entry as u16);
   }

   let Some(area) = area.filter(|_| value.as_object().is_some()) else {
      let hint = if area.is_some() {
         " or {\"tile\", \"palette\", \"flip\"}"
      } else {
         ""
      };
      refuse!("{at}: an entry is a map entry{hint}");
   };
   check_keys(Some(value), &["tile", "palette", "flip"], at)?;
   let tile = value
      .integer("tile")
      .filter(|tile| (0..area.frame_tiles).contains(tile));
   let Some(tile) = tile else {
      refuse!(
         "{at}: tile is one of the frame's tiles, 0-{}",
         area.frame_tiles - 1
      );
   };
   let bank = value.get("palette").map_or(Some(0), Json::as_integer);
   let Some(bank) = bank.filter(|bank| (0..=MAX_PALETTE).contains(bank)) else {
      refuse!("{at}: palette is a map palette bank 0-{MAX_PALETTE}");
   };
   let flip = value.get("flip").map_or(Some(""), Json::as_text);
   let Some((_, flips)) = FLIPS.iter().find(|(name, _)| Some(*name) == flip) else {
      refuse!("{at}: flip is h, v or hv");
   };
   Ok((area.load_at + tile) as u16 | flips | (bank as u16) << PALETTE_SHIFT)
}

/// The size of a door's entries: cells, and layers of each.
#[derive(Clone, Copy)]
struct CellShape {
   cells: usize,
   layers: usize,
}

/// The entries of a door's cells: the top row first, per cell and layer four.
fn read_cells(value: Option<&Json>, shape: CellShape, area: Option<TileArea>, at: &str) -> Outcome<Vec<u16>> {
   let CellShape { cells, layers } = shape;
   let of_length = |value: Option<&'_ Json>, length: usize| -> Option<Vec<Json>> {
      value?.as_array().filter(|values| values.len() == length).cloned()
   };
   let Some(listed) = of_length(value, cells) else {
      refuse!("{at}: needs {cells} cells (top row first, left to right)");
   };
   let mut entries = Vec::with_capacity(cells * layers * CELL_ENTRIES);

   for (c, cell) in listed.iter().enumerate() {
      let Some(cell_layers) = of_length(Some(cell), layers) else {
         refuse!("{at} cell {c}: needs {layers} layers of {CELL_ENTRIES} entries");
      };

      for (k, layer) in cell_layers.iter().enumerate() {
         let at = format!("{at} cell {c} layer {k}");
         let Some(values) = of_length(Some(layer), CELL_ENTRIES) else {
            refuse!("{at}: needs {CELL_ENTRIES} entries (top-left, top-right, bottom-left, bottom-right)");
         };

         for value in &values {
            entries.push(read_entry(value, area, &at)?);
         }
      }
   }

   Ok(entries)
}

fn read_steps(value: Option<&Json>, frame_count: usize, at: &str) -> Outcome<Vec<DoorStep>> {
   let listed = value
      .and_then(Json::as_array)
      .filter(|steps| (1..=MAX_ANIMATION_FRAMES).contains(&steps.len()));
   let Some(listed) = listed else {
      refuse!("{at}: needs 1-{MAX_ANIMATION_FRAMES} steps [frame or \"closed\", ticks]");
   };
   let mut steps = Vec::with_capacity(listed.len());

   for (i, step) in listed.iter().enumerate() {
      let at = format!("{at} step {i}");
      let Some([frame, ticks]) = step.as_array().map(Vec::as_slice) else {
         refuse!("{at}: a step is [frame or \"closed\", ticks]");
      };
      let frame = match frame {
         Json::Text(word) if word == "closed" => DOOR_CLOSED,
         Json::Integer(frame) if (0..frame_count as i64).contains(frame) => *frame as u8,
         _ => refuse!("{at}: frame is 0-{} or \"closed\"", frame_count as i64 - 1),
      };
      let Some(ticks) = ticks
         .as_integer()
         .filter(|ticks| (1..=MAX_FRAME_DURATION).contains(ticks))
      else {
         refuse!("{at}: ticks is 1-{MAX_FRAME_DURATION} display frames");
      };
      steps.push(DoorStep {
         frame,
         ticks: ticks as u8,
      });
   }

   Ok(steps)
}

/// What a door's frames are made of.
struct Frames {
   tiles: Vec<Tile>,
   entries: Vec<u16>,
   load_at: usize,
   count: usize,
   frame_tiles: usize,
   entry_frames: usize,
}

fn read_tile_frames(asset: &Json, shape: CellShape, folder: Option<&Path>, at: &str) -> Outcome<Frames> {
   if asset.has("frames") {
      refuse!("{at}: a tiles door gives a sheet and entries (frames are an override door's)");
   }

   let tiles = sheet_tiles(asset.get("sheet"), folder, &format!("{at} sheet"))?;
   let frame_tiles = asset
      .integer("frame_tiles")
      .filter(|count| (1..=MAP_TILES).contains(count));
   let Some(frame_tiles) = frame_tiles else {
      refuse!("{at}: frame_tiles is the tiles of one frame");
   };
   let per_frame = frame_tiles as usize;

   if tiles.len() % per_frame != 0 || tiles.len() / per_frame > MAX_ANIMATION_FRAMES {
      refuse!(
         "{at}: the sheet's {} tiles are not whole frames of {frame_tiles}",
         tiles.len()
      );
   }

   let highest = MAP_TILES - frame_tiles;
   let load_at = match asset.get("load_at") {
      None => Some(highest),
      Some(Json::Text(word)) if word == "end" => Some(highest),
      Some(value) => value.as_integer(),
   };
   let Some(load_at) = load_at.filter(|load_at| (0..=highest).contains(load_at)) else {
      refuse!("{at}: load_at is \"end\" or a map tile 0-{highest}");
   };
   let area = TileArea { load_at, frame_tiles };
   let entries = read_cells(asset.get("entries"), shape, Some(area), &format!("{at} entries"))?;
   Ok(Frames {
      count: tiles.len() / per_frame,
      tiles,
      entries,
      load_at: load_at as usize,
      frame_tiles: per_frame,
      entry_frames: 1,
   })
}

fn read_override_frames(asset: &Json, shape: CellShape, at: &str) -> Outcome<Frames> {
   for key in ["sheet", "frame_tiles", "load_at", "entries"] {
      if asset.has(key) {
         refuse!("{at}: {key} is a tiles door's (an override door lists frames)");
      }
   }

   let listed = asset
      .list("frames")
      .filter(|frames| (1..=MAX_ANIMATION_FRAMES).contains(&frames.len()));
   let Some(listed) = listed else {
      refuse!("{at}: frames lists 1-{MAX_ANIMATION_FRAMES} frames of the cells' map entries");
   };
   let mut entries = Vec::new();

   for (i, frame) in listed.iter().enumerate() {
      entries.extend(read_cells(Some(frame), shape, None, &format!("{at} frame {i}"))?);
   }

   Ok(Frames {
      tiles: Vec::new(),
      entries,
      load_at: 0,
      count: listed.len(),
      frame_tiles: 0,
      entry_frames: listed.len(),
   })
}

/// Compiles a door.
pub fn compile_door(asset: &Json, folder: Option<&Path>, at: &str) -> Outcome<CompiledDoor> {
   let side = |value: &Json| {
      let side = value.as_integer()?;
      (1..=MAX_DOOR_CELLS).contains(&side).then_some(side as usize)
   };
   let sides: Option<Vec<usize>> = match asset.get("cells") {
      None => Some(vec![1; PAIR]),
      Some(cells) => cells
         .as_array()
         .and_then(|cells| cells.iter().map(side).collect()),
   };
   let Some(&[width, height]) = sides.as_deref() else {
      refuse!("{at}: cells is [width, height], 1-{MAX_DOOR_CELLS} metatiles each");
   };
   let show = match asset.get("show").map(Json::as_text) {
      None | Some(Some("tiles")) => DoorShow::Tiles,
      Some(Some("override")) => DoorShow::Override,
      _ => refuse!("{at}: show is tiles or override"),
   };
   let layers = asset.get("layers").map_or(Some(1), Json::as_integer);
   let Some(layers) = layers.filter(|layers| (1..=MAX_MAP_LAYERS).contains(layers)) else {
      refuse!("{at}: layers is 1-{MAX_MAP_LAYERS}");
   };
   let shape = CellShape {
      cells: width * height,
      layers: layers as usize,
   };
   let frames = match show {
      DoorShow::Tiles => read_tile_frames(asset, shape, folder, at)?,
      DoorShow::Override => read_override_frames(asset, shape, at)?,
   };
   let open = read_steps(asset.get("open"), frames.count, &format!("{at} open"))?;
   let close = match asset.get("close") {
      None => open.iter().rev().copied().collect(),
      Some(Json::Text(word)) if word == "reverse" => open.iter().rev().copied().collect(),
      steps => read_steps(steps, frames.count, &format!("{at} close"))?,
   };
   let sounds = read_sounds(asset.get("sounds"), at)?;
   let exit = match asset.get("exit") {
      None => Some(0),
      Some(exit) => DIRECTIONS.iter().position(|own| Some(*own) == exit.as_text()),
   };
   let Some(exit) = exit else {
      refuse!("{at}: exit is one of {}", DIRECTIONS.join(", "));
   };
   Ok(CompiledDoor {
      key: asset.get("key").map_or(String::new(), plain),
      show,
      tiles: frames.tiles,
      entries: frames.entries,
      open,
      close,
      sounds,
      load_at: frames.load_at,
      frame_count: frames.count,
      frame_tiles: frames.frame_tiles,
      width,
      height,
      layers: shape.layers,
      entry_frames: frames.entry_frames,
      exit,
   })
}

fn read_sounds(value: Option<&Json>, at: &str) -> Outcome<[Option<(u32, String)>; PAIR]> {
   let Some(sounds) = value else {
      return Ok([None, None]);
   };

   if sounds.as_object().is_none() {
      refuse!("{at}: sounds is {{\"open\", \"close\"}}");
   }

   check_keys(Some(sounds), &["open", "close"], &format!("{at} sounds"))?;
   let read = |key: &str| {
      let Some(name) = sounds.given(key) else {
         return Ok(None);
      };
      let sound = reference_key(Some(name), &format!("{at} sounds {key}"))?;
      Ok(Some((sound, plain(name))))
   };
   Ok([read("open")?, read("close")?])
}

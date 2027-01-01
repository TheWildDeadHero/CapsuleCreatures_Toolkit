//! The graphics of a full-screen scene, as it loads them: tiles, tilemaps and palettes.

use std::path::Path;

use super::super::colors::Color5;
use super::super::manifest_paths::{is_manifest_path, resolved};
use super::super::manifests::shown;
use super::super::pixel_image::IndexedImage;
use super::super::shape_canvas;
use super::super::text_encoder::system_reason;
use super::super::tile::{TILE_PIXELS, TILE_SIZE, Tile};
use super::images::tiled_size;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

/// Highest index of a 4-bit pixel.
const MAX_INDEX_4: u8 = 15;

/// Bits of a pixel when two share a byte.
const HALF_BYTE: u32 = 4;

/// Most tiles of a block, and most entries of a map.
const MAX_COUNT: usize = 0xFFFF;

/// Highest entry of a text layer's map.
const MAX_ENTRY: i64 = 0xFFFF;

/// Highest entry of an affine layer's map.
const MAX_AFFINE_ENTRY: i64 = 0xFF;

/// Bytes of a text layer's entry.
const ENTRY_BYTES: usize = 2;

/// Entries of a stored row when a map names none.
const DEFAULT_COLUMNS: i64 = 32;

/// Highest number of columns.
const MAX_COLUMNS: i64 = 255;

/// Most colors of a palette.
pub const MAX_SCREEN_COLORS: usize = 512;

/// Highest color as a number.
const MAX_COLOR_NUMBER: i64 = 0x7FFF;

/// Bits of a tile's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BitsPerPixel {
   /// 16 colors of one of 16 banks.
   Four,
   /// 256 colors.
   Eight,
}

impl BitsPerPixel {
   /// The number of bits.
   pub fn bits(self) -> usize {
      match self {
         Self::Four => 4,
         Self::Eight => 8,
      }
   }

   /// Bytes of a tile.
   pub fn tile_bytes(self) -> usize {
      TILE_PIXELS * self.bits() / u8::BITS as usize
   }

   /// Highest index of a pixel.
   pub fn highest_index(self) -> u8 {
      match self {
         Self::Four => MAX_INDEX_4,
         Self::Eight => u8::MAX,
      }
   }

   /// A tile from its bytes in video memory.
   pub fn unpack(self, bytes: &[u8]) -> Tile {
      Tile(std::array::from_fn(|i| match self {
         Self::Eight => bytes[i],
         Self::Four if i % 2 == 0 => bytes[i / 2] & MAX_INDEX_4,
         Self::Four => bytes[i / 2] >> HALF_BYTE,
      }))
   }

   /// A tile's bytes in video memory.
   pub fn pack(self, tile: &Tile) -> Vec<u8> {
      match self {
         Self::Eight => tile.0.to_vec(),
         Self::Four => {
            let pairs = tile.0.as_chunks::<2>().0;
            pairs.iter().map(|[low, high]| low | high << HALF_BYTE).collect()
         }
      }
   }
}

/// Compiled tiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledTiles {
   /// The asset's key.
   pub key: String,
   /// The tiles.
   pub tiles: Vec<Tile>,
   /// Bits of a pixel.
   pub depth: BitsPerPixel,
   /// Tiles of a stored row; 0 when they have no rows.
   pub columns: usize,
}

/// A compiled map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledTilemap {
   /// The asset's key.
   pub key: String,
   /// Its entries, rows first.
   pub cells: Vec<u16>,
   /// Whether it is for a layer that can turn.
   pub is_affine: bool,
   /// Entries of a row.
   pub columns: usize,
}

/// Compiled colors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledPalette {
   /// The asset's key.
   pub key: String,
   /// The colors.
   pub colors: Vec<Color5>,
}

fn key_of(asset: &Json) -> String {
   asset.text("key").unwrap_or_default().to_string()
}

fn number(asset: &Json, key: &str, range: (i64, i64), missing: i64, at: &str) -> Outcome<i64> {
   let (lowest, highest) = range;
   let value = asset.get(key).map_or(Some(missing), Json::as_integer);
   value
      .filter(|value| (lowest..=highest).contains(value))
      .ok_or_else(|| StudioError::new(format!("{at}: {key} must be {lowest}-{highest}")))
}

fn read_data(path: Option<&Json>, folder: Option<&Path>, at: &str) -> Outcome<(String, Vec<u8>)> {
   let Some(path) = path.and_then(Json::as_text).filter(|path| is_manifest_path(path)) else {
      refuse!(
         "{at}: data paths are relative, with '/' separators: {}",
         shown(path)
      );
   };
   let Some(folder) = folder else {
      refuse!("{at}: data files need the manifest's directory");
   };
   let bytes = std::fs::read(resolved(&folder.join(path)))
      .map_err(|e| StudioError::new(format!("{at}: {path}: {}", system_reason(&e))))?;
   Ok((path.to_string(), bytes))
}

/// Compiles a tiles asset.
pub fn compile_tiles(asset: &Json, folder: Option<&Path>, at: &str) -> Outcome<CompiledTiles> {
   let depth = match asset.get("bpp").map(Json::as_integer) {
      None | Some(Some(4)) => BitsPerPixel::Four,
      Some(Some(8)) => BitsPerPixel::Eight,
      _ => refuse!("{at}: bpp must be 4 or 8"),
   };
   let columns = number(asset, "columns", (0, MAX_COLUMNS), 0, at)?;

   if asset.has("data") == asset.has("shapes") {
      refuse!("{at}: tiles take \"data\" (raw tile bytes) or \"shapes\", one of them");
   }

   let tiles = if asset.has("data") {
      if let Some(key) = ["width", "height", "fill", "block"]
         .iter()
         .find(|key| asset.has(key))
      {
         refuse!("{at}: {key} belongs to shapes");
      }

      let (path, bytes) = read_data(asset.get("data"), folder, at)?;

      if bytes.is_empty() || bytes.len() % depth.tile_bytes() != 0 {
         refuse!(
            "{at}: {path} is {} bytes, not whole {}bpp tiles",
            bytes.len(),
            depth.bits()
         );
      }

      bytes
         .chunks_exact(depth.tile_bytes())
         .map(|bytes| depth.unpack(bytes))
         .collect()
   } else {
      draw_tiles(asset, depth, at)?
   };

   if tiles.len() > MAX_COUNT {
      refuse!("{at}: {} tiles (at most {MAX_COUNT})", tiles.len());
   }

   Ok(CompiledTiles {
      key: key_of(asset),
      tiles,
      depth,
      columns: columns as usize,
   })
}

/// The tiles of a canvas drawn from shapes, block by block.
fn draw_tiles(asset: &Json, depth: BitsPerPixel, at: &str) -> Outcome<Vec<Tile>> {
   let Some((w, h)) = tiled_size(asset.get("width"), asset.get("height")) else {
      refuse!("{at}: width and height are positive multiples of 8 pixels");
   };
   let highest = depth.highest_index();
   let fill = number(asset, "fill", (0, highest.into()), 0, at)?;
   let Some(shapes) = asset.list("shapes") else {
      refuse!("{at}: shapes is a list");
   };
   let mut image = IndexedImage::new(w, h);
   image.indices.fill(fill as u8);

   for (i, shape) in shapes.iter().enumerate() {
      shape_canvas::draw(&mut image, shape, highest.into(), &format!("{at} shape {i}"))?;
   }

   let (across, down) = (w / TILE_SIZE, h / TILE_SIZE);
   let side = |value: &Json, whole: usize| {
      let side = usize::try_from(value.as_integer()?).ok()?;
      (side > 0 && whole.is_multiple_of(side)).then_some(side)
   };
   let block = match asset.get("block") {
      None => Some((across, down)),
      Some(block) => match block.as_array().map(Vec::as_slice) {
         Some([block_w, block_h]) => side(block_w, across).zip(side(block_h, down)),
         _ => None,
      },
   };
   let Some((block_w, block_h)) = block else {
      refuse!("{at}: block is [columns, rows] of tiles that divide the canvas");
   };
   let mut tiles = Vec::with_capacity(across * down);

   for top in (0..down).step_by(block_h) {
      for left in (0..across).step_by(block_w) {
         for row in top..top + block_h {
            tiles.extend((left..left + block_w).map(|column| image.tile(column, row)));
         }
      }
   }

   Ok(tiles)
}

/// Compiles a tilemap asset.
pub(super) fn compile_tilemap(asset: &Json, folder: Option<&Path>, at: &str) -> Outcome<CompiledTilemap> {
   let is_affine = match asset.get("affine") {
      None => false,
      Some(Json::Bool(affine)) => *affine,
      Some(_) => refuse!("{at}: affine is true or false"),
   };
   let columns = number(asset, "columns", (1, MAX_COLUMNS), DEFAULT_COLUMNS, at)?;

   if asset.has("data") == asset.has("cells") {
      refuse!("{at}: a tilemap takes \"data\" (a raw file) or \"cells\", one of them");
   }

   let cells: Vec<u16> = if asset.has("data") {
      let (path, bytes) = read_data(asset.get("data"), folder, at)?;

      if is_affine {
         bytes.into_iter().map(u16::from).collect()
      } else if bytes.len() % ENTRY_BYTES != 0 {
         refuse!("{at}: {path} is {} bytes, not whole 16-bit entries", bytes.len());
      } else {
         let entries = bytes.as_chunks::<ENTRY_BYTES>().0;
         entries.iter().map(|&entry| u16::from_le_bytes(entry)).collect()
      }
   } else {
      let highest = if is_affine { MAX_AFFINE_ENTRY } else { MAX_ENTRY };
      let entry = |value: &Json| {
         let entry = value.as_integer()?;
         (0..=highest).contains(&entry).then_some(entry as u16)
      };
      let cells = asset
         .list("cells")
         .and_then(|cells| cells.iter().map(entry).collect());

      match cells {
         Some(cells) => cells,
         None => refuse!("{at}: cells are entries 0-{highest}"),
      }
   };

   if !(1..=MAX_COUNT).contains(&cells.len()) {
      refuse!("{at}: a tilemap has 1-{MAX_COUNT} entries");
   }

   Ok(CompiledTilemap {
      key: key_of(asset),
      cells,
      is_affine,
      columns: columns as usize,
   })
}

/// Compiles a palette asset.
pub(super) fn compile_palette(asset: &Json, at: &str) -> Outcome<CompiledPalette> {
   let listed = asset
      .list("colors")
      .filter(|colors| (1..=MAX_SCREEN_COLORS).contains(&colors.len()));
   let Some(listed) = listed else {
      refuse!("{at}: colors lists 1-{MAX_SCREEN_COLORS} colours");
   };
   let color = |(i, value): (usize, &Json)| match value.as_integer() {
      Some(number) if (0..=MAX_COLOR_NUMBER).contains(&number) => Ok(Color5::from_bgr555(number as u16)),
      Some(_) => refuse!("{at}: colour {i} is a BGR555 value 0-{MAX_COLOR_NUMBER}"),
      None => Color5::parse(Some(value), &format!("{at} colour {i}")),
   };
   let colors: Outcome<Vec<Color5>> = listed.iter().enumerate().map(color).collect();
   Ok(CompiledPalette {
      key: key_of(asset),
      colors: colors?,
   })
}

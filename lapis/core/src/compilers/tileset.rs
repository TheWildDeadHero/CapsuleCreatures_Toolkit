//! What a tileset compiles to.

use std::path::PathBuf;

use indexmap::IndexMap;

use super::colors::Color5;
use super::pixel_image::IndexedImage;
use super::quantizer::MAX_COLORS;
use super::tile::{TILE_PIXELS, TILE_SIZE, Tile};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;
use crate::worlds::format::METATILE_TILES;

/// A palette bank without its transparent entry 0.
pub type Palette = [Color5; MAX_COLORS];

/// A reference to a tile of a tileset's sheet.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TileRef {
   /// Sheet name.
   pub sheet: String,
   /// Tile number, row by row.
   pub index: usize,
   /// Entry bits of its flips.
   pub flips: u16,
}

/// One of a tileset's metatiles.
#[derive(Clone, Debug)]
pub enum Metatile {
   /// Four tile references (none: transparent), packed into VRAM per map.
   Packed([Option<TileRef>; METATILE_TILES]),
   /// Four map entries of a fixed tileset.
   Fixed([u16; METATILE_TILES]),
}

/// Tiles an animation replaces.
#[derive(Clone, Debug)]
pub struct AnimationTarget {
   /// The sheet they are in (none: counted from a fixed tileset's place).
   pub sheet: Option<String>,
   /// The first of them.
   pub first: usize,
   /// Frames the target runs ahead of the animation.
   pub offset: usize,
   /// Frames into the period at map entry (none: the compiler spreads the animations).
   pub phase: Option<i64>,
}

/// A tile animation.
#[derive(Clone, Debug)]
pub struct TileAnimation {
   /// Its name.
   pub name: String,
   /// Tiles per frame.
   pub count: usize,
   /// Screen frames per animation frame.
   pub period: i64,
   /// How it starts, and what a map shift does to it.
   pub flags: i64,
   /// Its frames.
   pub frames: Vec<Vec<Tile>>,
   /// What it replaces; the first target's offset is 0.
   pub targets: Vec<AnimationTarget>,
}

/// Where a fixed tileset's tiles and palettes load.
#[derive(Clone, Debug)]
pub struct FixedPlace {
   /// The sheet loaded there.
   pub sheet: String,
   /// First VRAM tile.
   pub tile: usize,
   /// VRAM tiles owned.
   pub tiles: usize,
   /// First palette bank.
   pub palette: usize,
   /// Banks owned.
   pub palettes: usize,
}

/// A tile sheet as indices, with the palette it uses.
#[derive(Clone, Debug)]
pub struct Sheet {
   /// Name inside the tileset.
   pub name: String,
   /// The palette group: "tileset/sheet" of the sheet owning the palette.
   pub group: String,
   /// The pixels.
   pub image: IndexedImage,
}

impl Sheet {
   /// Tiles in the sheet.
   pub fn tile_count(&self) -> usize {
      (self.image.w / TILE_SIZE) * (self.image.h / TILE_SIZE)
   }

   /// One tile.
   pub fn tile(&self, index: usize, at: &str) -> Outcome<Tile> {
      if index >= self.tile_count() {
         refuse!(
            "{at}: sheet {} has tiles 0-{}, not {index}",
            repr_text(&self.name),
            self.tile_count() as i64 - 1
         );
      }

      let columns = self.image.w / TILE_SIZE;
      let start = index / columns * TILE_SIZE * self.image.w + index % columns * TILE_SIZE;
      let mut pixels = [0; TILE_PIXELS];

      for (row, target) in pixels.as_chunks_mut::<TILE_SIZE>().0.iter_mut().enumerate() {
         let from = start + row * self.image.w;
         target.copy_from_slice(&self.image.indices[from..from + TILE_SIZE]);
      }

      Ok(Tile(pixels))
   }
}

/// A compiled tileset.
#[derive(Clone, Debug, Default)]
pub struct Tileset {
   /// Name in the world.
   pub name: String,
   /// Sheets by name.
   pub sheets: IndexMap<String, Sheet>,
   /// Palettes by group.
   pub palettes: IndexMap<String, Palette>,
   /// Metatiles by name, in order.
   pub metatiles: IndexMap<String, Metatile>,
   /// Tile animations.
   pub animations: Vec<TileAnimation>,
   /// Where a fixed tileset loads; none for a tileset packed per map.
   pub place: Option<FixedPlace>,
   /// A fixed tileset's palette banks.
   pub bank_colors: Vec<Palette>,
   /// Image files the compile read.
   pub files: Vec<PathBuf>,
}

//! The pictures of metatiles on one sheet.

use std::collections::HashMap;
use std::rc::Rc;

use super::map_picture::draw_metatile;
use crate::compilers::tile::TILE_SIZE;
use crate::compilers::{CompiledMap, PixelImage};

/// Pixels per side of a metatile.
pub const METATILE: usize = TILE_SIZE + TILE_SIZE;

/// Metatiles per row of the sheet.
pub const COLUMNS: usize = 64;

/// What a metatile without a picture shows: magenta.
const MISSING_COLOR: [u8; 3] = [255, 0, 255];

/// A metatile to draw into the sheet.
pub struct AtlasEntry {
   /// Its "tileset/metatile" name.
   pub name: String,
   /// The compiled map to draw it from.
   pub source: Rc<CompiledMap>,
   /// Its id there.
   pub id: usize,
}

/// The pictures of metatiles on one sheet, which a canvas uploads once and draws every cell from. Slot 0 is a magenta
/// square: what a metatile without a picture shows.
#[derive(Default)]
pub struct MetatileAtlas {
   /// The sheet: transparent where a metatile shows nothing.
   pub image: PixelImage,
   slots: HashMap<String, usize>,
}

impl MetatileAtlas {
   /// Draws the sheet.
   pub fn new(entries: Vec<AtlasEntry>) -> Self {
      let rows = (entries.len() + COLUMNS) / COLUMNS;
      let mut image = PixelImage::new(COLUMNS * METATILE, rows * METATILE);
      let mut slots = HashMap::new();

      for y in 0..METATILE {
         for x in 0..METATILE {
            image.set(x, y, MISSING_COLOR);
         }
      }

      for entry in entries {
         let next = slots.len() + 1;

         if let std::collections::hash_map::Entry::Vacant(e) = slots.entry(entry.name) {
            let (x, y) = corner(next);
            draw_metatile(&mut image, x, y, &entry.source, &entry.source.metatiles[entry.id]);
            e.insert(next);
         }
      }

      Self { image, slots }
   }

   /// Whether a metatile has a picture.
   pub fn contains(&self, name: &str) -> bool {
      self.slots.contains_key(name)
   }

   /// The slot of a metatile's picture (without one: the magenta square's).
   pub fn slot_of(&self, name: &str) -> usize {
      self.slots.get(name).copied().unwrap_or(0)
   }
}

fn corner(slot: usize) -> (usize, usize) {
   (slot % COLUMNS * METATILE, slot / COLUMNS * METATILE)
}

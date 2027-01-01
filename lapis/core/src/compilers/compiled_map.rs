//! What a map compiles to: what the engine loads, before it is written as C++.

use std::cmp::Reverse;
use std::collections::HashMap;

use super::colors::Color5;
use super::tile::Tile;
use super::tileset::{Palette, TileAnimation};
use crate::worlds::format::{CHUNK, CHUNK_MASK, Cell, CellArea, METATILE_TILES};
use crate::worlds::map_cells;

/// Metatile id of a cell that shows nothing on a layer.
pub const NO_METATILE: u16 = 0xFFFF;

/// Attribute cell of an unpainted cell.
pub const UNPAINTED: u32 = 0xFFFF_FFFF;

/// Map entry bits of the tile number.
pub const ENTRY_TILE_MASK: u16 = 0x3FF;

/// Position of the palette bank in a map entry.
pub const ENTRY_BANK_SHIFT: u32 = 12;

/// A chunk of a compiled map.
#[derive(Clone, Debug)]
pub struct CompiledChunk {
   /// Its position, in chunks.
   pub at: Cell,
   /// Its attribute cells with the world's behavior numbers, rows first.
   pub cells: Vec<u32>,
   /// Per tile layer, its metatile ids, rows first.
   pub layers: Vec<Vec<u16>>,
}

/// A tile animation as a map loads it.
#[derive(Clone, Debug)]
pub struct MapAnimation {
   /// "tileset/name".
   pub name: String,
   /// The tileset's animation.
   pub source: TileAnimation,
   /// The first VRAM tile of each of its targets.
   pub first: Vec<usize>,
}

/// What an override set shows on a cell.
#[derive(Clone, Debug)]
pub enum OverrideLook {
   /// Four map entries.
   Entries(Vec<i64>),
   /// A metatile id ([`NO_METATILE`]: nothing).
   Metatile(u16),
}

/// A cell change of an override set.
#[derive(Clone, Debug)]
pub struct OverrideCell {
   /// The cell.
   pub cell: Cell,
   /// The tile layer.
   pub layer: usize,
   /// What it shows.
   pub look: OverrideLook,
}

/// Cells a script can switch to another look.
#[derive(Clone, Debug)]
pub struct OverrideSet {
   /// Its name.
   pub name: String,
   /// Where its state is kept: "map", "flag" or "var".
   pub persist: &'static str,
   /// The flag's or variable's name.
   pub persist_name: Option<String>,
   /// The variable's value.
   pub value: i64,
   /// What it changes.
   pub cells: Vec<OverrideCell>,
}

/// A tile layer's background and draw priority.
#[derive(Clone, Copy, Debug)]
pub struct CompiledLayer {
   /// The background.
   pub bg: i64,
   /// The draw priority (0 is the front).
   pub priority: i64,
}

/// A map compiled against its tilesets.
#[derive(Clone, Debug)]
pub struct CompiledMap {
   /// The map's asset key.
   pub key: u32,
   /// The tile layers.
   pub layers: Vec<CompiledLayer>,
   /// The resolved metatile dictionary.
   pub dictionary: Vec<String>,
   /// Four map entries per metatile: tile, flips and palette bank.
   pub metatiles: Vec<[u16; METATILE_TILES]>,
   /// The tiles loaded into VRAM.
   pub tiles: Vec<Tile>,
   /// The palette banks loaded.
   pub palettes: Vec<Palette>,
   /// The tile animations running.
   pub animations: Vec<MapAnimation>,
   /// The chunks, by row, then column.
   pub chunks: Vec<CompiledChunk>,
   /// Where each chunk is in [`Self::chunks`].
   pub chunk_index: HashMap<Cell, usize>,
   /// The rectangle of chunk positions the map spans.
   pub grid: CellArea,
   /// The border's phase (x, y) and size.
   pub border_area: CellArea,
   /// Per tile layer, the border's metatile ids, rows first.
   pub border: Vec<Vec<u16>>,
   /// The color behind every layer.
   pub backdrop: Color5,
   /// Whether running is off, and whether an escape rope leads here, as bits.
   pub flags: i64,
   /// The darkness level (0: lit).
   pub darkness: i64,
   /// A bit per map tag of the world.
   pub tags: i64,
   /// The map's kind: its number in the world + 1, or 0.
   pub kind: usize,
   /// Cells around the walker objects spawn in: left, right, up, down.
   pub object_view: Vec<i64>,
   /// The override sets.
   pub override_sets: Vec<OverrideSet>,
}

impl CompiledMap {
   /// A cell's attributes with the world's behavior numbers ([`UNPAINTED`] where the border shows).
   pub fn attribute_at(&self, cell: Cell) -> u32 {
      let position = (cell.y & CHUNK_MASK) as usize * CHUNK + (cell.x & CHUNK_MASK) as usize;
      let found = self.chunk_index.get(&map_cells::chunk_of(cell));
      found.map_or(UNPAINTED, |&found| self.chunks[found].cells[position])
   }

   /// The metatiles the chunks span.
   pub fn cell_area(&self) -> CellArea {
      let side = CHUNK as i32;
      let grid = self.grid;
      CellArea::new(grid.x * side, grid.y * side, grid.w * side, grid.h * side)
   }

   /// The tile layers back to front: higher priority numbers behind, on a tie the higher background behind.
   pub fn draw_order(&self) -> Vec<usize> {
      let mut order: Vec<usize> = (0..self.layers.len()).collect();
      order.sort_by_key(|&i| Reverse((self.layers[i].priority, self.layers[i].bg)));
      order
   }

   /// The metatile id a layer shows at a cell, the border included.
   pub fn metatile_at(&self, layer: usize, cell: Cell) -> u16 {
      let position = (cell.y & CHUNK_MASK) as usize * CHUNK + (cell.x & CHUNK_MASK) as usize;

      if let Some(&found) = self.chunk_index.get(&map_cells::chunk_of(cell)) {
         let chunk = &self.chunks[found];

         if chunk.cells[position] != UNPAINTED {
            return chunk.layers[layer][position];
         }
      }

      // Elsewhere the border pattern repeats, shifted by its phase.
      let area = self.border_area;
      let column = (cell.x + area.x).rem_euclid(area.w);
      let row = (cell.y + area.y).rem_euclid(area.h);
      self.border[layer][(row * area.w + column) as usize]
   }
}

//! Numbers and words of the map and tileset formats, as the engine's map compiler defines them.

use crate::error::Outcome;
use crate::refuse;

/// World manifest schema.
pub const WORLD_SCHEMA: &str = "capsule.world/1";

/// Tileset manifest schema.
pub const TILESET_SCHEMA: &str = "capsule.tileset/2";

/// Map manifest schema.
pub const MAP_SCHEMA: &str = "capsule.map/2";

/// Metatiles per chunk side.
pub const CHUNK: usize = 8;

/// Shift from a metatile coordinate to its chunk's.
pub const CHUNK_SHIFT: i32 = 3;

/// Mask of a metatile coordinate's position inside its chunk.
pub const CHUNK_MASK: i32 = CHUNK as i32 - 1;

/// Cells of a chunk.
pub const CHUNK_CELLS: usize = CHUNK * CHUNK;

/// Tile layers a map may have, one per GBA background.
pub const MAX_LAYERS: usize = 4;

/// The highest background number.
pub const MAX_BG: i64 = MAX_LAYERS as i64 - 1;

/// The backmost draw priority; 0 is the front.
pub const MAX_PRIORITY: i64 = 3;

/// Entries a map's metatile dictionary may hold.
pub const MAX_METATILES: usize = 0xFFF;

/// 4bpp tiles a map's VRAM holds.
pub const MAX_TILES: usize = 1024;

/// Background palette banks a map may use.
pub const MAX_PALETTES: usize = 13;

/// Tile animations a map may run.
pub const MAX_ANIMATIONS: usize = 32;

/// Entries a map's behavior dictionary may hold.
pub const MAX_BEHAVIORS: usize = 256;

/// Largest border side, in metatiles.
pub const MAX_BORDER_SIZE: i64 = 8;

/// Map tags a world may declare.
pub const MAX_MAP_TAGS: usize = 16;

/// Darkness levels a world may declare.
pub const MAX_DARKNESS: usize = 15;

/// Darkness levels of a world that states none.
pub const DEFAULT_DARKNESS_LEVELS: usize = 4;

/// Tile references of a metatile (2 x 2 tiles).
pub const METATILE_TILES: usize = 4;

/// The "metatiles" value of a map whose dictionary is every metatile of its tilesets.
pub const ALL_METATILES: &str = "all";

/// The behavior of a world that names none.
pub const DEFAULT_BEHAVIOR: &str = "normal";

/// The backdrop color of a map that names none.
pub const DEFAULT_BACKDROP: &str = "#000000";

/// The purpose of a layer that names none.
pub const DEFAULT_PURPOSE: &str = "terrain";

/// The content of every tile layer.
pub const LAYER_CONTENT: &str = "tilemap";

/// Layer purposes, in the order editors offer them.
pub const PURPOSES: [&str; 7] = [
   "terrain",
   "geometry",
   "canopy",
   "infrastructure",
   "backdrop",
   "environment_effect",
   "unused",
];

/// A tile layer of a new map.
#[derive(Clone, Copy, Debug)]
pub struct LayerSpec {
   /// The background it is drawn on.
   pub bg: i64,
   /// Its draw priority (0 is the front).
   pub priority: i64,
   /// One of [`PURPOSES`].
   pub purpose: &'static str,
}

/// Tile layers of a new map, back to front. BG0 stays free for text windows.
pub const DEFAULT_LAYERS: [LayerSpec; 3] = [
   LayerSpec {
      bg: 3,
      priority: 3,
      purpose: "terrain",
   },
   LayerSpec {
      bg: 2,
      priority: 2,
      purpose: "terrain",
   },
   LayerSpec {
      bg: 1,
      priority: 1,
      purpose: "canopy",
   },
];

/// A cell of a map, in metatiles (or a chunk's position, in chunks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
   /// Column.
   pub x: i32,
   /// Row.
   pub y: i32,
}

impl Cell {
   /// The cell in a column and row.
   pub const fn new(x: i32, y: i32) -> Self {
      Self { x, y }
   }
}

/// A rectangle of a map, in metatiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellArea {
   /// Left column.
   pub x: i32,
   /// Top row.
   pub y: i32,
   /// Columns.
   pub w: i32,
   /// Rows.
   pub h: i32,
}

impl CellArea {
   /// An area by its corner and size.
   pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
      Self { x, y, w, h }
   }

   /// The smallest area holding two cells.
   pub fn between(a: Cell, b: Cell) -> Self {
      Self::new(
         a.x.min(b.x),
         a.y.min(b.y),
         (a.x - b.x).abs() + 1,
         (a.y - b.y).abs() + 1,
      )
   }

   /// The smallest area holding some cells; nothing without cells.
   pub fn around(cells: impl IntoIterator<Item = Cell>) -> Option<Self> {
      cells.into_iter().fold(None, |area: Option<Self>, cell| {
         let known = area.unwrap_or(Self::between(cell, cell));
         let first = Cell::new(known.x.min(cell.x), known.y.min(cell.y));
         let last = Cell::new(
            (known.x + known.w - 1).max(cell.x),
            (known.y + known.h - 1).max(cell.y),
         );
         Some(Self::between(first, last))
      })
   }

   /// How many cells it has.
   pub fn count(self) -> i64 {
      i64::from(self.w) * i64::from(self.h)
   }

   /// The cells, rows first.
   pub fn cells(self) -> impl Iterator<Item = Cell> {
      (self.y..self.y + self.h).flat_map(move |y| (self.x..self.x + self.w).map(move |x| Cell::new(x, y)))
   }

   /// Whether a cell is inside.
   pub fn contains(self, cell: Cell) -> bool {
      cell.x >= self.x && cell.x < self.x + self.w && cell.y >= self.y && cell.y < self.y + self.h
   }
}

/// A field of an attribute cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeField {
   /// 0 passable, 1-3 blocked.
   Collision,
   /// The level, 0-15.
   Elevation,
   /// Index into the map's behavior dictionary.
   Behavior,
   /// Whether wild encounters happen here.
   Encounter,
   /// Which of the map's encounter tables the cell uses.
   Slot,
   /// Environment tag, 0-255.
   Env,
}

/// Every bit of an attribute cell a field uses.
pub const CELL_BITS: i64 = 0x07FF_FFFF;

/// A newly painted cell: the first behavior, everything else 0.
pub const DEFAULT_CELL: i64 = 0;

impl AttributeField {
   /// Every field, in the order editors offer them.
   pub const ALL: [Self; 6] = [
      Self::Collision,
      Self::Elevation,
      Self::Behavior,
      Self::Encounter,
      Self::Slot,
      Self::Env,
   ];

   /// The highest value and the bit position of the field.
   const fn layout(self) -> (i64, u32) {
      match self {
         Self::Collision => (0x3, 16),
         Self::Elevation => (0xF, 18),
         Self::Behavior => (0xFF, 0),
         Self::Encounter => (0x1, 22),
         Self::Slot => (0xF, 23),
         Self::Env => (0xFF, 8),
      }
   }

   /// The name the manifests' tools give the field.
   pub const fn name(self) -> &'static str {
      match self {
         Self::Collision => "collision",
         Self::Elevation => "elevation",
         Self::Behavior => "behavior",
         Self::Encounter => "encounter",
         Self::Slot => "slot",
         Self::Env => "env",
      }
   }

   /// The field with a name.
   pub fn named(name: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|field| field.name() == name)
   }

   /// The field's highest value.
   pub const fn highest(self) -> i64 {
      self.layout().0
   }

   /// The field's value in an attribute cell.
   pub const fn get(self, cell: i64) -> i64 {
      let (mask, shift) = self.layout();
      (cell >> shift) & mask
   }

   /// An attribute cell with the field changed.
   pub fn with(self, cell: i64, value: i64) -> Outcome<i64> {
      let (mask, shift) = self.layout();

      if value < 0 || value > mask {
         refuse!("{} is 0-{mask}", self.name());
      }

      Ok((cell & !(mask << shift)) | (value << shift))
   }
}

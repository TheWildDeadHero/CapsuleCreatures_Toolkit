//! Where a plan's tiles, maps and palettes stand in video memory.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use indexmap::IndexMap;

use super::fields::{Item, Section, items};
use super::{MODES, OBJECT_BANKS, OBJECT_TILES, mode_of};
use crate::assets::{AssetFiles, manifest};
use crate::compilers::assets::CompiledAssets;
use crate::compilers::assets::screen::{BitsPerPixel, CompiledPalette, CompiledTilemap, CompiledTiles};
use crate::documents::Document;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::screens::graphics::{self, GraphicKind, ROW_CELLS};
use crate::texts::window::{Storage, TILE_BYTES};

/// Bytes of the backgrounds' video memory.
pub const BACKGROUND_BYTES: i64 = 0x10000;

/// Bytes of a block of tiles.
pub const CHAR_BLOCK_BYTES: i64 = 0x4000;

/// Bytes of a block of map entries.
pub const SCREEN_BLOCK_BYTES: i64 = 0x800;

/// Map blocks of each size of a text layer's map.
const SIZE_BLOCKS: [i64; 4] = [1, 2, 2, 4];

/// Cells across and down of each size of a text layer's map.
const SIZE_CELLS: [(i64, i64); 4] = [(32, 32), (64, 32), (32, 64), (64, 64)];

/// Cells per side of the smallest map of an affine layer.
const AFFINE_CELLS: i64 = 16;

/// The layers each mode shows.
const LAYERS_OF_MODE: [&[i64]; MODES as usize] = [&[0, 1, 2, 3], &[0, 1, 2], &[2, 3]];

/// The affine layers of each mode.
const AFFINE_OF_MODE: [&[i64]; MODES as usize] = [&[], &[2], &[2, 3]];

/// The layers a mode shows.
pub fn layers_of_mode(mode: i64) -> &'static [i64] {
   LAYERS_OF_MODE.get(mode as usize).copied().unwrap_or_default()
}

/// A layer of a plan as its mode shows it.
#[derive(Clone, Copy, Debug)]
pub struct Layer<'a> {
   /// The plan's item.
   pub item: Item<'a>,
   /// The background it is.
   pub background: i64,
   /// Whether it can turn.
   pub is_affine: bool,
}

impl<'a> Layer<'a> {
   /// A layer in a mode.
   pub fn new(item: Item<'a>, mode: i64) -> Self {
      let background = item.number("bg");
      let affine = AFFINE_OF_MODE.get(mode as usize).copied().unwrap_or_default();
      Self {
         item,
         background,
         is_affine: affine.contains(&background),
      }
   }

   /// Bits of its tiles' pixels.
   pub fn depth(&self) -> BitsPerPixel {
      if self.is_affine || self.item.is_on("bpp8") {
         BitsPerPixel::Eight
      } else {
         BitsPerPixel::Four
      }
   }

   /// Bytes of a tile.
   pub fn tile_bytes(&self) -> i64 {
      self.depth().tile_bytes() as i64
   }

   fn size(&self) -> usize {
      self
         .item
         .number("screen_size")
         .clamp(0, SIZE_CELLS.len() as i64 - 1) as usize
   }

   /// Cells across and down of its map.
   pub fn cells(&self) -> (i64, i64) {
      if self.is_affine {
         let side = AFFINE_CELLS << self.size();
         (side, side)
      } else {
         SIZE_CELLS[self.size()]
      }
   }

   /// Bytes of its map.
   pub fn map_bytes(&self) -> i64 {
      if self.is_affine {
         let (w, h) = self.cells();
         w * h
      } else {
         SIZE_BLOCKS[self.size()] * SCREEN_BLOCK_BYTES
      }
   }

   /// Where its tiles are counted from.
   pub fn tiles_start(&self) -> i64 {
      self.item.number("char_block") * CHAR_BLOCK_BYTES
   }

   /// Where its map is.
   pub fn map_start(&self) -> i64 {
      self.item.number("screen_block") * SCREEN_BLOCK_BYTES
   }

   /// Where its own tiles are loaded.
   pub fn load_start(&self) -> i64 {
      let first = self.item.number("first_tile") + self.item.number("tiles_offset");
      self.tiles_start() + first * self.tile_bytes()
   }

   /// The place in its map of a cell; cells outside it are those of the other side.
   pub fn cell_index(&self, x: i64, y: i64) -> i64 {
      let (w, h) = self.cells();
      let (x, y) = (x.rem_euclid(w), y.rem_euclid(h));

      if self.is_affine {
         return y * w + x;
      }

      let block = y / ROW_CELLS * (w / ROW_CELLS) + x / ROW_CELLS;
      block * ROW_CELLS * ROW_CELLS + y % ROW_CELLS * ROW_CELLS + x % ROW_CELLS
   }
}

/// The layers a plan shows, by background; with the ones applied later in the place of those before them if asked.
pub fn active_layers(plan: &Json, with_later: bool) -> BTreeMap<i64, Layer<'_>> {
   let mode = mode_of(plan).unwrap_or(0);
   let mut found = BTreeMap::new();

   for later in [false, true] {
      if later && !with_later {
         break;
      }

      for item in items(plan, Section::Layers).filter(|item| item.is_on("later") == later) {
         let layer = Layer::new(item, mode);
         found.insert(layer.background, layer);
      }
   }

   found
}

/// The memory a window's tiles take.
pub fn window_storage(window: Item) -> Storage {
   Storage {
      width: window.number("w"),
      height: window.number("h"),
   }
}

/// Tiles and bytes of all windows together.
pub fn windows_storage(plan: &Json) -> (i64, i64) {
   let tiles = items(plan, Section::Windows)
      .map(|window| window_storage(window).tiles())
      .sum::<i64>();
   (tiles, tiles * TILE_BYTES)
}

type FoundAsset = Result<Rc<CompiledAssets>, String>;

/// The compiled graphics a plan names, each compiled once.
pub struct PlanAssets<'a> {
   manifest: &'a Document,
   found: RefCell<HashMap<String, FoundAsset>>,
}

impl<'a> PlanAssets<'a> {
   /// The assets of a manifest.
   pub fn new(manifest: &'a Document) -> Self {
      Self {
         manifest,
         found: RefCell::default(),
      }
   }

   /// An asset of a kind, or what is wrong with it.
   fn get(&self, key: &str, kind: GraphicKind) -> FoundAsset {
      if let Some(found) = self.found.borrow().get(key) {
         return found.clone();
      }

      let found = self.compile(key, kind);
      self.found.borrow_mut().insert(key.to_string(), found.clone());
      found
   }

   fn compile(&self, key: &str, kind: GraphicKind) -> FoundAsset {
      let data = self.manifest.data();
      let Some(asset) = manifest::find(&data, key) else {
         return Err("no such asset in the manifest".to_string());
      };

      if GraphicKind::of(asset) != Some(kind) {
         let own = plain(asset.get("kind").unwrap_or(&Json::Null));
         return Err(format!("is a {own}, not a {}", kind.word()));
      }

      let report = graphics::report(&data, asset, &AssetFiles::of(self.manifest));

      match (report.error, report.compiled) {
         (None, Some(compiled)) => Ok(Rc::new(compiled)),
         (Some(problem), _) if !problem.is_empty() => Err(problem),
         _ => Err("does not compile".to_string()),
      }
   }

   /// The tiles an item names; nothing when it names none.
   pub fn tiles(&self, item: Item) -> Option<Result<CompiledTiles, String>> {
      let found = self.get(item.asset("tiles")?, GraphicKind::Tiles);
      Some(found.and_then(|assets| {
         assets
            .tiles
            .first()
            .cloned()
            .ok_or_else(|| "is no tiles".to_string())
      }))
   }

   /// The map an item names; nothing when it names none.
   pub fn tilemap(&self, item: Item) -> Option<Result<CompiledTilemap, String>> {
      let found = self.get(item.asset("tilemap")?, GraphicKind::Tilemap);
      Some(found.and_then(|assets| {
         assets
            .tilemaps
            .first()
            .cloned()
            .ok_or_else(|| "is no tilemap".to_string())
      }))
   }

   /// The palette an item names; nothing when it names none.
   pub fn palette(&self, item: Item) -> Option<Result<CompiledPalette, String>> {
      let found = self.get(item.asset("palette")?, GraphicKind::Palette);
      Some(found.and_then(|assets| {
         assets
            .palettes
            .first()
            .cloned()
            .ok_or_else(|| "is no palette".to_string())
      }))
   }
}

/// What stands in a part of video memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionKind {
   /// Tiles.
   Tiles,
   /// A map.
   Map,
}

/// A part of video memory a plan uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
   /// What it is, for people.
   pub owner: String,
   /// What stands in it.
   pub kind: RegionKind,
   /// The first byte.
   pub start: i64,
   /// The byte after the last.
   pub end: i64,
   /// The background it is of.
   pub background: i64,
   /// What is loaded there: the same tiles may be loaded in the same place twice.
   pub source: String,
}

impl Region {
   /// Its first and last byte, for people.
   pub fn span(&self) -> String {
      format!("0x{:04X}-0x{:04X}", self.start, self.end - 1)
   }
}

/// The parts of background memory a plan uses.
pub fn regions(plan: &Json, assets: &PlanAssets, with_later: bool) -> Vec<Region> {
   let mut found = Vec::new();

   for (background, layer) in active_layers(plan, with_later) {
      if let Some(Ok(tiles)) = assets.tiles(layer.item) {
         let key = layer.item.text("tiles");
         let start = layer.load_start();
         found.push(Region {
            owner: format!("BG{background} tiles ({key})"),
            kind: RegionKind::Tiles,
            start,
            end: start + tiles.tiles.len() as i64 * layer.tile_bytes(),
            background,
            source: key,
         });
      }

      for window in items(plan, Section::Windows).filter(|window| window.number("bg") == background) {
         let name = window.text("name");
         let start = layer.tiles_start() + window.number("first_tile") * layer.tile_bytes();
         let tiles = window.number("w") * window.number("h");
         found.push(Region {
            owner: format!("window {name} tiles (BG{background})"),
            kind: RegionKind::Tiles,
            start,
            end: start + tiles * layer.tile_bytes(),
            background,
            source: format!("window:{name}"),
         });
      }

      let start = layer.map_start();
      found.push(Region {
         owner: format!("BG{background} map"),
         kind: RegionKind::Map,
         start,
         end: start + layer.map_bytes(),
         background,
         source: format!("map{background}"),
      });
   }

   found
}

/// Where the tiles of a sheet stand in sprite memory.
#[derive(Clone, Debug)]
pub struct SheetPlace {
   /// The sheet's tag.
   pub tag: i64,
   /// The first tile; nothing when they do not fit.
   pub start: Option<i64>,
   /// How many tiles.
   pub count: i64,
   /// The tiles that are loaded; nothing for a reserve.
   pub tiles: Option<CompiledTiles>,
}

/// Places a plan's sheets in sprite memory one after the other, as the engine does.
pub fn place_sheets(plan: &Json, assets: &PlanAssets) -> Vec<SheetPlace> {
   let mut is_used = vec![false; OBJECT_TILES as usize];
   let mut places = Vec::new();

   for sheet in items(plan, Section::Sheets) {
      let tiles = assets.tiles(sheet).and_then(Result::ok);
      let count = tiles
         .as_ref()
         .map_or(sheet.number("reserve"), |tiles| tiles.tiles.len() as i64);
      let room = usize::try_from(count).ok().filter(|&count| count > 0);
      let start = room.and_then(|count| is_used.windows(count).position(|part| !part.contains(&true)));

      if let (Some(start), Some(count)) = (start, room) {
         is_used[start..start + count].fill(true);
      }

      places.push(SheetPlace {
         tag: sheet.number("tag"),
         start: start.map(|start| start as i64),
         count,
         tiles,
      });
   }

   places
}

/// The banks of sprite palettes by their tags.
pub fn object_banks(plan: &Json) -> IndexMap<i64, i64> {
   banks_by(plan, |palette| palette.number("tag"))
}

/// The banks of sprite palettes by what `tag_of` reads of each.
fn banks_by<T: std::hash::Hash + Eq>(plan: &Json, tag_of: impl Fn(&Item<'_>) -> T) -> IndexMap<T, i64> {
   let mut banks = IndexMap::new();

   for palette in items(plan, Section::Palettes).filter(|palette| palette.text("target") == "obj") {
      let next = banks.len() as i64;

      if next < OBJECT_BANKS {
         banks.entry(tag_of(&palette)).or_insert(next);
      }
   }

   banks
}

/// How a plan uses video memory, a line for each part.
pub fn memory_lines(plan: &Json, manifest: &Document, with_later: bool) -> Outcome<Vec<String>> {
   mode_of(plan)?;
   let assets = PlanAssets::new(manifest);
   let mut found = regions(plan, &assets, with_later);
   found.sort_by_key(|region| (region.start, region.end));
   let mut lines = Vec::new();

   for region in found {
      let blocks = match region.kind {
         RegionKind::Tiles => format!("char block {}", region.start.div_euclid(CHAR_BLOCK_BYTES)),
         RegionKind::Map => format!(
            "screen blocks {}-{}",
            region.start.div_euclid(SCREEN_BLOCK_BYTES),
            (region.end - 1).div_euclid(SCREEN_BLOCK_BYTES)
         ),
      };
      lines.push(format!(
         "{}  {:6} B  {blocks:20} {}",
         region.span(),
         region.end - region.start,
         region.owner
      ));
   }

   for place in place_sheets(plan, &assets) {
      if let Some(start) = place.start {
         let how = if place.tiles.is_some() {
            "loaded"
         } else {
            "reserved"
         };
         lines.push(format!(
            "OBJ tiles {start}-{}  sheet tag {} ({how})",
            start + place.count - 1,
            place.tag
         ));
      }
   }

   for (tag, bank) in banks_by(plan, |palette| palette.text("tag")) {
      lines.push(format!("OBJ bank {bank}  palette tag {tag}"));
   }

   Ok(lines)
}

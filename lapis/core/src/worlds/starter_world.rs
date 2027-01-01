//! What every new game starts with: a tileset of three simple shapes and a map that shows them, enough for the game
//! to build and for the map editor to have something to paint with.

use std::ops::RangeInclusive;

use super::format::{AttributeField, CHUNK, Cell, CellArea};
use super::map_border::MapBorder;
use super::tilesets::{METATILE_SIDE, TileName, add_metatile, block};
use super::{NewMap, World, map_cells, map_dictionary, map_layers};
use crate::compilers::tile::TILE_SIZE;
use crate::engine;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The tileset's name.
pub const TILESET: &str = "basic";

/// The map's name; the world starts on it.
pub const START_MAP: &str = "start";

/// The tileset's sheet.
const SHEET: &str = "shapes";

/// The sheet's colors; shapes name them by their place counted from 1 (0 is transparent).
const PALETTE: [&str; 6] = ["#58a838", "#387828", "#d0b070", "#a08048", "#888888", "#505050"];

/// The metatiles, left to right on the sheet.
const METATILES: [&str; 3] = [GROUND, PATH, WALL];
const GROUND: &str = "ground";
const PATH: &str = "path";
const WALL: &str = "wall";

/// Side of a metatile, pixels.
const METATILE_PIXELS: usize = TILE_SIZE * METATILE_SIDE;

/// Width of the wall's frame and seams, pixels.
const LINE_WIDTH: usize = 1;

/// The engine's header with its screen size.
const VIDEO_HEADER: &str = "capsule/hal/video.h";

/// Screen width when the engine's header cannot be read.
const DEFAULT_SCREEN_WIDTH: i64 = 240;

/// Screen height when the engine's header cannot be read.
const DEFAULT_SCREEN_HEIGHT: i64 = 160;

/// The map's tile layer that is painted: the back one.
const BACK_LAYER: usize = 0;

/// Collision of a wall cell.
const WALL_COLLISION: i64 = 1;

/// Where the player looks at the start.
const START_FACING: &str = "down";

const TILESET_NOTES: &str = "New game's tileset: simple shapes drawn by the engine's compiler (no image). Add \
                             sheets and metatiles on the Tileset tab, or replace it.";

const MAP_NOTES: &str = "New game's first map: ground in a ring of wall (blocked), a path across the middle where \
                         the world starts. Paint it on the Map tab.";

/// A shape of the sheet: what it is, its area, its color, and what else it needs.
fn shape(kind: &str, area: [usize; 4], color: usize, more: &[(&str, usize)]) -> Json {
   let [x, y, w, h] = area;
   let mut shape = Json::object([
      ("shape", kind.into()),
      ("x", x.into()),
      ("y", y.into()),
      ("w", w.into()),
      ("h", h.into()),
      ("color", color.into()),
   ]);

   for (key, value) in more {
      shape.set(key, *value);
   }

   shape
}

/// The shapes the sheet is drawn from: a filled square per metatile, and its details.
fn sheet_shapes() -> Json {
   let size = METATILE_PIXELS;
   let whole = |column: usize| [column * size, 0, size, size];
   let dots = |count, seed| [("count", count), ("seed", seed), ("size", 1)];
   let wall_x = 2 * size;
   let seam_y = size / 2 - LINE_WIDTH;

   Json::array([
      // Green ground and sand, each with darker dots.
      shape("rect", whole(0), 1, &[]),
      shape("dots", whole(0), 2, &dots(8, 1)),
      shape("rect", whole(1), 3, &[]),
      shape("dots", whole(1), 4, &dots(6, 2)),
      // Grey bricks: a dark frame, a seam across, and an upright one in each course.
      shape("rect", whole(2), 5, &[]),
      shape("frame", whole(2), 6, &[("width", LINE_WIDTH)]),
      shape("rect", [wall_x, seam_y, size, LINE_WIDTH], 6, &[]),
      shape("rect", [wall_x + size / 2, 0, LINE_WIDTH, seam_y], 6, &[]),
      shape(
         "rect",
         [wall_x + size / 4, seam_y, LINE_WIDTH, size - seam_y],
         6,
         &[],
      ),
   ])
}

/// The map's area: the engine's screen in metatiles, rounded up to whole chunks.
fn map_area() -> CellArea {
   let side = |name, default| {
      let pixels = engine::header_constant(VIDEO_HEADER, name, default);
      let pixels = usize::try_from(pixels).unwrap_or_default();
      (pixels.div_ceil(METATILE_PIXELS).div_ceil(CHUNK) * CHUNK) as i32
   };
   CellArea::new(
      0,
      0,
      side("kScreenWidth", DEFAULT_SCREEN_WIDTH),
      side("kScreenHeight", DEFAULT_SCREEN_HEIGHT),
   )
}

fn add_tileset(world: &World) -> Outcome<()> {
   let sheet_columns = METATILES.len() * METATILE_SIDE;
   let sheet = Json::object([
      ("name", SHEET.into()),
      ("palette", Json::array(PALETTE)),
      ("size", Json::array([sheet_columns * TILE_SIZE, METATILE_PIXELS])),
      ("shapes", sheet_shapes()),
   ]);

   world.add_tileset(TILESET)?.edit("Starter tileset", |tileset| {
      tileset.set("editor", Json::object([("notes", TILESET_NOTES.into())]));
      tileset.list_or_new("sheets").push(sheet);

      for (column, name) in METATILES.iter().enumerate() {
         let corner = TileName::new(SHEET, column * METATILE_SIDE);
         let rows = block(&corner, sheet_columns, METATILE_SIDE, METATILE_SIDE);
         let mut tiles = rows.iter().flatten().map(|tile| Some(tile.text()));
         add_metatile(tileset, name, std::array::from_fn(|_| tiles.next().flatten()));
      }

      Ok(())
   })
}

/// The cells of some columns and rows.
fn cells(columns: RangeInclusive<i32>, rows: RangeInclusive<i32>) -> impl Iterator<Item = Cell> {
   rows.flat_map(move |y| columns.clone().map(move |x| Cell::new(x, y)))
}

fn paint_map(map: &mut Json, area: CellArea, start: Cell) -> Outcome<()> {
   map.set("editor", Json::object([("notes", MAP_NOTES.into())]));
   let mut index = |name: &str| map_dictionary::index_of(map, &format!("{TILESET}/{name}"), &|_| Vec::new());
   let (ground, path, wall) = (index(GROUND)?, index(PATH)?, index(WALL)?);
   let (last_x, last_y) = (area.w - 1, area.h - 1);

   for cell in area.cells() {
      map_cells::paint(map, BACK_LAYER, cell, Some(ground))?;
   }

   for cell in cells(0..=last_x, start.y..=start.y) {
      map_cells::paint(map, BACK_LAYER, cell, Some(path))?;
   }

   let is_edge = |cell: &Cell| [0, last_x].contains(&cell.x) || [0, last_y].contains(&cell.y);

   for cell in area.cells().filter(is_edge) {
      map_cells::paint(map, BACK_LAYER, cell, Some(wall))?;
      map_cells::set_attribute(map, cell, AttributeField::Collision, WALL_COLLISION)?;
   }

   // Outside the map: wall on the back layer, nothing on the others.
   let mut border = MapBorder::of(map);
   border.patterns = (0..map_layers::count(map))
      .map(|layer| vec![(layer == BACK_LAYER).then_some(wall)])
      .collect();
   border.store(map);
   Ok(())
}

/// Adds the starter tileset and map to a world and starts it there, unsaved. Gives lines that say so.
pub fn fill(world: &World) -> Outcome<Vec<String>> {
   let has = |names: Vec<String>, name: &str| names.iter().any(|known| known == name);

   if has(world.tileset_names(), TILESET) || has(world.map_names(), START_MAP) {
      refuse!(
         "the world has a tileset {} or a map {} already",
         repr_text(TILESET),
         repr_text(START_MAP)
      );
   }

   let area = map_area();
   let start = Cell::new(area.w / 2, area.h / 2);
   add_tileset(world)?;

   let new_map = NewMap {
      tilesets: vec![TILESET.to_string()],
      ..NewMap::default()
   };
   world
      .add_map(START_MAP, new_map)?
      .edit("Starter map", |map| paint_map(map, area, start))?;

   world.file().edit("Start position", |data| {
      data.set(
         "start",
         Json::object([
            ("map", START_MAP.into()),
            ("x", start.x.into()),
            ("y", start.y.into()),
            ("facing", START_FACING.into()),
         ]),
      );
      Ok(())
   })?;

   Ok(vec![
      format!(
         "tileset {TILESET}: {} simple-shape metatiles ({})",
         METATILES.len(),
         METATILES.join(", ")
      ),
      format!(
         "map {START_MAP}: {} x {}, start at {},{} facing {START_FACING}",
         area.w, area.h, start.x, start.y
      ),
   ])
}

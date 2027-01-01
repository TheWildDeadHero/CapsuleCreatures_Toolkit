//! The cells of a map: sparse chunks of 8 x 8 metatiles. Each chunk holds an attribute cell per metatile (null:
//! unpainted, the border shows there) and one grid of dictionary indices per tile layer. Functions that change a map
//! belong inside its document's edit().

use std::collections::{HashMap, HashSet};

use super::format::{AttributeField, CHUNK, CHUNK_MASK, CHUNK_SHIFT, Cell, CellArea, DEFAULT_CELL};
use super::map_layers;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray};

/// Most cells one flood fill changes.
pub const FILL_LIMIT: usize = 65536;

/// The four neighbours a flood fill spreads to.
const NEIGHBOURS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// The key of the chunks in a map.
const CHUNKS: &str = "chunks";

/// Chunk indices by position.
pub type ChunkIndex = HashMap<Cell, usize>;

// -- chunks ----------------------------------------------------------------------------------------------------------

/// A map's chunks.
pub fn chunks(map: &Json) -> &[Json] {
   map.entries(CHUNKS)
}

/// A chunk's position, in chunks.
pub fn position(chunk: &Json) -> Option<Cell> {
   match chunk.entries("at") {
      [Json::Integer(x), Json::Integer(y)] => Some(Cell::new(*x as i32, *y as i32)),
      _ => None,
   }
}

/// Refuses a map with a chunk that has no position.
fn check_positions(map: &Json) -> Outcome<()> {
   if chunks(map).iter().all(|chunk| position(chunk).is_some()) {
      Ok(())
   } else {
      Err(StudioError::new("a chunk of the map has no position"))
   }
}

/// Chunk indices by position, for views that read many cells.
pub fn chunk_index(map: &Json) -> ChunkIndex {
   chunks(map)
      .iter()
      .enumerate()
      .filter_map(|(i, chunk)| Some((position(chunk)?, i)))
      .collect()
}

/// The position of the chunk holding a cell.
pub fn chunk_of(cell: Cell) -> Cell {
   Cell::new(cell.x >> CHUNK_SHIFT, cell.y >> CHUNK_SHIFT)
}

/// The metatiles covered by every chunk; nothing without chunks.
pub fn bounds(map: &Json) -> Option<CellArea> {
   let side = CHUNK as i32;
   let span = CellArea::around(chunks(map).iter().filter_map(position))?;
   Some(CellArea::new(
      span.x * side,
      span.y * side,
      span.w * side,
      span.h * side,
   ))
}

/// Removes the chunks without a painted cell.
pub fn trim(map: &mut Json) {
   map.list_or_new(CHUNKS).retain(|chunk| {
      let rows = chunk.entries("cells").iter().filter_map(Json::as_array);
      rows.flatten().any(|cell| !cell.is_null())
   });
}

fn empty_grid() -> Json {
   Json::array((0..CHUNK).map(|_| Json::Array(vec![Json::Null; CHUNK])))
}

/// A chunk's grid for a tile layer, created when missing.
pub(super) fn grid_mut(chunk: &mut Json, layer: usize, layer_count: usize) -> &mut JsonArray {
   let grids = chunk.list_or_new("layers");

   while grids.len() < layer_count {
      grids.push(empty_grid());
   }

   // A layer that shows nothing in the chunk may be stored as null.
   if grids[layer].as_array().is_none() {
      grids[layer] = empty_grid();
   }

   grids[layer].as_array_mut().expect("just made")
}

fn find_chunk(map: &Json, cell: Cell) -> Option<usize> {
   let wanted = Some(chunk_of(cell));
   chunks(map).iter().position(|chunk| position(chunk) == wanted)
}

/// The chunk holding a cell, added empty when missing (chunks stay sorted by row, then column).
fn chunk_or_new(map: &mut Json, cell: Cell) -> Outcome<usize> {
   if let Some(found) = find_chunk(map, cell) {
      return Ok(found);
   }

   check_positions(map)?;
   let at = chunk_of(cell);
   let layers = (0..map_layers::count(map)).map(|_| empty_grid());
   let made = Json::object([
      ("at", Json::array([at.x, at.y])),
      ("cells", empty_grid()),
      ("layers", Json::array(layers)),
   ]);

   let all = map.list_or_new(CHUNKS);
   all.push(made);
   all.sort_by_key(|chunk| position(chunk).map(|p| (p.y, p.x)));
   Ok(find_chunk(map, cell).expect("just added"))
}

// -- entries ---------------------------------------------------------------------------------------------------------

/// A dictionary index from its JSON value.
pub fn index(value: &Json) -> Option<usize> {
   value.as_integer().and_then(|number| usize::try_from(number).ok())
}

/// A cell's column and row inside its chunk.
fn inside(cell: Cell) -> (usize, usize) {
   ((cell.x & CHUNK_MASK) as usize, (cell.y & CHUNK_MASK) as usize)
}

fn entry(grid: &[Json], cell: Cell) -> Option<&Json> {
   let (column, row) = inside(cell);
   grid.get(row)?.as_array()?.get(column)
}

fn set_entry(grid: &mut JsonArray, cell: Cell, value: Json) {
   let (column, row) = inside(cell);
   let found = grid
      .get_mut(row)
      .and_then(Json::as_array_mut)
      .and_then(|cells| cells.get_mut(column));

   if let Some(place) = found {
      *place = value;
   }
}

/// A chunk's attribute cell; nothing when it is unpainted.
pub fn attribute_in(chunk: &Json, cell: Cell) -> Option<i64> {
   entry(chunk.entries("cells"), cell)?.as_integer()
}

/// The dictionary index a chunk shows on a layer.
pub fn tile_in(chunk: &Json, layer: usize, cell: Cell) -> Option<usize> {
   index(entry(chunk.entries("layers").get(layer)?.as_array()?, cell)?)
}

/// An attribute cell; nothing when it is unpainted.
pub fn get_attribute(map: &Json, cell: Cell) -> Option<i64> {
   attribute_in(&chunks(map)[find_chunk(map, cell)?], cell)
}

/// The dictionary index painted on a layer.
pub fn get_tile(map: &Json, layer: usize, cell: Cell) -> Option<usize> {
   tile_in(&chunks(map)[find_chunk(map, cell)?], layer, cell)
}

/// Whether a cell is painted (elsewhere the border shows, and it is always blocked).
pub fn is_painted(map: &Json, cell: Cell) -> bool {
   get_attribute(map, cell).is_some()
}

// -- painting --------------------------------------------------------------------------------------------------------

/// Paints a dictionary index on a layer, or clears the layer there (none). A tile on an unpainted cell paints the
/// cell with default attributes; painting outside every chunk adds one.
pub fn paint(map: &mut Json, layer: usize, cell: Cell, tile: Option<usize>) -> Outcome<()> {
   map_layers::check_layer(map, layer)?;
   let layer_count = map_layers::count(map);
   let chunk = match tile {
      Some(_) => Some(chunk_or_new(map, cell)?),
      None => find_chunk(map, cell),
   };

   if let Some(chunk) = chunk {
      put_tile(
         &mut map.list_or_new(CHUNKS)[chunk],
         layer,
         layer_count,
         cell,
         tile,
      );
   }

   Ok(())
}

/// Unpaints a cell: its attributes and every layer's tile go, so the border shows.
pub fn erase(map: &mut Json, cell: Cell) {
   let Some(found) = find_chunk(map, cell) else {
      return;
   };
   let chunk = &mut map.list_or_new(CHUNKS)[found];
   set_entry(chunk.list_or_new("cells"), cell, Json::Null);

   for grid in chunk
      .list_mut("layers")
      .into_iter()
      .flatten()
      .filter_map(Json::as_array_mut)
   {
      set_entry(grid, cell, Json::Null);
   }
}

/// Changes one attribute of a painted cell; unpainted cells stay as they are.
pub fn set_attribute(map: &mut Json, cell: Cell, field: AttributeField, value: i64) -> Outcome<()> {
   if let Some(found) = find_chunk(map, cell) {
      change_attribute(&mut map.list_or_new(CHUNKS)[found], cell, field, value)?;
   }

   Ok(())
}

fn change_attribute(chunk: &mut Json, cell: Cell, field: AttributeField, value: i64) -> Outcome<()> {
   if let Some(old) = attribute_in(chunk, cell) {
      set_entry(chunk.list_or_new("cells"), cell, field.with(old, value)?.into());
   }

   Ok(())
}

fn put_tile(chunk: &mut Json, layer: usize, layer_count: usize, cell: Cell, tile: Option<usize>) {
   if tile.is_some() && attribute_in(chunk, cell).is_none() {
      set_entry(chunk.list_or_new("cells"), cell, DEFAULT_CELL.into());
   }

   set_entry(grid_mut(chunk, layer, layer_count), cell, tile.into());
}

// -- filling ---------------------------------------------------------------------------------------------------------

/// Fills the area of cells that show the same thing on a layer as the start does, inside existing chunks. Painted and
/// unpainted cells are kept apart. Gives how many cells the area has.
pub fn fill(
   map: &mut Json,
   layer: usize,
   start: Cell,
   pattern: impl Fn(Cell) -> Option<usize>,
   single: bool,
) -> Outcome<usize> {
   map_layers::check_layer(map, layer)?;
   let layer_count = map_layers::count(map);
   let key = |chunk: &Json, cell: Cell| (attribute_in(chunk, cell).is_none(), tile_in(chunk, layer, cell));

   // One metatile over an area already showing it changes nothing.
   let shows_already =
      find_chunk(map, start).is_some_and(|i| key(&chunks(map)[i], start) == (false, pattern(start)));

   if single && shows_already {
      return Ok(0);
   }

   flood(map, start, key, |chunk, cell| {
      if let Some(tile) = pattern(cell) {
         put_tile(chunk, layer, layer_count, cell, Some(tile));
      }

      Ok(())
   })
}

/// Fills one attribute over the painted cells around the start that have the same value of it.
pub fn fill_attribute(map: &mut Json, start: Cell, field: AttributeField, value: i64) -> Outcome<()> {
   if get_attribute(map, start).is_none_or(|old| field.get(old) == value) {
      return Ok(());
   }

   flood(
      map,
      start,
      |chunk, cell| attribute_in(chunk, cell).map(|found| field.get(found)),
      |chunk, cell| change_attribute(chunk, cell, field, value),
   )
   .map(|_| ())
}

/// Visits the cells connected to the start whose key equals the start's, and counts them.
fn flood<K: PartialEq>(
   map: &mut Json,
   start: Cell,
   key: impl Fn(&Json, Cell) -> K,
   mut change: impl FnMut(&mut Json, Cell) -> Outcome<()>,
) -> Outcome<usize> {
   let known = chunk_index(map);
   let chunks = map.list_or_new(CHUNKS);
   let Some(&first) = known.get(&chunk_of(start)) else {
      return Ok(0);
   };

   let wanted = key(&chunks[first], start);
   let mut seen = HashSet::from([start]);
   let mut pending = vec![start];
   let mut changed = 0;

   while changed < FILL_LIMIT {
      let Some(cell) = pending.pop() else {
         break;
      };
      let Some(&found) = known.get(&chunk_of(cell)) else {
         continue;
      };

      if key(&chunks[found], cell) != wanted {
         continue;
      }

      change(&mut chunks[found], cell)?;
      changed += 1;

      for (x, y) in NEIGHBOURS {
         let next = Cell::new(cell.x + x, cell.y + y);

         if seen.insert(next) {
            pending.push(next);
         }
      }
   }

   Ok(changed)
}

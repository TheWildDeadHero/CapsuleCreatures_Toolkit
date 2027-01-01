//! Pictures of doors, alone and on a map.

use crate::compilers::assets::door::{CompiledDoor, DoorShow};
use crate::compilers::colors::{Color5, Rgb};
use crate::compilers::compiled_map::OverrideLook;
use crate::compilers::pixel_image::PixelImage;
use crate::compilers::tile::Tile;
use crate::compilers::tileset::Palette;
use crate::compilers::{CompiledMap, compiled_map::ENTRY_BANK_SHIFT, compiled_map::ENTRY_TILE_MASK};
use crate::drawing::{CellLooks, METATILE, MapLook, draw_entries, render_with};
use crate::error::Outcome;
use crate::json::Json;
use crate::worlds::format::{Cell, CellArea, METATILE_TILES};
use crate::worlds::{World, door_bindings};

/// Banks of the grays a door is shown in without a map.
const GRAY_BANKS: usize = 16;

/// Channel steps between them.
const GRAY_STEP: usize = 2;

/// Cells of the map shown around a door.
pub const MARGIN: i32 = 1;

/// The map entries of a cell's layers.
type CellEntries = Vec<[u16; METATILE_TILES]>;

/// The palettes a door is shown with when there is no map: grays.
pub fn gray_palettes() -> Vec<Palette> {
   let gray = |color: usize| Color5([(GRAY_STEP * (color + 1)) as u8; 3]);
   vec![std::array::from_fn(gray); GRAY_BANKS]
}

/// The number of a step's frame; nothing for the closed door.
pub fn frame_number(frame: &Json) -> Option<i64> {
   frame.as_integer()
}

/// What a frame draws in each cell; nothing for the closed door, which is the map itself.
fn frame_cells(door: &CompiledDoor, frame: Option<i64>) -> Option<Vec<CellEntries>> {
   let frame = usize::try_from(frame?)
      .ok()
      .filter(|&frame| frame < door.frame_count)?;
   let per_cell = door.layers * METATILE_TILES;
   let count = door.width * door.height;
   let first = if door.entry_frames > 1 {
      frame * count * per_cell
   } else {
      0
   };
   let cells = door.entries.get(first..)?.chunks_exact(per_cell).take(count);
   Some(cells.map(|cell| cell.as_chunks().0.to_vec()).collect())
}

/// The map's tiles with those of a frame loaded over them.
fn with_frame(tiles: &[Tile], door: &CompiledDoor, frame: Option<i64>) -> Vec<Tile> {
   let mut tiles = tiles.to_vec();
   let frame = frame.and_then(|frame| usize::try_from(frame).ok());

   if let Some(frame) = frame.filter(|&frame| door.show == DoorShow::Tiles && frame < door.frame_count) {
      let own = &door.tiles[frame * door.frame_tiles..][..door.frame_tiles];
      let end = door.load_at + own.len();
      tiles.resize(tiles.len().max(end), Tile::BLANK);
      tiles[door.load_at..end].copy_from_slice(own);
   }

   tiles
}

/// A frame of a door by itself, see-through where it draws nothing.
pub fn alone(
   door: &CompiledDoor,
   frame: Option<i64>,
   palettes: &[Palette],
   backdrop: Option<Rgb>,
) -> PixelImage {
   let mut image = PixelImage::new(door.width * METATILE, door.height * METATILE);

   if let Some(backdrop) = backdrop {
      image.fill(backdrop);
   }

   let tiles = with_frame(&[], door, frame);

   for (i, cell) in frame_cells(door, frame).into_iter().flatten().enumerate() {
      let corner = (i % door.width * METATILE, i / door.width * METATILE);

      for entries in cell {
         draw_entries(&mut image, corner, &tiles, palettes, &entries);
      }
   }

   image
}

/// A frame of a door on a map: its bottom left cell stands on the anchor.
pub fn on_map(
   world: &World,
   map_name: &str,
   anchor: Cell,
   door: &CompiledDoor,
   frame: Option<i64>,
   margin: i32,
) -> Outcome<PixelImage> {
   let map = world.compiled_map(map_name)?;
   let (w, h) = (door.width as i32, door.height as i32);
   let corner = Cell {
      x: anchor.x,
      y: anchor.y - (h - 1),
   };
   let mut looks = CellLooks::new();

   for (i, cell) in frame_cells(door, frame).into_iter().flatten().enumerate() {
      let place = Cell {
         x: corner.x + i as i32 % w,
         y: corner.y + i as i32 / w,
      };

      for (layer, entries) in cell.into_iter().take(map.layers.len()).enumerate() {
         let entries = entries.map(i64::from).to_vec();
         looks.insert((place, layer), OverrideLook::Entries(entries));
      }
   }

   let shown = CompiledMap {
      tiles: with_frame(&map.tiles, door, frame),
      ..(*map).clone()
   };
   let area = CellArea::new(
      corner.x - margin,
      corner.y - margin,
      w + 2 * margin,
      h + 2 * margin,
   );
   let look = MapLook {
      looks: Some(&looks),
      ..MapLook::default()
   };
   Ok(render_with(&shown, area, &look))
}

/// The first cell of a map a door is bound to.
pub fn bound_cell(world: &World, map_name: &str, door: &str) -> Outcome<Option<Cell>> {
   let cells = door_bindings::cells(world, map_name, Some(door))?;
   Ok(cells.first().map(|found| found.cell))
}

/// A map entry for people: "tile 5 bank 1 h".
pub fn entry_fields(entry: u16) -> String {
   let mut text = format!(
      "tile {} bank {}",
      entry & ENTRY_TILE_MASK,
      entry >> ENTRY_BANK_SHIFT
   );

   if entry & crate::compilers::tile::FLIP_H != 0 {
      text.push_str(" h");
   }

   if entry & crate::compilers::tile::FLIP_V != 0 {
      text.push_str(" v");
   }

   text
}

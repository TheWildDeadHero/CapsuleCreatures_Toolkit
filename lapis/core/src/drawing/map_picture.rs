//! Draws compiled maps the way the engine shows them.

use std::collections::HashMap;

use super::metatile_atlas::METATILE;
use crate::compilers::colors::Rgb;
use crate::compilers::compiled_map::{ENTRY_BANK_SHIFT, ENTRY_TILE_MASK, OverrideLook};
use crate::compilers::tile::{TILE_SIZE, Tile};
use crate::compilers::tileset::Palette;
use crate::compilers::{Color5, CompiledMap, PixelImage};
use crate::worlds::format::{Cell, CellArea, METATILE_TILES};

/// Tiles per side of a metatile.
const TILES_PER_SIDE: usize = METATILE / TILE_SIZE;

/// What some cells' layers show in place of the map's own metatiles, by cell and layer.
pub type CellLooks = HashMap<(Cell, usize), OverrideLook>;

/// The tint of a cell: a color and its alpha; none leaves the cell as it is.
pub type CellTint<'a> = &'a dyn Fn(Cell) -> Option<Tint>;

/// A color laid over a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
   /// The color.
   pub rgb: Rgb,
   /// How much of it shows, 0-255.
   pub alpha: u8,
}

/// What a map's picture shows; by default all of the map and nothing else.
#[derive(Default)]
pub struct MapLook<'a> {
   /// Only these tile layers.
   pub layers: Option<&'a [usize]>,
   /// Other looks of some cells.
   pub looks: Option<&'a CellLooks>,
   /// Tints over the cells.
   pub tint: Option<CellTint<'a>>,
}

/// Draws a rectangle of a map, border included.
pub fn render(map: &CompiledMap, area: CellArea) -> PixelImage {
   render_with(map, area, &MapLook::default())
}

/// Draws a rectangle of a map with another look.
pub fn render_with(map: &CompiledMap, area: CellArea, look: &MapLook) -> PixelImage {
   let mut image = PixelImage::new(area.w as usize * METATILE, area.h as usize * METATILE);
   image.fill(map.backdrop.expanded());
   let mut order = map.draw_order();
   order.retain(|layer| look.layers.is_none_or(|shown| shown.contains(layer)));

   for cell in area.cells() {
      let left = (cell.x - area.x) as usize * METATILE;
      let top = (cell.y - area.y) as usize * METATILE;

      for &layer in &order {
         let id = match look.looks.and_then(|looks| looks.get(&(cell, layer))) {
            Some(OverrideLook::Entries(entries)) => {
               let mut shown = [0; METATILE_TILES];
               shown
                  .iter_mut()
                  .zip(entries)
                  .for_each(|(to, &entry)| *to = entry as u16);
               draw_metatile(&mut image, left, top, map, &shown);
               continue;
            }
            Some(OverrideLook::Metatile(id)) => *id,
            None => map.metatile_at(layer, cell),
         };

         if let Some(entries) = map.metatiles.get(usize::from(id)) {
            draw_metatile(&mut image, left, top, map, entries);
         }
      }

      if let Some(tint) = look.tint.and_then(|tint| tint(cell)) {
         image.blend(left, top, METATILE, METATILE, tint.rgb, tint.alpha);
      }
   }

   image
}

/// Draws a metatile's four tiles, leaving pixels it does not cover as they are.
pub(super) fn draw_metatile(
   image: &mut PixelImage,
   left: usize,
   top: usize,
   map: &CompiledMap,
   entries: &[u16; METATILE_TILES],
) {
   draw_entries(image, (left, top), &map.tiles, &map.palettes, entries);
}

/// Draws a cell's four map entries with some tiles and palettes, leaving pixels they do not cover as they are.
pub fn draw_entries(
   image: &mut PixelImage,
   (left, top): (usize, usize),
   tiles: &[Tile],
   palettes: &[Palette],
   entries: &[u16; METATILE_TILES],
) {
   for (i, &entry) in entries.iter().enumerate() {
      let x = left + i % TILES_PER_SIDE * TILE_SIZE;
      let y = top + i / TILES_PER_SIDE * TILE_SIZE;
      draw_entry(image, (x, y), tiles, palettes, entry);
   }
}

/// A metatile alone, transparent where it shows nothing.
pub fn metatile_picture(map: &CompiledMap, entries: &[u16; METATILE_TILES]) -> PixelImage {
   let side = TILES_PER_SIDE * TILE_SIZE;
   let mut image = PixelImage::new(side, side);
   draw_metatile(&mut image, 0, 0, map, entries);
   image
}

fn draw_entry(
   image: &mut PixelImage,
   (left, top): (usize, usize),
   tiles: &[Tile],
   palettes: &[Palette],
   entry: u16,
) {
   // An entry may name a tile no tileset of the map places: VRAM is blank there.
   let Some(tile) = tiles.get(usize::from(entry & ENTRY_TILE_MASK)) else {
      return;
   };
   let palette = palettes.get(usize::from(entry >> ENTRY_BANK_SHIFT));

   for y in 0..TILE_SIZE {
      for x in 0..TILE_SIZE {
         let color = usize::from(tile.pixel(x, y, entry));

         if color != 0 {
            let shown = palette.map_or(Color5::MISSING, |palette| palette[color - 1]);
            image.set(left + x, top + y, shown.expanded());
         }
      }
   }
}

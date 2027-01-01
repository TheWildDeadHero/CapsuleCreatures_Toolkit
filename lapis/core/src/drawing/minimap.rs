//! A map at one pixel per cell.

use std::collections::HashMap;

use super::map_picture::draw_metatile;
use super::metatile_atlas::METATILE;
use crate::compilers::colors::{CHANNELS, Rgb};
use crate::compilers::pixel_image::{OPAQUE, RGBA_BYTES};
use crate::compilers::{CompiledMap, PixelImage};
use crate::worlds::format::METATILE_TILES;

/// Pixels of a metatile.
const METATILE_PIXELS: u32 = (METATILE * METATILE) as u32;

/// The average color of a metatile's opaque pixels, and how much of it is opaque.
fn average(map: &CompiledMap, entries: &[u16; METATILE_TILES]) -> (Rgb, u8) {
   let mut picture = PixelImage::new(METATILE, METATILE);
   draw_metatile(&mut picture, 0, 0, map, entries);
   let mut sums = [0; CHANNELS];
   let mut count = 0;

   for pixel in picture
      .rgba
      .as_chunks::<RGBA_BYTES>()
      .0
      .iter()
      .filter(|p| p[CHANNELS] != 0)
   {
      count += 1;
      sums
         .iter_mut()
         .zip(pixel)
         .for_each(|(sum, &value)| *sum += u32::from(value));
   }

   if count == 0 {
      return ([0; CHANNELS], 0);
   }

   let share = count * u32::from(OPAQUE) / METATILE_PIXELS;
   (sums.map(|sum| (sum / count) as u8), share as u8)
}

/// Draws a map's chunks at one pixel per cell: each the average colors of its layers over the backdrop.
pub fn minimap(map: &CompiledMap) -> PixelImage {
   let area = map.cell_area();
   let mut image = PixelImage::new(area.w as usize, area.h as usize);
   image.fill(map.backdrop.expanded());
   let mut known: HashMap<u16, (Rgb, u8)> = HashMap::new();
   let order = map.draw_order();

   for cell in area.cells() {
      for &layer in &order {
         let id = map.metatile_at(layer, cell);

         if let Some(entries) = map.metatiles.get(usize::from(id)) {
            let (rgb, share) = *known.entry(id).or_insert_with(|| average(map, entries));
            let (x, y) = ((cell.x - area.x) as usize, (cell.y - area.y) as usize);
            image.blend(x, y, 1, 1, rgb, share);
         }
      }
   }

   image
}

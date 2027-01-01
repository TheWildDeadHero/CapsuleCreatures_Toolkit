//! Pictures of tilesets: their sheets, and every metatile on a table.

use super::map_picture::draw_metatile;
use super::metatile_atlas::METATILE;
use crate::compilers::colors::Color5;
use crate::compilers::quantizer::MAX_COLORS;
use crate::compilers::tileset::{Palette, Sheet, Tileset};
use crate::compilers::{CompiledMap, PixelImage};

/// Pixels between the metatiles of a table and around it.
const GAP: usize = 1;

/// What shows through the gaps and empty parts of a table.
const TABLE_COLOR: [u8; 3] = [40, 40, 48];

/// How much lighter each index of a bank without colors is drawn, of a channel's 31 steps.
const GRAY_STEP: u8 = 2;

/// Draws every metatile of a compiled map in rows.
pub fn metatile_table(map: &CompiledMap, columns: usize) -> PixelImage {
   let columns = columns.max(1);
   let step = METATILE + GAP;
   let rows = map.metatiles.len().div_ceil(columns);
   let mut image = PixelImage::new(columns * step + GAP, rows * step + GAP);
   image.fill(TABLE_COLOR);

   for (i, entries) in map.metatiles.iter().enumerate() {
      let (x, y) = (GAP + i % columns * step, GAP + i / columns * step);
      draw_metatile(&mut image, x, y, map, entries);
   }

   image
}

/// The colors a sheet is shown in: its palette's, or for a fixed tileset's indexed sheet one of its banks' (a VRAM
/// bank number; none: its first). A bank the tileset does not list is shown in grays, so the indices still show.
pub fn sheet_colors(tileset: &Tileset, sheet: &Sheet, bank: Option<usize>) -> Palette {
   if let Some(palette) = tileset.palettes.get(&sheet.group) {
      return *palette;
   }

   let first = tileset.place.as_ref().map_or(0, |place| place.palette);
   let listed = bank.unwrap_or(first).checked_sub(first);

   if let Some(colors) = listed.and_then(|bank| tileset.bank_colors.get(bank)) {
      return *colors;
   }

   let mut grays: Palette = [Color5::default(); MAX_COLORS];
   grays
      .iter_mut()
      .zip(1..)
      .for_each(|(color, index)| *color = Color5([GRAY_STEP * index; 3]));
   grays
}

/// Draws a sheet in its colors, or in one of a fixed tileset's banks.
pub fn sheet_picture(tileset: &Tileset, sheet: &Sheet, bank: Option<usize>) -> PixelImage {
   let colors = sheet_colors(tileset, sheet, bank);
   let mut image = PixelImage::new(sheet.image.w, sheet.image.h);

   for (at, &index) in sheet.image.indices.iter().enumerate() {
      if index != 0 {
         let color = colors[usize::from(index) - 1].expanded();
         image.set(at % sheet.image.w, at / sheet.image.w, color);
      }
   }

   image
}

//! Pictures of screen graphics.

use super::graphics::{self, BANK_SIZE, BANKS, GraphicKind, gray_ramp, sheet_columns};
use crate::assets::{AssetFiles, manifest};
use crate::compilers::assets::screen::{BitsPerPixel, CompiledTilemap, CompiledTiles};
use crate::compilers::colors::Color5;
use crate::compilers::compiled_map::{ENTRY_BANK_SHIFT, ENTRY_TILE_MASK};
use crate::compilers::pixel_image::PixelImage;
use crate::compilers::tile::{TILE_SIZE, Tile};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Pixels per side of a color's square.
pub const SWATCH: usize = 12;

/// The colors of a palette asset; grays when there is no such palette or it does not compile.
pub fn palette_colors(data: &Json, key: Option<&str>, files: &AssetFiles) -> Vec<Color5> {
   let palette = key
      .and_then(|key| manifest::find(data, key))
      .filter(|asset| GraphicKind::of(asset) == Some(GraphicKind::Palette))
      .and_then(|asset| graphics::compiled(data, asset, files).ok())
      .and_then(|compiled| compiled.palettes.into_iter().next());

   match palette {
      Some(palette) => palette.colors,
      None => gray_ramp(1)
         .iter()
         .filter_map(|gray| graphics::color_of(&gray.as_str().into()).ok())
         .collect(),
   }
}

/// A color of a palette, or the one that marks a missing one.
pub fn color_at(colors: &[Color5], index: i64) -> Color5 {
   let color = usize::try_from(index).ok().and_then(|index| colors.get(index));
   color.copied().unwrap_or(Color5::MISSING)
}

/// How a tile's pixels get their colors.
#[derive(Clone, Copy, Debug)]
pub struct Inks<'a> {
   /// The palette.
   pub colors: &'a [Color5],
   /// Its bank, for tiles of 16 colors.
   pub bank: i64,
   /// Bits of a pixel.
   pub depth: BitsPerPixel,
}

/// Draws a tile where it fits in the image; pixels of color 0 stay as they are.
pub fn draw_tile(image: &mut PixelImage, left: usize, top: usize, tile: &Tile, inks: Inks, flips: u16) {
   let first = match inks.depth {
      BitsPerPixel::Eight => 0,
      BitsPerPixel::Four => inks.bank * BANK_SIZE as i64,
   };

   for y in 0..TILE_SIZE.min(image.h.saturating_sub(top)) {
      for x in 0..TILE_SIZE.min(image.w.saturating_sub(left)) {
         let color = tile.pixel(x, y, flips);

         if color != 0 {
            let shown = color_at(inks.colors, first + i64::from(color));
            image.set(left + x, top + y, shown.expanded());
         }
      }
   }
}

/// Where the tiles of an asset cut in blocks are shown: how many tiles are in a row, and each tile's column and row.
/// Nothing for tiles without blocks.
pub fn block_places(asset: &Json, count: usize) -> Option<(usize, Vec<(usize, usize)>)> {
   let [across, down] = asset.entries("block") else {
      return None;
   };
   let positive = |value: &Json| usize::try_from(value.as_integer()?).ok().filter(|&n| n > 0);
   let (w, h) = (positive(across)?, positive(down)?);
   let columns = usize::try_from(asset.integer("width")?).ok()? / TILE_SIZE;
   let per_row = (columns / w).max(1);
   let place = |tile: usize| {
      let (block, tile) = (tile / (w * h), tile % (w * h));
      (block % per_row * w + tile % w, block / per_row * h + tile / w)
   };
   Some((columns, (0..count).map(place).collect()))
}

/// A picture of tiles, in reading order or at given places.
pub fn draw_tiles(
   tiles: &CompiledTiles,
   colors: &[Color5],
   bank: i64,
   columns: usize,
   places: Option<&[(usize, usize)]>,
) -> PixelImage {
   let columns = columns.max(1);
   let in_order: Vec<(usize, usize)>;
   let places = match places {
      Some(places) => places,
      None => {
         in_order = (0..tiles.tiles.len())
            .map(|i| (i % columns, i / columns))
            .collect();
         &in_order
      }
   };
   let rows = places.iter().map(|&(_, row)| row).max().unwrap_or(0) + 1;
   let mut image = PixelImage::new(columns * TILE_SIZE, rows * TILE_SIZE);
   let inks = Inks {
      colors,
      bank,
      depth: tiles.depth,
   };

   for (tile, &(column, row)) in tiles.tiles.iter().zip(places) {
      draw_tile(&mut image, column * TILE_SIZE, row * TILE_SIZE, tile, inks, 0);
   }

   image
}

/// A picture of a map with the tiles it is shown with, the first of which has a number.
pub fn draw_tilemap(
   map: &CompiledTilemap,
   tiles: Option<&CompiledTiles>,
   colors: &[Color5],
   first_tile: i64,
) -> PixelImage {
   let columns = map.columns.max(1);
   let rows = map.cells.len().div_ceil(columns).max(1);
   let mut image = PixelImage::new(columns * TILE_SIZE, rows * TILE_SIZE);
   let Some(tiles) = tiles else {
      return image;
   };

   for (i, &cell) in map.cells.iter().enumerate() {
      let (number, bank, flips) = if map.is_affine {
         (cell, 0, 0)
      } else {
         (cell & ENTRY_TILE_MASK, cell >> ENTRY_BANK_SHIFT, cell)
      };
      let at = usize::try_from(i64::from(number) - first_tile);
      let inks = Inks {
         colors,
         bank: bank.into(),
         depth: if map.is_affine {
            BitsPerPixel::Eight
         } else {
            tiles.depth
         },
      };

      if let Some(tile) = at.ok().and_then(|at| tiles.tiles.get(at)) {
         let (left, top) = (i % columns * TILE_SIZE, i / columns * TILE_SIZE);
         draw_tile(&mut image, left, top, tile, inks, flips);
      }
   }

   image
}

/// Squares of a palette's colors, a bank per row.
pub fn draw_palette(colors: &[Color5], swatch: usize) -> PixelImage {
   let rows = colors.len().div_ceil(BANKS).max(1);
   let mut image = PixelImage::new(BANKS * swatch, rows * swatch);

   for (i, color) in colors.iter().enumerate() {
      let (left, top) = (i % BANKS * swatch, i / BANKS * swatch);

      for pixel in 0..swatch * swatch {
         image.set(left + pixel % swatch, top + pixel / swatch, color.expanded());
      }
   }

   image
}

/// What a picture of an asset is drawn with.
#[derive(Clone, Copy, Debug, Default)]
pub struct PreviewOptions<'a> {
   /// The palette's key; grays without one.
   pub palette: Option<&'a str>,
   /// The bank tiles are shown in.
   pub bank: i64,
   /// The key of the tiles of a map.
   pub tiles: Option<&'a str>,
   /// The number of the first of them.
   pub first_tile: i64,
}

/// A picture of an asset.
pub fn preview(data: &Json, key: &str, options: PreviewOptions, files: &AssetFiles) -> Outcome<PixelImage> {
   let asset = manifest::get(data, key)?;
   let compiled = graphics::compiled(data, asset, files)?;
   let colors = palette_colors(data, options.palette, files);

   if let Some(palette) = compiled.palettes.first() {
      return Ok(draw_palette(&palette.colors, SWATCH));
   }

   if let Some(tiles) = compiled.tiles.first() {
      return Ok(match block_places(asset, tiles.tiles.len()) {
         Some((columns, places)) => draw_tiles(tiles, &colors, options.bank, columns, Some(&places)),
         None => draw_tiles(
            tiles,
            &colors,
            options.bank,
            sheet_columns(asset, tiles.columns),
            None,
         ),
      });
   }

   let Some(map) = compiled.tilemaps.first() else {
      refuse!("not a screen graphics asset");
   };
   let tiles = options
      .tiles
      .and_then(|tiles| manifest::find(data, tiles))
      .filter(|asset| GraphicKind::of(asset) == Some(GraphicKind::Tiles))
      .map(|asset| graphics::compiled(data, asset, files))
      .transpose()?;
   let tiles = tiles.as_ref().and_then(|compiled| compiled.tiles.first());
   Ok(draw_tilemap(map, tiles, &colors, options.first_tile))
}

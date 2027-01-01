//! Palette pictures as screen graphics, and tiles as palette pictures.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use super::drawing::{color_at, palette_colors};
use super::graphics::{
   self, BANK_SIZE, GraphicKind, MAX_TILE, ROW_CELLS, bare_name, make_entry, sheet_columns,
};
use crate::assets::{AssetFiles, manifest, palette_png};
use crate::compilers::assets::screen::{BitsPerPixel, MAX_SCREEN_COLORS};
use crate::compilers::colors::{CHANNELS, hex_text};
use crate::compilers::pixel_image::IndexedImage;
use crate::compilers::tile::{TILE_SIZE, Tile};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The folder beside a manifest that imported tiles are written to.
const DATA_FOLDER: &str = "screen";

/// The name of an import whose own name has no letter to use.
const PLAIN_NAME: &str = "graphics";

/// Most map blocks a layer has across.
const WIDE_BLOCKS: usize = 2;

/// Cells per side of a map block.
const BLOCK_CELLS: usize = ROW_CELLS as usize;

/// What an import makes of a picture.
#[derive(Clone, Copy, Debug)]
pub struct ImportOptions {
   /// Bits of a pixel.
   pub depth: BitsPerPixel,
   /// Whether it makes a tilemap that shows the picture.
   pub makes_map: bool,
   /// Whether it makes a palette.
   pub makes_palette: bool,
   /// Whether equal tiles are stored once.
   pub shares_tiles: bool,
   /// Whether flipped tiles count as equal.
   pub shares_flipped: bool,
}

impl Default for ImportOptions {
   fn default() -> Self {
      Self {
         depth: BitsPerPixel::Four,
         makes_map: true,
         makes_palette: true,
         shares_tiles: true,
         shares_flipped: true,
      }
   }
}

/// Cuts a picture in tiles; gives them and the entry of each place, in reading order.
pub fn cut_image(image: &IndexedImage, options: ImportOptions) -> Outcome<(Vec<Tile>, Vec<u16>)> {
   let (w, h) = (image.w, image.h);

   if !w.is_multiple_of(TILE_SIZE) || !h.is_multiple_of(TILE_SIZE) || w == 0 || h == 0 {
      refuse!("{w} x {h}: an image of tiles is a multiple of 8 pixels each way");
   }

   let columns = w / TILE_SIZE;
   let mut tiles = Vec::new();
   let mut known: HashMap<Tile, usize> = HashMap::new();
   let mut entries = Vec::new();

   for (place, mut tile) in image.tiles().into_iter().enumerate() {
      let mut bank = 0;

      if options.depth == BitsPerPixel::Four {
         bank = bank_of(&tile, place % columns, place / columns)?;
         tile.0 = tile.0.map(|color| color % BANK_SIZE as u8);
      }

      let ways = if options.shares_flipped { 4 } else { 1 };
      let shared = options.shares_tiles.then(|| {
         let turned = tile.orientations().into_iter().take(ways);
         turned
            .filter_map(|(flips, tile)| Some((*known.get(&tile)?, flips)))
            .next()
      });
      let (number, flips) = match shared.flatten() {
         Some(found) => found,
         None => {
            if tiles.len() as i64 > MAX_TILE {
               refuse!("more than {} tiles", MAX_TILE + 1);
            }

            known.entry(tile).or_insert(tiles.len());
            tiles.push(tile);
            (tiles.len() - 1, 0)
         }
      };
      entries.push(make_entry(number as i64, bank, flips)?);
   }

   Ok((tiles, entries))
}

/// The one bank a tile's colors are of.
fn bank_of(tile: &Tile, column: usize, row: usize) -> Outcome<i64> {
   let colored = tile
      .0
      .iter()
      .map(|&color| usize::from(color))
      .filter(|color| color % BANK_SIZE != 0);
   let banks: BTreeSet<usize> = colored.map(|color| color / BANK_SIZE).collect();

   if banks.len() > 1 {
      let banks = Vec::from_iter(banks);
      refuse!("tile {column},{row} mixes palette banks {banks:?}; a 4bpp tile uses one bank of 16");
   }

   Ok(banks.first().map_or(0, |&bank| bank as i64))
}

/// Entries in reading order as a layer's map stores them: in blocks of 32 x 32 cells, filled up with tile 0.
pub fn block_order(entries: &[u16], columns: usize, rows: usize) -> Outcome<Vec<u16>> {
   let most = WIDE_BLOCKS * BLOCK_CELLS;

   if columns > most {
      refuse!("{columns} tiles across: a layer's map is at most {most} cells wide");
   }

   let at = |column: usize, row: usize| {
      let is_inside = column < columns && row < rows;

      if is_inside {
         entries[row * columns + column]
      } else {
         0
      }
   };
   let mut stored = Vec::new();

   if columns <= BLOCK_CELLS {
      for row in 0..rows {
         stored.extend((0..BLOCK_CELLS).map(|column| at(column, row)));
      }

      return Ok(stored);
   }

   for top in (0..rows).step_by(BLOCK_CELLS) {
      for left in [0, BLOCK_CELLS] {
         for row in top..top + BLOCK_CELLS {
            stored.extend((left..left + BLOCK_CELLS).map(|column| at(column, row)));
         }
      }
   }

   Ok(stored)
}

/// A name as a file name: small letters, digits and "_".
fn file_name(name: &str) -> String {
   let mut slug = String::new();

   for letter in name.to_lowercase().chars() {
      if letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_' {
         slug.push(letter);
      } else if !slug.ends_with('\0') {
         // A run of other letters is one "_", also beside those of the name.
         slug.push('\0');
      }
   }

   let slug = slug.replace('\0', "_");
   let slug = slug.trim_matches('_');
   (if slug.is_empty() { PLAIN_NAME } else { slug }).to_string()
}

/// Makes tiles, a tilemap and a palette of a palette picture; the tiles go in a file beside the manifest. Gives the
/// keys of the new assets.
pub fn import_png(
   data: &mut Json,
   name: &str,
   picture: &Path,
   options: ImportOptions,
   files: &AssetFiles,
) -> Outcome<Vec<String>> {
   let image = palette_png::read(picture)?;
   let options = ImportOptions {
      shares_tiles: options.shares_tiles && options.makes_map,
      ..options
   };
   let (tiles, entries) = cut_image(&image, options)?;
   let name = bare_name(name);
   let path = format!("{DATA_FOLDER}/{}.{}bpp", file_name(name), options.depth.bits());
   let wanted = [
      (GraphicKind::Tiles, true),
      (GraphicKind::Tilemap, options.makes_map),
      (GraphicKind::Palette, options.makes_palette),
   ];

   for (kind, _) in wanted.iter().filter(|(_, is_made)| *is_made) {
      manifest::check_new_key(data, Some(&kind.key(name).into()), None)?;
   }

   let bytes: Vec<u8> = tiles.iter().flat_map(|tile| options.depth.pack(tile)).collect();
   palette_png::write_file(&files.folder.join(&path), &bytes)?;
   let (columns, rows) = (image.w / TILE_SIZE, image.h / TILE_SIZE);
   let mut asset = Json::object([
      ("key", GraphicKind::Tiles.key(name).into()),
      ("kind", GraphicKind::Tiles.word().into()),
      ("data", path.into()),
      ("bpp", options.depth.bits().into()),
   ]);

   if !options.makes_map {
      asset.set("columns", columns);
   }

   let mut added = vec![graphics::add(data, asset, files)?];

   if options.makes_map {
      let cells = block_order(&entries, columns, rows)?;
      let asset = Json::object([
         ("key", GraphicKind::Tilemap.key(name).into()),
         ("kind", GraphicKind::Tilemap.word().into()),
         ("cells", Json::array(cells.iter().map(|&cell| i64::from(cell)))),
      ]);
      added.push(graphics::add(data, asset, files)?);
   }

   if options.makes_palette {
      let asset = Json::object([
         ("key", GraphicKind::Palette.key(name).into()),
         ("kind", GraphicKind::Palette.word().into()),
         ("colors", Json::array(picture_colors(picture, &image)?)),
      ]);
      added.push(graphics::add(data, asset, files)?);
   }

   Ok(added)
}

/// The colors a picture uses, filled up to whole banks with black.
fn picture_colors(picture: &Path, image: &IndexedImage) -> Outcome<Vec<String>> {
   let palette = palette_png::read_palette(picture)?;
   let used = image
      .indices
      .iter()
      .max()
      .map_or(1, |&highest| usize::from(highest) + 1);
   let count = used.next_multiple_of(BANK_SIZE).min(MAX_SCREEN_COLORS);
   let own = palette.colors.as_chunks::<CHANNELS>().0.iter().copied();
   let filled = own.chain(std::iter::repeat([0; CHANNELS]));
   Ok(filled.take(count).map(hex_text).collect())
}

/// Writes tiles as a palette picture.
pub fn export_png(
   data: &Json,
   key: &str,
   path: &Path,
   palette: Option<&str>,
   bank: i64,
   files: &AssetFiles,
) -> Outcome<()> {
   let asset = manifest::get(data, key)?;

   if GraphicKind::of(asset) != Some(GraphicKind::Tiles) {
      refuse!("{key} is not tiles");
   }

   let compiled = graphics::compiled(data, asset, files)?;
   let Some(tiles) = compiled.tiles.first() else {
      refuse!("{key} is not tiles");
   };
   let columns = sheet_columns(asset, tiles.columns);
   let rows = tiles.tiles.len().div_ceil(columns).max(1);
   let mut image = IndexedImage::new(columns * TILE_SIZE, rows * TILE_SIZE);
   let first = match tiles.depth {
      BitsPerPixel::Eight => 0,
      BitsPerPixel::Four => bank.saturating_mul(BANK_SIZE as i64),
   };

   for (i, tile) in tiles.tiles.iter().enumerate() {
      let corner = (i / columns * image.w * TILE_SIZE) + i % columns * TILE_SIZE;

      for (pixel, &color) in tile.0.iter().enumerate() {
         let at = corner + pixel / TILE_SIZE * image.w + pixel % TILE_SIZE;
         image.indices[at] = match u8::try_from(first.saturating_add(i64::from(color))) {
            Ok(index) => index,
            Err(_) => refuse!("byte must be in range(0, 256)"),
         };
      }
   }

   let colors = palette_colors(data, palette, files);
   let highest = image.indices.iter().max().copied().unwrap_or(0);
   let count = colors.len().max(usize::from(highest) + 1);
   let palette = palette_png::PaletteChunks {
      colors: (0..count)
         .flat_map(|index| color_at(&colors, index as i64).expanded())
         .collect(),
      opacity: None,
   };
   palette_png::write_file(path, &palette_png::encode(&image, &palette)?)
}

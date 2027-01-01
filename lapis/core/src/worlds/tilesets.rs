//! Editing a tileset: its sheets and metatiles. Functions that change a tileset belong inside its document's edit();
//! the ones that take the document also hold or copy an image, and belong inside its step().

use std::fs;
use std::path::Path;

use super::format::METATILE_TILES;
use crate::compilers::colors::parse_rgb;
use crate::compilers::font_compiler::system_message;
use crate::compilers::tile::TILE_SIZE;
use crate::compilers::tileset::Sheet;
use crate::compilers::tileset_compiler::{AUTO_PALETTE, MAX_PIXEL_4BPP};
use crate::compilers::{PixelImage, png_file};
use crate::documents::DocumentRef;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray, repr_text};
use crate::python_text;
use crate::refuse;

/// Tiles per side of a metatile.
pub const METATILE_SIDE: usize = 2;

/// The last of a metatile's slots: top-left, top-right, bottom-left, bottom-right.
pub const LAST_SLOT: usize = METATILE_TILES - 1;

/// The number added first to a name that is taken; the name without one counts as the first.
const FIRST_COPY_NUMBER: usize = 2;

/// Folder of a tileset's sheet images, beside the manifest.
const SHEET_FOLDER: &str = "sheets";

/// Base of a tile's number in a reference.
const DECIMAL: u32 = 10;

/// A mirroring axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
   /// Left and right change places.
   Horizontal,
   /// Top and bottom change places.
   Vertical,
}

/// A tile reference taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileName {
   /// The sheet.
   pub sheet: String,
   /// The tile in it, row by row.
   pub index: usize,
   /// Mirrored horizontally.
   pub is_mirrored: bool,
   /// Mirrored vertically.
   pub is_upturned: bool,
}

impl TileName {
   /// A tile as the sheet shows it.
   pub fn new(sheet: &str, index: usize) -> Self {
      Self {
         sheet: sheet.to_string(),
         index,
         is_mirrored: false,
         is_upturned: false,
      }
   }

   /// Reads "sheet:index" with its flip letters, in either order.
   pub fn parse(text: &str) -> Option<Self> {
      let (sheet, rest) = text.split_once(':')?;
      let digits = rest.trim_end_matches(['h', 'v']);
      let flips = &rest[digits.len()..];
      let index = python_text::whole_number(digits, DECIMAL)?;

      Some(Self {
         sheet: sheet.to_string(),
         index: usize::try_from(index).ok()?,
         is_mirrored: flips.contains('h'),
         is_upturned: flips.contains('v'),
      })
   }

   /// The reference as a manifest writes it.
   pub fn text(&self) -> String {
      let h = if self.is_mirrored { "h" } else { "" };
      let v = if self.is_upturned { "v" } else { "" };
      format!("{}:{}{h}{v}", self.sheet, self.index)
   }

   fn flip(&mut self, axis: Axis) {
      match axis {
         Axis::Horizontal => self.is_mirrored = !self.is_mirrored,
         Axis::Vertical => self.is_upturned = !self.is_upturned,
      }
   }
}

// -- lists -----------------------------------------------------------------------------------------------------------

/// The names in one of a tileset's lists ("sheets", "metatiles").
pub fn names<'a>(tileset: &'a Json, kind: &str) -> Vec<&'a str> {
   let items = tileset.entries(kind).iter();
   items.filter_map(|item| item.text("name")).collect()
}

/// A sheet by its name.
pub fn sheet<'a>(tileset: &'a Json, name: &str) -> Outcome<&'a Json> {
   named(tileset, "sheets", name).ok_or_else(|| missing("sheet", name))
}

/// A metatile by its name.
pub fn metatile<'a>(tileset: &'a Json, name: &str) -> Outcome<&'a Json> {
   named(tileset, "metatiles", name).ok_or_else(|| missing("metatile", name))
}

fn named<'a>(tileset: &'a Json, kind: &str, name: &str) -> Option<&'a Json> {
   tileset
      .entries(kind)
      .iter()
      .find(|item| item.text("name") == Some(name))
}

fn missing(kind: &str, name: &str) -> StudioError {
   StudioError::new(format!("no {kind} {}", repr_text(name)))
}

pub(super) fn metatile_mut<'a>(tileset: &'a mut Json, name: &str) -> Outcome<&'a mut Json> {
   let found = tileset
      .list_mut("metatiles")
      .into_iter()
      .flatten()
      .find(|item| item.text("name") == Some(name));
   found.ok_or_else(|| missing("metatile", name))
}

/// A name that is not taken: the wanted one, or it with a number.
pub fn unique_name<T: AsRef<str>>(taken: &[T], wanted: &str) -> String {
   let is_free = |name: &String| !taken.iter().any(|known| known.as_ref() == name);
   let numbered = (FIRST_COPY_NUMBER..).map(|number| format!("{wanted}_{number}"));
   let mut names = std::iter::once(wanted.to_string()).chain(numbered);
   names.find(is_free).expect("some number is free")
}

// -- sheets ----------------------------------------------------------------------------------------------------------

/// Adds an image sheet and gives the name it got. The image waits for the tileset's save, which writes it to
/// sheets/NAME.png beside the manifest.
pub fn add_image_sheet(document: &DocumentRef, name: &str, image: PixelImage) -> Outcome<String> {
   check_sheet_size(image.w, image.h)?;
   let (name, path) = place_for_sheet(document, name);
   document.images().add(&path, image);
   document.edit("Import sheet", |tileset| {
      tileset.list_or_new("sheets").push(Json::object([
         ("name", name.as_str().into()),
         ("palette", AUTO_PALETTE.into()),
         ("image", path.as_str().into()),
      ]));
      Ok(())
   })?;
   Ok(name)
}

/// Adds an indexed sheet, a palette PNG whose pixels are the palette indices, and gives the name it got. The file is
/// copied beside the tileset at once, as it is.
pub fn add_indexed_sheet(document: &DocumentRef, name: &str, source: &Path) -> Outcome<String> {
   read_file(source)?;
   let image = png_file::read_indices(source)?;
   check_sheet_size(image.w, image.h)?;
   let highest = image.indices.iter().copied().max().unwrap_or(0);

   if highest > MAX_PIXEL_4BPP {
      refuse!("the image uses palette index {highest}; 4bpp tiles use 0-{MAX_PIXEL_4BPP}");
   }

   let (name, path) = place_for_sheet(document, name);
   copy_sheet(source, &document.folder().join(&path))?;
   document.edit("Import indexed sheet", |tileset| {
      tileset.list_or_new("sheets").push(Json::object([
         ("name", name.as_str().into()),
         ("image", path.as_str().into()),
         ("indexed", true.into()),
      ]));
      Ok(())
   })?;
   Ok(name)
}

fn read_file(path: &Path) -> Outcome<Vec<u8>> {
   fs::read(path).map_err(|e| StudioError::new(system_message(&e, path)))
}

/// Copies a sheet image as it is, palette and all.
pub(super) fn copy_sheet(source: &Path, file: &Path) -> Outcome<()> {
   let system_error = |e: std::io::Error, path: &Path| StudioError::new(system_message(&e, path));
   let bytes = read_file(source)?;

   if let Some(folder) = file.parent() {
      fs::create_dir_all(folder).map_err(|e| system_error(e, folder))?;
   }

   fs::write(file, bytes).map_err(|e| system_error(e, file))
}

fn check_sheet_size(w: usize, h: usize) -> Outcome<()> {
   if w == 0 || h == 0 || !w.is_multiple_of(TILE_SIZE) || !h.is_multiple_of(TILE_SIZE) {
      refuse!("sheet images are multiples of 8 pixels, this one is {w}x{h}");
   }

   Ok(())
}

/// A free sheet name and a free path for its image.
fn place_for_sheet(document: &DocumentRef, wanted: &str) -> (String, String) {
   let tileset = document.data();
   let name = unique_name(&names(&tileset, "sheets"), wanted);
   let used = crate::documents::image_paths(&tileset);
   let path = document
      .images()
      .unique_path(document.folder(), SHEET_FOLDER, &name, &used);
   (name, path)
}

/// Sets the color of an image sheet's pixels that are transparent and take no palette entry; none keeps every color.
pub fn set_transparent(tileset: &mut Json, name: &str, color: Option<&str>) -> Outcome<()> {
   let found = tileset
      .list_mut("sheets")
      .into_iter()
      .flatten()
      .find(|sheet| sheet.text("name") == Some(name));
   let sheet = found.ok_or_else(|| missing("sheet", name))?;

   if !sheet.has("image") {
      refuse!("only image sheets take a transparent color (shape sheets use palette entry 0)");
   }

   let Some(color) = color else {
      sheet.remove("transparent");
      return Ok(());
   };
   let lower = color.to_lowercase();

   if parse_rgb(&lower).is_none() {
      refuse!("a transparent color looks like #ff00ff, not {}", repr_text(color));
   }

   sheet.set("transparent", lower);
   Ok(())
}

/// A pixel's color in an image sheet's own image; none outside it or without an image.
pub fn source_color(document: &DocumentRef, name: &str, x: i32, y: i32) -> Option<String> {
   let path = sheet(&document.data(), name).ok()?.text("image")?.to_string();
   let image = document.images().get(document.folder(), &path)?;
   let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
   let [r, g, b] = image.rgb_at(x, y)?;
   Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

// -- metatiles -------------------------------------------------------------------------------------------------------

/// Adds a metatile of four tile references and gives the name it got.
pub fn add_metatile(tileset: &mut Json, name: &str, tiles: [Option<String>; METATILE_TILES]) -> String {
   let name = unique_name(&names(tileset, "metatiles"), name);
   tileset.list_or_new("metatiles").push(Json::object([
      ("name", name.as_str().into()),
      ("tiles", Json::array(tiles)),
   ]));
   name
}

/// Adds a metatile per 16 x 16 block of a sheet that shows something; a last odd row or column makes no block.
pub fn metatiles_from_sheet(tileset: &mut Json, sheet: &Sheet) -> Outcome<Vec<String>> {
   let (columns, rows) = (sheet.image.w / TILE_SIZE, sheet.image.h / TILE_SIZE);
   let mut added = Vec::new();

   for y in 0..rows / METATILE_SIDE {
      for x in 0..columns / METATILE_SIDE {
         let first = y * METATILE_SIDE * columns + x * METATILE_SIDE;
         let tiles = [first, first + 1, first + columns, first + columns + 1];
         let mut is_empty = true;

         for tile in tiles {
            is_empty &= sheet.tile(tile, &sheet.name)?.0.iter().all(|&pixel| pixel == 0);
         }

         if !is_empty {
            let tiles = tiles.map(|tile| Some(TileName::new(&sheet.name, tile).text()));
            added.push(add_metatile(tileset, &format!("{}_{x}_{y}", sheet.name), tiles));
         }
      }
   }

   Ok(added)
}

/// A metatile's tile references, made of nothing when it has none.
fn tiles_mut<'a>(tileset: &'a mut Json, name: &str) -> Outcome<&'a mut JsonArray> {
   let tiles = metatile_mut(tileset, name)?.list_or_new("tiles");
   tiles.resize(tiles.len().max(METATILE_TILES), Json::Null);
   Ok(tiles)
}

/// Rows of references to a block of a sheet, as they land in a metatile: a mirrored block also swaps its columns, an
/// upturned one its rows.
pub fn block(corner: &TileName, sheet_columns: usize, w: usize, h: usize) -> Vec<Vec<TileName>> {
   let side = 1..=METATILE_SIDE;
   let (w, h) = (w.clamp(1, *side.end()), h.clamp(1, *side.end()));
   let mut rows: Vec<Vec<TileName>> = (0..h)
      .map(|y| {
         let row = (0..w).map(|x| TileName {
            index: corner.index + y * sheet_columns + x,
            ..corner.clone()
         });
         row.collect()
      })
      .collect();

   if corner.is_mirrored {
      rows.iter_mut().for_each(|row| row.reverse());
   }

   if corner.is_upturned {
      rows.reverse();
   }

   rows
}

/// Puts rows of tiles into a metatile with the first on a slot (none clears one); parts outside are left out. Tells
/// whether something changed.
pub fn place_tiles(
   tileset: &mut Json,
   name: &str,
   slot: usize,
   rows: &[Vec<Option<TileName>>],
) -> Outcome<bool> {
   if slot > LAST_SLOT {
      refuse!("slots are 0-{LAST_SLOT}");
   }

   let tiles = tiles_mut(tileset, name)?;
   let mut is_changed = false;

   for (y, row) in (slot / METATILE_SIDE..METATILE_SIDE).zip(rows) {
      for (x, tile) in (slot % METATILE_SIDE..METATILE_SIDE).zip(row) {
         let value = Json::from(tile.as_ref().map(TileName::text));
         let place = &mut tiles[y * METATILE_SIDE + x];
         is_changed |= *place != value;
         *place = value;
      }
   }

   Ok(is_changed)
}

/// Mirrors one tile of a metatile; tells whether there is one.
pub fn flip_tile(tileset: &mut Json, name: &str, slot: usize, axis: Axis) -> Outcome<bool> {
   let place = tiles_mut(tileset, name)?.get_mut(slot);
   let Some(place) = place else {
      refuse!("slots are 0-{LAST_SLOT}");
   };
   let Some(mut tile) = place.as_text().and_then(TileName::parse) else {
      return Ok(false);
   };
   tile.flip(axis);
   *place = tile.text().into();
   Ok(true)
}

/// Renames a metatile in its tileset; [`super::World::rename_metatile`] also renames it on the maps.
pub fn rename_metatile(tileset: &mut Json, old: &str, new: &str) -> Outcome<()> {
   if new.is_empty() || new.contains('/') {
      refuse!("metatile names have no '/'");
   }

   if names(tileset, "metatiles").contains(&new) {
      refuse!("metatile {} exists", repr_text(new));
   }

   metatile_mut(tileset, old)?.set("name", new);
   Ok(())
}

/// Removes a metatile.
pub fn remove_metatile(tileset: &mut Json, name: &str) -> Outcome<()> {
   metatile(tileset, name)?;
   let items = tileset.list_or_new("metatiles");

   if let Some(position) = items.iter().position(|item| item.text("name") == Some(name)) {
      items.remove(position);
   }

   Ok(())
}

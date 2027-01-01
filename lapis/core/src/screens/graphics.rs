//! The tiles, tilemaps and palettes of an asset manifest. Every change is compiled first and refused when the game's
//! build would refuse it.

use crate::assets::AssetFiles;
use crate::assets::manifest::{self, AssetReport};
use crate::compilers::assets::CompiledAssets;
use crate::compilers::assets::screen::{BitsPerPixel, MAX_SCREEN_COLORS};
use crate::compilers::colors::{Color5, parse_rgb};
use crate::compilers::compiled_map::{ENTRY_BANK_SHIFT, ENTRY_TILE_MASK};
use crate::compilers::text_encoder::default_page;
use crate::compilers::tile::{FLIP_H, FLIP_V, TILE_SIZE};
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::python_text::{BY_PREFIX, stripped, whole_number};
use crate::refuse;

/// Colors of a bank.
pub const BANK_SIZE: usize = 16;

/// Banks of palette memory.
pub const BANKS: usize = 16;

/// Colors of palette memory.
pub const PALETTE_ENTRIES: usize = BANKS * BANK_SIZE;

/// Highest bank.
pub const MAX_BANK: i64 = BANKS as i64 - 1;

/// Highest tile a map's entry names.
pub const MAX_TILE: i64 = ENTRY_TILE_MASK as i64;

/// Highest tile an affine map's entry names.
pub const MAX_AFFINE_TILE: i64 = 0xFF;

/// Highest color as one number.
const MAX_COLOR_NUMBER: i64 = 0x7FFF;

/// Cells of a row of a layer's map block.
pub const ROW_CELLS: i64 = 32;

/// Rows of a new tilemap.
pub const NEW_MAP_ROWS: i64 = 32;

/// Width and height of new tiles, pixels.
pub const NEW_TILES_SIZE: (i64, i64) = (32, 8);

/// Tiles of a row when nothing says how many.
pub const DEFAULT_SHEET_COLUMNS: i64 = 16;

/// Channel steps between the grays of a ramp.
const GRAY_STEP: usize = 2;

/// Highest value of a channel.
const CHANNEL_MAX: usize = 31;

/// Bits an 8-bit channel has more than a color's.
const CHANNEL_DROP: usize = 3;

/// The kinds of screen graphics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicKind {
   /// Tiles.
   Tiles,
   /// A map of tiles.
   Tilemap,
   /// Colors.
   Palette,
}

impl GraphicKind {
   /// All of them.
   pub const ALL: [Self; 3] = [Self::Tiles, Self::Tilemap, Self::Palette];

   /// The kind's word in a manifest.
   pub fn word(self) -> &'static str {
      match self {
         Self::Tiles => "tiles",
         Self::Tilemap => "tilemap",
         Self::Palette => "palette",
      }
   }

   /// The kind of a word.
   pub fn of_word(word: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|kind| kind.word() == word)
   }

   /// The kind of an asset.
   pub fn of(asset: &Json) -> Option<Self> {
      asset.text("kind").and_then(Self::of_word)
   }

   /// What keys of the kind begin with.
   pub fn prefix(self) -> String {
      format!("{}:", self.word())
   }

   /// A key from a name with or without the kind.
   pub fn key(self, name: &str) -> String {
      let prefix = self.prefix();
      if name.starts_with(&prefix) {
         name.to_string()
      } else {
         prefix + name
      }
   }
}

/// A name without the kind before it.
pub fn bare_name(name: &str) -> &str {
   name.split_once(':').map_or(name, |(_, rest)| rest)
}

/// The screen graphics of a manifest.
pub fn graphics(data: &Json) -> impl Iterator<Item = &Json> {
   data
      .entries("assets")
      .iter()
      .filter(|asset| GraphicKind::of(asset).is_some())
}

/// The keys of a kind.
pub fn keys(data: &Json, kind: GraphicKind) -> Vec<String> {
   graphics(data)
      .filter(|asset| GraphicKind::of(asset) == Some(kind))
      .map(|asset| plain(asset.get("key").unwrap_or(&Json::Null)))
      .collect()
}

/// The screen graphics of a key; other assets are refused.
pub fn get<'a>(data: &'a Json, key: &str) -> Outcome<&'a Json> {
   let asset = manifest::get(data, key)?;

   if GraphicKind::of(asset).is_none() {
      refuse!(
         "{} is a {}, not tiles, a tilemap or a palette",
         repr_text(key),
         plain(asset.get("kind").unwrap_or(&Json::Null))
      );
   }

   Ok(asset)
}

/// Compiles an asset as the game's build does.
pub fn report(data: &Json, asset: &Json, files: &AssetFiles) -> AssetReport {
   match default_page() {
      Ok(page) => manifest::compile(data, asset, files, &page),
      Err(problem) => AssetReport {
         error: Some(problem.message().to_string()),
         compiled: None,
      },
   }
}

/// Compiles an asset; what is wrong with it is refused.
pub fn compiled(data: &Json, asset: &Json, files: &AssetFiles) -> Outcome<CompiledAssets> {
   let report = report(data, asset, files);

   match (report.error, report.compiled) {
      (None, Some(compiled)) => Ok(compiled),
      (Some(problem), _) if !problem.is_empty() => refuse!("{problem}"),
      _ => refuse!("not a screen graphics asset"),
   }
}

/// Changes a copy of an asset, checks it and puts it in the asset's place.
fn change(
   data: &mut Json,
   key: &str,
   files: &AssetFiles,
   change: impl FnOnce(&mut Json) -> Outcome<()>,
) -> Outcome<()> {
   let mut changed = get(data, key)?.clone();
   change(&mut changed)?;
   compiled(data, &changed, files)?;
   *manifest::get_mut(data, key)? = changed;
   Ok(())
}

/// Adds an asset that compiles; gives its key.
pub fn add(data: &mut Json, asset: Json, files: &AssetFiles) -> Outcome<String> {
   compiled(data, &asset, files)?;
   let key = plain(asset.get("key").unwrap_or(&Json::Null));
   manifest::add(data, asset, None)?;
   Ok(key)
}

/// The colors of some banks from black to white, as a manifest writes them.
pub fn gray_ramp(banks: i64) -> Vec<String> {
   let bank = (0..BANK_SIZE).map(|i| {
      let level = (i * GRAY_STEP).min(CHANNEL_MAX) << CHANNEL_DROP;
      format!("#{level:02x}{level:02x}{level:02x}")
   });
   (0..banks).flat_map(|_| bank.clone()).collect()
}

/// Adds tiles that shapes are drawn in, empty at first.
pub fn new_tiles(
   data: &mut Json,
   name: &str,
   (width, height): (i64, i64),
   depth: BitsPerPixel,
   files: &AssetFiles,
) -> Outcome<String> {
   let asset = Json::object([
      ("key", GraphicKind::Tiles.key(name).into()),
      ("kind", "tiles".into()),
      ("bpp", depth.bits().into()),
      ("width", width.into()),
      ("height", height.into()),
      ("fill", 0.into()),
      ("shapes", Json::Array(Vec::new())),
   ]);
   add(data, asset, files)
}

/// Adds a map of tile 0.
pub fn new_tilemap(
   data: &mut Json,
   name: &str,
   (columns, rows): (i64, i64),
   is_affine: bool,
   files: &AssetFiles,
) -> Outcome<String> {
   let cells = usize::try_from(rows.saturating_mul(columns)).unwrap_or(0);
   let mut asset = Json::object([
      ("key", GraphicKind::Tilemap.key(name).into()),
      ("kind", "tilemap".into()),
      ("cells", Json::array(vec![0; cells])),
   ]);

   if columns != ROW_CELLS {
      asset.set("columns", columns);
   }

   if is_affine {
      asset.set("affine", true);
   }

   add(data, asset, files)
}

/// Adds a palette of gray banks.
pub fn new_palette(data: &mut Json, name: &str, banks: i64, files: &AssetFiles) -> Outcome<String> {
   let asset = Json::object([
      ("key", GraphicKind::Palette.key(name).into()),
      ("kind", "palette".into()),
      ("colors", Json::array(gray_ramp(banks))),
   ]);
   add(data, asset, files)
}

/// Sets fields of an asset; nothing takes a field out.
pub fn set_fields(
   data: &mut Json,
   key: &str,
   fields: Vec<(String, Option<Json>)>,
   files: &AssetFiles,
) -> Outcome<()> {
   change(data, key, files, |asset| {
      for (name, value) in fields {
         match value {
            Some(value) => asset.set(&name, value),
            None => {
               asset.remove(&name);
            }
         }
      }

      Ok(())
   })
}

/// Sets the shapes of tiles drawn from shapes.
pub fn set_shapes(data: &mut Json, key: &str, shapes: Json, files: &AssetFiles) -> Outcome<()> {
   if shapes.as_array().is_none() {
      refuse!("shapes is a list of shape objects");
   }

   if manifest::get(data, key)?.has("data") {
      refuse!("{key} is a data file; its tiles have no shapes");
   }

   set_fields(data, key, vec![("shapes".to_string(), Some(shapes))], files)
}

/// A manifest's color: "#rrggbb" or one number.
pub fn color_of(value: &Json) -> Outcome<Color5> {
   if let Some(number) = value.as_integer() {
      if !(0..=MAX_COLOR_NUMBER).contains(&number) {
         refuse!("{number} is not a BGR555 colour (0-{MAX_COLOR_NUMBER})");
      }

      return Ok(Color5::from_bgr555(number as u16));
   }

   match value.as_text().and_then(parse_rgb) {
      Some(rgb) => Ok(Color5::from_rgb(rgb)),
      None => refuse!("colours are '#rrggbb' or a BGR555 number, got {}", repr(value)),
   }
}

/// A color as the editors write it: "#rrggbb" with the low bits clear.
pub fn hex_of(color: Color5) -> String {
   let [r, g, b] = color.0.map(|channel| channel << CHANNEL_DROP);
   format!("#{r:02x}{g:02x}{b:02x}")
}

/// Sets a color of a palette, or adds one at its end.
pub fn set_color(data: &mut Json, key: &str, index: i64, color: Json, files: &AssetFiles) -> Outcome<()> {
   color_of(&color)?;
   change(data, key, files, |asset| {
      let colors = asset.list_or_new("colors");

      if !(0..=colors.len() as i64).contains(&index) {
         refuse!("entry {index}: the palette has {} colours", colors.len());
      }

      match colors.get_mut(index as usize) {
         Some(entry) => *entry = color,
         None => colors.push(color),
      }

      Ok(())
   })
}

/// Sets how many banks a palette has; new colors are gray.
pub fn set_banks(data: &mut Json, key: &str, banks: i64, files: &AssetFiles) -> Outcome<()> {
   let most = (MAX_SCREEN_COLORS / BANK_SIZE) as i64;

   if !(1..=most).contains(&banks) {
      refuse!("a palette has 1-{most} banks");
   }

   change(data, key, files, |asset| {
      let mut colors = asset.entries("colors").to_vec();
      let missing = gray_ramp(banks).into_iter().skip(colors.len()).map(Json::from);
      colors.extend(missing);
      colors.truncate(banks as usize * BANK_SIZE);
      asset.set("colors", Json::Array(colors));
      Ok(())
   })
}

/// A map's entry of a tile in a bank, with its flips.
pub fn make_entry(tile: i64, bank: i64, flips: u16) -> Outcome<u16> {
   if !(0..=MAX_TILE).contains(&tile) || !(0..=MAX_BANK).contains(&bank) {
      refuse!("tile 0-{MAX_TILE}, bank 0-{MAX_BANK}");
   }

   Ok(tile as u16 | flips | (bank as u16) << ENTRY_BANK_SHIFT)
}

/// An entry for people: "t12 p3 h".
pub fn entry_text(entry: i64, is_affine: bool) -> String {
   if is_affine {
      return format!("t{entry}");
   }

   let across = if entry & i64::from(FLIP_H) != 0 { "h" } else { "" };
   let down = if entry & i64::from(FLIP_V) != 0 { "v" } else { "" };
   let space = if across.is_empty() && down.is_empty() {
      ""
   } else {
      " "
   };
   format!(
      "t{} p{}{space}{across}{down}",
      entry & MAX_TILE,
      entry >> ENTRY_BANK_SHIFT
   )
}

/// Reads an entry: "t12 p3 h" or a number. Numbers are not checked here.
pub fn parse_entry(text: &str, is_affine: bool) -> Outcome<i64> {
   let written = stripped(text).to_lowercase();

   if let Some(number) = whole_number(&written, BY_PREFIX) {
      return Ok(i64::try_from(number).unwrap_or(i64::MAX));
   }

   let (mut tile, mut bank, mut flips) = (0, 0, 0);

   for word in written.split_whitespace() {
      let number = |digits: &str| {
         let is_number = !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
         is_number.then(|| digits.parse().unwrap_or(i64::MAX))
      };
      let of_tile = word.strip_prefix('t').and_then(number);
      let of_bank = word.strip_prefix('p').and_then(number);

      match (of_tile, of_bank, word) {
         (Some(number), ..) => tile = number,
         (_, Some(number), _) => bank = number,
         (.., "h") => flips = FLIP_H,
         (.., "v") => flips = FLIP_V,
         (.., "hv" | "vh") => flips = FLIP_H | FLIP_V,
         _ => refuse!(
            "{}: an entry is 't12 p3 h' (tile, bank, h / v / hv) or a number",
            repr_text(text)
         ),
      }
   }

   if !is_affine {
      return make_entry(tile, bank, flips).map(i64::from);
   }

   if bank != 0 || flips != 0 || !(0..=MAX_AFFINE_TILE).contains(&tile) {
      refuse!("an affine map's entry is a tile 0-{MAX_AFFINE_TILE}");
   }

   Ok(tile)
}

/// Entries of a map's row.
pub fn map_columns(asset: &Json) -> i64 {
   asset.integer("columns").unwrap_or(ROW_CELLS)
}

/// Turns a map that reads a data file into one with its cells in the manifest.
pub fn to_cells(data: &mut Json, key: &str, files: &AssetFiles) -> Outcome<()> {
   let compiled = compiled(data, manifest::get(data, key)?, files)?;
   let Some(map) = compiled.tilemaps.into_iter().next() else {
      refuse!("{key} is no tilemap");
   };
   change(data, key, files, |asset| {
      asset.remove("data");
      asset.set(
         "cells",
         Json::array(map.cells.iter().map(|&cell| i64::from(cell))),
      );
      Ok(())
   })
}

/// The cells to fill, and what with.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
   /// The first column.
   pub x: i64,
   /// The first row.
   pub y: i64,
   /// Columns.
   pub w: i64,
   /// Rows.
   pub h: i64,
   /// The entry.
   pub entry: i64,
   /// How many tiles further each next cell is.
   pub step: i64,
}

/// Fills cells of a map that has its cells in the manifest.
pub fn paint(data: &mut Json, key: &str, paint: Paint, files: &AssetFiles) -> Outcome<()> {
   let (columns, is_affine) = own_cells(data, key)?;
   change(data, key, files, |asset| {
      let cells = asset.list_or_new("cells");
      let mut count = 0;

      for row in paint.y..paint.y + paint.h {
         for column in paint.x..paint.x + paint.w {
            let at = row * columns + column;

            if !(0..columns).contains(&column) || !(0..cells.len() as i64).contains(&at) {
               refuse!(
                  "cell {column},{row} is outside the map ({columns} x {})",
                  cells.len() as i64 / columns.max(1)
               );
            }

            let further = paint.step.wrapping_mul(count);
            cells[at as usize] = if is_affine {
               (paint.entry.wrapping_add(further) & MAX_AFFINE_TILE).into()
            } else {
               let tile = (paint.entry & MAX_TILE).wrapping_add(further) & MAX_TILE;
               (paint.entry & !MAX_TILE | tile).into()
            };
            count += 1;
         }
      }

      Ok(())
   })
}

/// The columns of a map with its cells in the manifest, and whether it is affine.
fn own_cells(data: &Json, key: &str) -> Outcome<(i64, bool)> {
   let asset = manifest::get(data, key)?;

   if !asset.has("cells") {
      refuse!("{key} reads a data file; turn it into cells first");
   }

   Ok((map_columns(asset), asset.get("affine").is_some_and(Json::is_true)))
}

/// Sets how many rows a map stores; new cells show tile 0.
pub fn set_rows(data: &mut Json, key: &str, rows: i64, files: &AssetFiles) -> Outcome<()> {
   let (columns, _) = own_cells(data, key)?;
   change(data, key, files, |asset| {
      let cells = asset.list_or_new("cells");
      let wanted = rows.saturating_mul(columns);
      // A negative count takes that many cells off the end.
      let wanted = if wanted < 0 {
         wanted + cells.len() as i64
      } else {
         wanted
      };
      cells.resize(usize::try_from(wanted).unwrap_or(0), 0.into());
      Ok(())
   })
}

/// Tiles of a row in a picture of tiles.
pub fn sheet_columns(asset: &Json, stored: usize) -> usize {
   let columns = [stored as i64, asset.integer("columns").unwrap_or(0)];
   let of_width = asset
      .integer("width")
      .filter(|_| !asset.has("block"))
      .map(|width| (width / TILE_SIZE as i64).max(1));
   let columns = columns.into_iter().find(|&columns| columns != 0);
   usize::try_from(columns.or(of_width).unwrap_or(DEFAULT_SHEET_COLUMNS)).unwrap_or(1)
}

/// What an asset is, on one line.
pub fn describe(data: &Json, asset: &Json, files: &AssetFiles) -> String {
   let key = plain(asset.get("key").unwrap_or(&Json::Null));
   let report = report(data, asset, files);
   let Some(compiled) = report.compiled.filter(|_| report.error.is_none()) else {
      return format!("{key}: {}", report.error.as_deref().unwrap_or("None"));
   };
   let field = |name: &str| plain(asset.get(name).unwrap_or(&Json::Null));

   if let Some(tiles) = compiled.tiles.first() {
      let source = if asset.has("data") {
         format!("data {}", field("data"))
      } else {
         format!("shapes {} x {}", field("width"), field("height"))
      };
      let blocks = match asset.entries("block") {
         [across, down, ..] => format!(", blocks {} x {}", plain(across), plain(down)),
         _ => String::new(),
      };
      return format!(
         "{key}: {} tiles {}bpp ({source}{blocks})",
         tiles.tiles.len(),
         tiles.depth.bits()
      );
   }

   if let Some(map) = compiled.tilemaps.first() {
      let source = if asset.has("data") {
         format!("data {}", field("data"))
      } else {
         "cells".to_string()
      };
      let what = if map.is_affine { "affine bytes" } else { "entries" };
      return format!(
         "{key}: {} {what}, {} a row ({source})",
         map.cells.len(),
         map.columns
      );
   }

   let colors = compiled
      .palettes
      .first()
      .map_or(0, |palette| palette.colors.len());
   format!(
      "{key}: {colors} colours ({} bank{})",
      colors.div_ceil(BANK_SIZE),
      if colors > BANK_SIZE { "s" } else { "" }
   )
}

/// The screen graphics of a manifest, a line each.
pub fn lines(data: &Json, files: &AssetFiles) -> Vec<String> {
   graphics(data).map(|asset| describe(data, asset, files)).collect()
}

/// An asset with a palette's banks or a map's rows.
pub fn detailed_lines(data: &Json, key: &str, files: &AssetFiles) -> Outcome<Vec<String>> {
   let asset = manifest::get(data, key)?;
   let mut lines = vec![describe(data, asset, files)];
   let Some(compiled) = report(data, asset, files).compiled else {
      return Ok(lines);
   };

   for palette in &compiled.palettes {
      for (bank, colors) in palette.colors.chunks(BANK_SIZE).enumerate() {
         let colors: Vec<String> = colors.iter().copied().map(hex_of).collect();
         lines.push(format!("  bank {bank}: {}", colors.join(" ")));
      }
   }

   for map in &compiled.tilemaps {
      for (row, cells) in map.cells.chunks(map.columns.max(1)).enumerate() {
         let cells: Vec<String> = cells.iter().map(|cell| format!("{cell:04x}")).collect();
         lines.push(format!("  row {row}: {}", cells.join(" ")));
      }
   }

   Ok(lines)
}

//! Compiles fonts for a code page: the engine's fixed-cell fonts (text files of glyphs drawn with '.' and '#') and
//! proportional fonts (manifests with a width per glyph).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use indexmap::IndexMap;

use super::manifests::shown;
use super::text_encoder::{CodePage, GLYPH_PREFIX};
use super::tile::TILE_SIZE;
pub use crate::error::system_message;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr, repr_text};
use crate::python_text::{lines, whole_number, words};
use crate::refuse;

/// Pixel value: see-through.
pub const EMPTY: u8 = 0;

/// Pixel value: ink.
pub const INK: u8 = 1;

/// Pixel value: shadow.
pub const SHADOW: u8 = 2;

/// Width of a glyph drawn in a font file.
const GLYPH_WIDTH: usize = 5;

/// Column of a cell where the glyph begins.
const GLYPH_COLUMN: usize = 1;

/// Fewest rows of a glyph drawn in a font file.
const MIN_ROWS: usize = 7;

/// Most rows of a glyph drawn in a font file.
const MAX_ROWS: usize = 8;

/// Beginnings of a code point in a font file.
const CODE_POINT_PREFIXES: [&str; 2] = ["0X", "U+"];

/// Parts the code points of one character.
const CODE_POINT_SEPARATOR: char = '+';

/// Base of code points.
const HEX: u32 = 16;

/// Bits of a packed pixel.
const PIXEL_BITS: usize = 2;

/// Pixels of a packed byte.
pub const PIXELS_PER_BYTE: usize = 4;

/// Schema of a proportional font.
pub const FONT_SCHEMA: &str = "capsule.font/2";

/// Keys of a proportional font.
const FONT_KEYS: [&str; 8] = [
   "schema",
   "name",
   "cell",
   "line_height",
   "letter_spacing",
   "glyph_height",
   "glyphs",
   "editor",
];

/// Digits of a proportional glyph's rows: see-through, ink, shadow and fill.
pub const PIXEL_DIGITS: &str = "0123";

/// Most pixels a proportional cell's side has.
pub const MAX_CELL: i64 = 32;

/// A proportional cell's width is a multiple of this.
pub const CELL_WIDTH_STEP: i64 = PIXELS_PER_BYTE as i64;

/// Largest width, line height or letter spacing.
pub const MAX_METRIC: i64 = 255;

/// The glyphs of a font file: each character with its rows of '.' and '#'.
pub type DrawnGlyphs = IndexMap<String, Vec<String>>;

/// A cell of pixel values, rows first.
pub type Cell = [[u8; TILE_SIZE]; TILE_SIZE];

/// A fixed-cell font laid out for a code page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedFont {
   /// Code of the first glyph.
   pub first: u8,
   /// The rows of each code from the first; nothing for a blank one.
   pub glyphs: Vec<Option<Vec<String>>>,
}

/// A proportional font compiled for a code page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledFont {
   /// Code of the first glyph.
   pub first: u8,
   /// Width and height of a cell, pixels.
   pub cell: (usize, usize),
   /// Pixels between lines.
   pub line_height: usize,
   /// Pixels between glyphs.
   pub letter_spacing: usize,
   /// Rows of a glyph a window draws; 0 for the whole cell.
   pub glyph_height: usize,
   /// Width of each code from the first.
   pub widths: Vec<u8>,
   /// Packed pixels of each code from the first.
   pub glyphs: Vec<Vec<u8>>,
   /// The codes the font has a glyph for.
   pub codes: BTreeSet<u8>,
}

impl CompiledFont {
   /// How many codes it covers.
   pub fn count(&self) -> usize {
      self.widths.len()
   }
}

/// The character a glyph line begins with: "0x41", "U+0041", or code points joined by '+'.
pub fn parse_character(token: &str) -> Option<String> {
   let mut character = String::new();
   let mut rest = token;

   while !rest.is_empty() {
      let prefix = CODE_POINT_PREFIXES.iter().find(|prefix| {
         rest
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
      })?;
      let body = &rest[prefix.len()..];
      let (digits, more) = body.split_once(CODE_POINT_SEPARATOR).unwrap_or((body, ""));
      let point = whole_number(digits, HEX)?;
      character.push(char::from_u32(u32::try_from(point).ok()?)?);
      rest = more;
   }

   (!character.is_empty()).then_some(character)
}

/// How messages name a glyph: its character when it is plain, else its code points.
pub fn label(character: &str) -> String {
   let mut all = character.chars();

   match (all.next(), all.next()) {
      (Some('\\'), None) => "backslash".to_string(),
      (Some(' '..='~'), None) => character.to_string(),
      _ => character
         .chars()
         .map(|c| format!("U+{:04X}", c as u32))
         .collect::<Vec<_>>()
         .join(" "),
   }
}

/// Reads the glyphs of a font file.
pub fn parse_characters(path: &Path) -> Outcome<DrawnGlyphs> {
   let text = std::fs::read_to_string(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
   let mut glyphs = DrawnGlyphs::new();

   for (number, line) in (1..).zip(lines(&text)) {
      let tokens = words(line);
      let Some((&first, rows)) = tokens.split_first().filter(|(first, _)| !first.starts_with('#')) else {
         continue;
      };
      let at = format!("{}:{number}: error", path.display());
      let Some(character) = parse_character(first) else {
         refuse!(
            "{at}: expected a code point (0x41 or U+0041), got {}",
            repr_text(first)
         );
      };
      let name = label(&character);

      if glyphs.contains_key(&character) {
         refuse!("{at}: character {name} is defined twice");
      }

      if !(MIN_ROWS..=MAX_ROWS).contains(&rows.len()) {
         refuse!(
            "{at}: glyph {name} has {} rows, expected {MIN_ROWS}-{MAX_ROWS}",
            rows.len()
         );
      }

      for row in rows {
         if row.len() != GLYPH_WIDTH || !row.chars().all(|c| matches!(c, '.' | '#')) {
            refuse!(
               "{at}: glyph {name}: row {} must be {GLYPH_WIDTH} of '.' or '#'",
               repr_text(row)
            );
         }
      }

      glyphs.insert(character, rows.iter().map(ToString::to_string).collect());
   }

   Ok(glyphs)
}

/// Adds the glyphs of another font file.
pub fn merge(glyphs: &mut DrawnGlyphs, more: DrawnGlyphs, more_path: &Path) -> Outcome<()> {
   let twice: Vec<String> = more
      .keys()
      .filter(|character| glyphs.contains_key(*character))
      .map(|character| label(character))
      .collect();

   if !twice.is_empty() {
      refuse!(
         "{} defines characters the font already has: {}",
         more_path.file_name().unwrap_or_default().to_string_lossy(),
         twice.join(", ")
      );
   }

   glyphs.extend(more);
   Ok(())
}

/// Lays out by code the glyphs a page maps.
pub fn layout(glyphs: &DrawnGlyphs, page: &CodePage) -> Outcome<FixedFont> {
   let missing: Vec<String> = page
      .characters
      .iter()
      .filter(|(_, character)| !glyphs.contains_key(*character))
      .map(|(code, character)| format!("0x{code:02X} ({})", label(character)))
      .collect();

   if !missing.is_empty() {
      refuse!(
         "missing glyphs for code page {}: {}",
         repr_text(&page.id),
         missing.join(", ")
      );
   }

   let (first, count) = page.font_span();
   let glyphs = (first..=u8::MAX)
      .take(count)
      .map(|code| {
         page
            .characters
            .get(&code)
            .and_then(|character| glyphs.get(character).cloned())
      })
      .collect();
   Ok(FixedFont { first, glyphs })
}

/// Draws a glyph of a font file in its cell, with a shadow one pixel down and right of the ink.
pub fn render(rows: &[String]) -> Cell {
   let mut cell = [[EMPTY; TILE_SIZE]; TILE_SIZE];

   for (y, row) in rows.iter().enumerate() {
      for (x, _) in row.chars().enumerate().filter(|(_, c)| *c == '#') {
         cell[y][x + GLYPH_COLUMN] = INK;
      }
   }

   for y in 1..TILE_SIZE {
      for x in 1..TILE_SIZE {
         if cell[y - 1][x - 1] == INK && cell[y][x] == EMPTY {
            cell[y][x] = SHADOW;
         }
      }
   }

   cell
}

/// Packs rows of pixels, two bits each, the leftmost pixel in the lowest bits.
pub fn pack_pixels(pixels: impl IntoIterator<Item = u8>) -> Vec<u8> {
   let pixels: Vec<u8> = pixels.into_iter().collect();
   let pack = |pixels: &[u8]| {
      pixels
         .iter()
         .enumerate()
         .fold(0, |byte, (i, pixel)| byte | (pixel << (PIXEL_BITS * i)))
   };
   pixels.chunks(PIXELS_PER_BYTE).map(pack).collect()
}

/// A whole number of a font manifest; true and false count as 1 and 0.
fn metric(value: &Json) -> Option<i64> {
   value.as_integer().or_else(|| value.as_bool().map(i64::from))
}

fn metric_or(data: &Json, key: &str, missing: i64) -> Option<i64> {
   data
      .get(key)
      .map_or(Some(missing), metric)
      .filter(|value| (0..=MAX_METRIC).contains(value))
}

/// Compiles a proportional font file for a code page.
pub fn compile_font_file(path: &Path, page: &CodePage) -> Outcome<CompiledFont> {
   let name = path.file_name().unwrap_or_default().to_string_lossy();
   let unreadable = |reason: String| StudioError::new(format!("{name}: cannot read the font ({reason})"));
   let text = std::fs::read_to_string(path).map_err(|e| unreadable(system_message(&e, path)))?;
   let data = json::parse(&text).map_err(|e| unreadable(e.to_string()))?;
   compile_font(&data, page, &name)
}

/// Compiles a proportional font manifest for a code page. The name (its file) begins the messages.
pub fn compile_font(data: &Json, page: &CodePage, name: &str) -> Outcome<CompiledFont> {
   let Some(entries) = data
      .as_object()
      .filter(|_| data.text("schema") == Some(FONT_SCHEMA))
   else {
      refuse!("{name}: schema must be '{FONT_SCHEMA}'");
   };
   let mut unknown: Vec<&str> = entries
      .keys()
      .map(String::as_str)
      .filter(|key| !FONT_KEYS.contains(key))
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!("{name}: unknown keys {}", repr(&Json::array(unknown)));
   }

   let sides: Option<Vec<i64>> = data
      .list("cell")
      .and_then(|cell| cell.iter().map(metric).collect());
   let (width, height) = match sides.as_deref() {
      Some(&[width, height])
         if (1..=MAX_CELL).contains(&width)
            && (1..=MAX_CELL).contains(&height)
            && width % CELL_WIDTH_STEP == 0 =>
      {
         (width, height)
      }
      _ => refuse!(
         "{name}: cell is [width, height], 1-{MAX_CELL} pixels, the width a multiple of {CELL_WIDTH_STEP}"
      ),
   };
   let Some(line_height) = metric_or(data, "line_height", height) else {
      refuse!("{name}: line_height is 0-{MAX_METRIC}");
   };
   let Some(letter_spacing) = metric_or(data, "letter_spacing", 0) else {
      refuse!("{name}: letter_spacing is 0-{MAX_METRIC}");
   };
   let glyph_height = data.get("glyph_height").map_or(Some(0), Json::as_integer);
   let Some(glyph_height) = glyph_height.filter(|rows| (0..=height).contains(rows)) else {
      refuse!("{name}: glyph_height is 0-{height} (0: the whole cell)");
   };
   let Some(glyphs) = data
      .get("glyphs")
      .and_then(Json::as_object)
      .filter(|glyphs| !glyphs.is_empty())
   else {
      refuse!("{name}: glyphs is an object of character -> glyph");
   };
   let cell = (width as usize, height as usize);
   let mut by_code: BTreeMap<u8, (u8, Vec<u8>)> = BTreeMap::new();

   for (key, glyph) in glyphs {
      let at = format!("{name}: glyph {}", repr_text(key));
      let named = key
         .strip_prefix(GLYPH_PREFIX)
         .and_then(|glyph| page.names.get(glyph))
         .map(Vec::as_slice);
      let Some(&[code]) = named.or_else(|| page.codes_of(key)) else {
         refuse!(
            "{at}: not a character (or one-code named glyph) of the code page {}",
            repr_text(&page.id)
         );
      };
      by_code.insert(code, compile_glyph(glyph, cell, &at)?);
   }

   let first = by_code.keys().next().copied().unwrap_or(0);
   let last = by_code.keys().next_back().copied().unwrap_or(0);
   let codes: BTreeSet<u8> = by_code.keys().copied().collect();
   let blank = (0, vec![EMPTY; cell.0 * cell.1 / PIXELS_PER_BYTE]);
   let (widths, glyphs) = (first..=last)
      .map(|code| by_code.remove(&code).unwrap_or_else(|| blank.clone()))
      .unzip();
   Ok(CompiledFont {
      first,
      cell,
      line_height: line_height as usize,
      letter_spacing: letter_spacing as usize,
      glyph_height: glyph_height as usize,
      widths,
      glyphs,
      codes,
   })
}

/// A glyph's width and packed pixels.
fn compile_glyph(glyph: &Json, cell: (usize, usize), at: &str) -> Outcome<(u8, Vec<u8>)> {
   let (width, height) = cell;
   let Some(rows) = glyph.list("rows").filter(|rows| rows.len() == height) else {
      refuse!("{at}: rows are {height} strings of {width} pixel digits");
   };
   let Some(advance) = metric_or(glyph, "width", width as i64) else {
      refuse!("{at}: width is 0-{MAX_METRIC}");
   };
   let mut packed = Vec::with_capacity(width * height / PIXELS_PER_BYTE);

   for row in rows {
      let pixels: Option<Vec<u8>> = row.as_text().and_then(|row| row.chars().map(pixel_of).collect());

      match pixels {
         Some(pixels) if pixels.len() == width => packed.extend(pack_pixels(pixels)),
         _ => refuse!("{at}: row {} is {width} of {PIXEL_DIGITS}", shown(Some(row))),
      }
   }

   Ok((advance as u8, packed))
}

/// The pixel value of a digit.
pub fn pixel_of(digit: char) -> Option<u8> {
   PIXEL_DIGITS.find(digit).map(|at| at as u8)
}

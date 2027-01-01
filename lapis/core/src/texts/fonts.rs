//! Proportional fonts: their glyphs, widths and metrics, changed in the font's manifest.

use crate::compilers::font_compiler::{
   CELL_WIDTH_STEP, CompiledFont, FONT_SCHEMA, MAX_CELL, MAX_METRIC, PIXEL_DIGITS, compile_font,
};
use crate::compilers::text_encoder::{CodePage, GLYPH_PREFIX};
use crate::documents::{Document, DocumentRef};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

use std::path::Path;

/// The metric for the rows a window draws of a glyph.
pub const GLYPH_HEIGHT: &str = "glyph_height";

/// The metrics of a font.
pub const METRICS: [&str; 3] = ["line_height", "letter_spacing", GLYPH_HEIGHT];

/// The digit of an empty pixel.
const BLANK: &str = "0";

/// Opens a font, which keeps its text layout.
pub fn open(path: &Path) -> Outcome<DocumentRef> {
   Document::open_named_keeping_layout(path, FONT_SCHEMA)
}

/// Compiles an open font.
pub fn compile(font: &Document, page: &CodePage) -> Outcome<CompiledFont> {
   let name = font.path().file_name().unwrap_or_default().to_string_lossy();
   compile_font(&font.data(), page, &name)
}

/// The code a glyph's key gets; nothing for a key the page has no single code for.
pub fn code_of(key: &str, page: &CodePage) -> Option<u8> {
   let named = key
      .strip_prefix(GLYPH_PREFIX)
      .and_then(|name| page.names.get(name));

   match named.map(Vec::as_slice).or_else(|| page.codes_of(key)) {
      Some(&[code]) => Some(code),
      _ => None,
   }
}

/// A glyph as the editors list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlyphRow {
   /// Its character or "#name".
   pub key: String,
   /// Its code on the page.
   pub code: Option<u8>,
   /// Pixels the pen moves past it.
   pub width: i64,
   /// Its rows of digits.
   pub rows: Vec<String>,
}

/// Width and height of a cell.
pub fn cell(font: &Json) -> (i64, i64) {
   let side = |place: usize| {
      font
         .entries("cell")
         .get(place)
         .and_then(Json::as_integer)
         .unwrap_or(0)
   };
   (side(0), side(1))
}

fn rows_of(glyph: &Json) -> Vec<String> {
   let rows = glyph.entries("rows").iter();
   rows
      .map(|row| row.as_text().unwrap_or_default().to_string())
      .collect()
}

/// A font's glyphs by code, the ones without a code last.
pub fn glyph_rows(font: &Json, page: &CodePage) -> Vec<GlyphRow> {
   let (width, _) = cell(font);
   let glyphs = font.get("glyphs").and_then(Json::as_object);
   let mut rows: Vec<GlyphRow> = glyphs
      .into_iter()
      .flatten()
      .map(|(key, glyph)| GlyphRow {
         key: key.clone(),
         code: code_of(key, page),
         width: glyph.integer("width").unwrap_or(width),
         rows: rows_of(glyph),
      })
      .collect();
   rows.sort_by_key(|row| (row.code.is_none(), row.code));
   rows
}

/// The characters of the page the font has no glyph for.
pub fn missing_characters(font: &Json, page: &CodePage) -> Vec<String> {
   let glyphs = font.get("glyphs");
   let has = |character: &String| glyphs.is_some_and(|glyphs| glyphs.has(character));
   page
      .characters
      .values()
      .filter(|character| !has(character))
      .cloned()
      .collect()
}

/// A glyph by its key.
pub fn glyph<'a>(font: &'a Json, key: &str) -> Outcome<&'a Json> {
   font
      .get("glyphs")
      .and_then(|glyphs| glyphs.get(key))
      .filter(|glyph| glyph.as_object().is_some())
      .ok_or_else(|| no_glyph(key))
}

fn no_glyph(key: &str) -> StudioError {
   StudioError::new(format!("the font has no glyph {}", repr_text(key)))
}

fn glyph_mut<'a>(font: &'a mut Json, key: &str) -> Outcome<&'a mut Json> {
   font
      .get_mut("glyphs")
      .and_then(|glyphs| glyphs.get_mut(key))
      .filter(|glyph| glyph.as_object().is_some())
      .ok_or_else(|| no_glyph(key))
}

fn check_metric(value: i64, what: &str) -> Outcome<()> {
   if (0..=MAX_METRIC).contains(&value) {
      Ok(())
   } else {
      refuse!("{what} is 0-{MAX_METRIC}")
   }
}

/// Sets how far the pen moves past a glyph.
pub fn set_width(font: &mut Json, key: &str, width: i64) -> Outcome<()> {
   check_metric(width, "a width")?;
   glyph_mut(font, key)?.set("width", width);
   Ok(())
}

/// Sets a pixel of a glyph.
pub fn set_pixel(font: &mut Json, key: &str, x: i64, y: i64, value: i64) -> Outcome<()> {
   let (width, height) = cell(font);

   if !(0..width).contains(&x) || !(0..height).contains(&y) {
      refuse!("({x}, {y}) is off the {width}x{height} cell");
   }

   let digit = usize::try_from(value)
      .ok()
      .and_then(|value| PIXEL_DIGITS.chars().nth(value));
   let Some(digit) = digit else {
      let digits: Vec<String> = PIXEL_DIGITS.chars().map(String::from).collect();
      refuse!("a pixel is one of {}", digits.join(", "));
   };
   let glyph = glyph_mut(font, key)?;
   let mut rows = rows_of(glyph);
   let Some(row) = rows.get_mut(y as usize) else {
      refuse!("the glyph has no row {y}");
   };
   let mut pixels: Vec<char> = row.chars().collect();
   let x = (x as usize).min(pixels.len());
   pixels.splice(x..(x + 1).min(pixels.len()), [digit]);
   *row = pixels.into_iter().collect();
   glyph.set("rows", Json::array(rows));
   Ok(())
}

/// Replaces a glyph's rows.
pub fn set_rows(font: &mut Json, key: &str, rows: &[String]) -> Outcome<()> {
   let (width, height) = cell(font);
   let fits = |row: &String| {
      row.chars().count() as i64 == width && row.chars().all(|digit| PIXEL_DIGITS.contains(digit))
   };

   if rows.len() as i64 != height || !rows.iter().all(fits) {
      refuse!("a glyph is {height} rows of {width} pixel digits");
   }

   glyph_mut(font, key)?.set("rows", Json::array(rows.iter().cloned()));
   Ok(())
}

/// Adds an empty glyph.
pub fn add_glyph(font: &mut Json, key: &str, width: Option<i64>) -> Outcome<()> {
   let (cell_width, height) = cell(font);

   if key.is_empty() {
      refuse!("a glyph is keyed by its character or #name");
   }

   if font.get("glyphs").is_some_and(|glyphs| glyphs.has(key)) {
      refuse!("the font has a glyph {} already", repr_text(key));
   }

   let width = width.unwrap_or(cell_width);
   check_metric(width, "a width")?;
   let row = BLANK.repeat(cell_width.max(0) as usize);
   let glyph = Json::object([
      ("width", width.into()),
      ("rows", Json::array(vec![row; height.max(0) as usize])),
   ]);
   font.object_or_new("glyphs").set(key, glyph);
   Ok(())
}

/// Removes a glyph.
pub fn remove_glyph(font: &mut Json, key: &str) -> Outcome<()> {
   glyph(font, key)?;
   font.object_or_new("glyphs").remove(key);
   Ok(())
}

/// The rows a window draws of each glyph as the font gives them; 0 for the whole cell.
pub fn glyph_height(font: &Json) -> i64 {
   font.integer(GLYPH_HEIGHT).unwrap_or(0)
}

/// The rows a window draws of each glyph.
pub fn drawn_rows(font: &Json) -> i64 {
   let (_, height) = cell(font);
   let own = glyph_height(font);
   if (1..height).contains(&own) { own } else { height }
}

/// Sets a metric.
pub fn set_metric(font: &mut Json, name: &str, value: i64) -> Outcome<()> {
   if !METRICS.contains(&name) {
      refuse!(
         "{} is not a font metric ({})",
         repr_text(name),
         METRICS.join(", ")
      );
   }

   if name != GLYPH_HEIGHT {
      check_metric(value, name)?;
      font.set(name, value);
      return Ok(());
   }

   let (_, height) = cell(font);

   if !(0..=height).contains(&value) {
      refuse!("glyph_height is 0-{height} (0: the whole cell)");
   }

   if value == 0 {
      font.remove(GLYPH_HEIGHT);
   } else {
      font.set(GLYPH_HEIGHT, value);
   }

   Ok(())
}

/// Sets the cell's size. The glyphs keep their top left pixels.
pub fn set_cell(font: &mut Json, width: i64, height: i64) -> Outcome<()> {
   let sides = 1..=MAX_CELL;

   if !sides.contains(&width) || !sides.contains(&height) || width % CELL_WIDTH_STEP != 0 {
      refuse!("a cell is 1-{MAX_CELL} pixels each way, its width a multiple of {CELL_WIDTH_STEP}");
   }

   let (across, down) = (width as usize, height as usize);
   let glyphs = font.get_mut("glyphs").and_then(Json::as_object_mut);

   for glyph in glyphs.into_iter().flat_map(|glyphs| glyphs.values_mut()) {
      let mut rows = rows_of(glyph);
      rows.resize(down, String::new());
      let fitted = rows.iter().map(|row| {
         let blanks = std::iter::repeat_n('0', across);
         row.chars().chain(blanks).take(across).collect::<String>()
      });
      glyph.set("rows", Json::array(fitted));
   }

   font.set("cell", Json::array([width, height]));

   if glyph_height(font) > height {
      font.set(GLYPH_HEIGHT, height);
   }

   Ok(())
}

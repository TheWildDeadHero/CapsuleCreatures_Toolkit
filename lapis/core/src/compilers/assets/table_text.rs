//! The texts of text tables: encoded, broken into the lines of their box, and measured.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use indexmap::IndexMap;

use super::super::controls::{CONTROL_CODES, PLACEHOLDER_CODES, control_length};
use super::super::field_placeholders::{FieldPlaceholders, encode_asset_text};
use super::super::font_compiler::{CompiledFont, compile_font_file};
use super::super::manifests::loose_integer;
use super::super::text_encoder::{
   CODE_CONTROL, CODE_END, CODE_NEWLINE, CODE_PAGE_BREAK, CODE_PLACEHOLDER, CODE_PROMPT, CODE_SPACE,
   CodePage, MAX_GLYPH_CODE,
};
use super::includes::{TableText, Wrap};
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::python_text::whole_number;
use crate::refuse;

/// Lines of a box that names none.
pub const DEFAULT_BOX_LINES: i64 = 2;

/// Most lines a report lists.
const MAX_LISTED: usize = 500;

/// Base of numbers written as text.
const DECIMAL: u32 = 10;

/// A line that does not fit its box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FitLine {
   /// The text.
   pub key: String,
   /// The line, from 1.
   pub line: usize,
   /// Its width, pixels.
   pub width: usize,
   /// The box's width, pixels.
   pub box_width: usize,
   /// Whether it has a placeholder that counted nothing.
   pub has_placeholders: bool,
}

/// How texts fit their boxes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FitReport {
   /// Texts with their own breaks that were checked.
   pub checked: usize,
   /// Lines that do not fit.
   pub over: usize,
   /// Lines with a placeholder that counted nothing.
   pub with_placeholders: usize,
   /// The first lines that do not fit.
   pub lines: Vec<FitLine>,
}

impl FitReport {
   /// The report as the asset compiler writes it.
   pub fn to_json(&self) -> Json {
      let lines = self.lines.iter().map(|line| {
         Json::object([
            ("key", line.key.as_str().into()),
            ("line", line.line.into()),
            ("width", line.width.into()),
            ("box", line.box_width.into()),
            ("with_placeholders", line.has_placeholders.into()),
         ])
      });
      Json::object([
         ("checked", self.checked.into()),
         ("over", self.over.into()),
         ("with_placeholders", self.with_placeholders.into()),
         ("lines", Json::array(lines)),
      ])
   }
}

/// The pixels a code takes in a line.
pub(super) fn advance(font: &CompiledFont, code: u8) -> usize {
   let width = code
      .checked_sub(font.first)
      .and_then(|at| font.widths.get(usize::from(at)));
   width.map_or(0, |&width| usize::from(width)) + font.letter_spacing
}

/// The width of each line of an encoded text, and whether a placeholder in it counted nothing. A line ends at a line
/// break, a page break, a prompt and where the box scrolls; a placeholder counts the term it is bound to.
pub fn measure_lines(
   codes: &[u8],
   font: &CompiledFont,
   field: Option<&FieldPlaceholders>,
) -> Outcome<Vec<(usize, bool)>> {
   let terms = field.map_or(Ok(IndexMap::new()), FieldPlaceholders::terms_by_argument)?;
   let scroll = CONTROL_CODES
      .iter()
      .find(|control| control.name == "scroll")
      .map(|control| control.byte);
   let mut lines = Vec::new();
   let (mut width, mut has_unknown) = (0, false);
   let mut at = 0;

   while let Some(&code) = codes.get(at).filter(|&&code| code != CODE_END) {
      let next = codes.get(at + 1).copied();
      let length = if code == CODE_CONTROL {
         control_length(codes, at)
      } else {
         1
      };

      match (code, next) {
         (CODE_NEWLINE | CODE_PAGE_BREAK | CODE_PROMPT, _) => {
            lines.push((width, has_unknown));
            (width, has_unknown) = (0, false);
            at += length;
         }
         (CODE_CONTROL, Some(_)) if next == scroll => {
            lines.push((width, has_unknown));
            (width, has_unknown) = (0, false);
            at += length;
         }
         (CODE_CONTROL, _) => at += length,
         (CODE_PLACEHOLDER, Some(argument)) => {
            match terms.get(&argument) {
               Some(term) => width += term.iter().map(|&code| advance(font, code)).sum::<usize>(),
               None => has_unknown = true,
            }

            at += PLACEHOLDER_CODES;
         }
         _ => {
            width += advance(font, code);
            at += length;
         }
      }
   }

   lines.push((width, has_unknown));
   Ok(lines)
}

/// Breaks an encoded text at spaces so its lines fit a width, with a page break after some lines. The text's own
/// breaks stay.
pub fn wrap_codes(codes: &[u8], font: &CompiledFont, width: i64, lines: i64) -> Vec<u8> {
   let mut wrapped = codes.to_vec();
   let mut line_width = 0;
   let mut line = 1;
   let mut last_space = None;
   let mut at = 0;

   while let Some(&code) = wrapped.get(at).filter(|&&code| code != CODE_END) {
      match code {
         CODE_NEWLINE | CODE_PAGE_BREAK => {
            line = if code == CODE_PAGE_BREAK { 1 } else { line + 1 };
            (line_width, last_space) = (0, None);
            at += 1;
         }
         CODE_CONTROL => at += control_length(&wrapped, at),
         CODE_PLACEHOLDER => at += PLACEHOLDER_CODES,
         _ => {
            if code == CODE_SPACE {
               last_space = Some(at);
            }

            line_width += advance(font, code);

            match last_space.filter(|_| line_width as i64 > width) {
               Some(space) => {
                  line += 1;
                  let fits = line <= lines;
                  wrapped[space] = if fits { CODE_NEWLINE } else { CODE_PAGE_BREAK };
                  line = if fits { line } else { 1 };
                  (line_width, last_space) = (0, None);
                  at = space + 1;
               }
               None => at += 1,
            }
         }
      }
   }

   wrapped
}

/// The glyph codes of an encoded text, in order.
pub fn glyphs_of(codes: &[u8]) -> Vec<u8> {
   let mut glyphs = Vec::new();
   let mut at = 0;

   while let Some(&code) = codes.get(at).filter(|&&code| code != CODE_END) {
      at += match code {
         CODE_CONTROL => control_length(codes, at),
         CODE_PLACEHOLDER => PLACEHOLDER_CODES,
         _ => 1,
      };

      if code <= MAX_GLYPH_CODE {
         glyphs.push(code);
      }
   }

   glyphs
}

/// A number of a box, as Python's int() reads it.
fn box_number(text_box: &Json, key: &str, missing: i64) -> Outcome<i64> {
   let number = match text_box.get(key) {
      None => Some(missing),
      Some(Json::Decimal(number)) => Some(*number as i64),
      Some(Json::Text(text)) => whole_number(text, DECIMAL).and_then(|number| number.try_into().ok()),
      Some(value) => loose_integer(value),
   };
   number.ok_or_else(|| StudioError::new(format!("box: {key} is a whole number")))
}

/// Encodes the texts of tables. Texts with their own breaks are measured, the others are broken into lines.
pub fn compile_table_texts(
   texts: &[TableText],
   page: &CodePage,
   field: Option<&FieldPlaceholders>,
   fit: &mut FitReport,
) -> Outcome<Vec<(String, Vec<u8>)>> {
   let mut fonts: HashMap<&Path, Rc<CompiledFont>> = HashMap::new();
   let mut compiled = Vec::with_capacity(texts.len());

   for text in texts {
      let at = format!("{}: {}", text.table, text.key);
      let mut codes = encode_asset_text(Some(&text.text.as_str().into()), &at, page, field)?;

      if let (Some(text_box), Some(name)) = (&text.text_box, &text.font)
         && let Some(path) = text.fonts.get(name)
      {
         let font = match fonts.get(path.as_path()) {
            Some(known) => known.clone(),
            None => {
               let font =
                  compile_font_file(path, page).map_err(|e| StudioError::new(format!("{at}: {e}")))?;
               let font = Rc::new(font);
               fonts.insert(path, font.clone());
               font
            }
         };
         check_glyphs(&codes, &font, name, page, &at)?;
         let width = box_number(text_box, "width", 0)?;

         if width > 0 && text.wrap == Wrap::Auto {
            let lines = box_number(text_box, "lines", DEFAULT_BOX_LINES)?;
            codes = wrap_codes(&codes, &font, width, lines);
         } else if width > 0 {
            fit.add(&text.key, &measure_lines(&codes, &font, field)?, width as usize);
         }
      }

      compiled.push((text.key.clone(), codes));
   }

   Ok(compiled)
}

/// Refuses a text with glyphs its font lacks.
pub fn check_glyphs(codes: &[u8], font: &CompiledFont, name: &str, page: &CodePage, at: &str) -> Outcome<()> {
   let used: BTreeSet<u8> = glyphs_of(codes).into_iter().collect();
   let missing: Vec<String> = used
      .difference(&font.codes)
      .map(|&code| page.decode(&[code], None))
      .collect();

   if !missing.is_empty() {
      refuse!(
         "{at}: the font {} has no glyph for {}",
         crate::json::repr_text(name),
         missing.join(", ")
      );
   }

   Ok(())
}

impl FitReport {
   /// Notes a text's measured lines.
   pub fn add(&mut self, key: &str, lines: &[(usize, bool)], box_width: usize) {
      self.checked += 1;

      for (number, &(width, has_placeholders)) in (1..).zip(lines) {
         self.with_placeholders += usize::from(has_placeholders);

         if width > box_width {
            self.over += 1;

            if self.lines.len() < MAX_LISTED {
               self.lines.push(FitLine {
                  key: key.to_string(),
                  line: number,
                  width,
                  box_width,
                  has_placeholders,
               });
            }
         }
      }
   }
}

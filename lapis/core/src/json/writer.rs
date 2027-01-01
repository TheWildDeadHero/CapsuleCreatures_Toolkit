//! Writing JSON in the Python editor's layout: any object or array that fits on one line stays on one line, the rest
//! is indented. A file saved by either editor is byte for byte the same.

use std::fmt::Write;
use std::fs;
use std::path::Path;

use super::value::Json;
use crate::error::{Outcome, StudioError};

/// Lines longer than this (in characters) are broken up.
pub const LINE_WIDTH: usize = 110;

/// Indent per level.
pub const INDENT: &str = "  ";

/// Decimal exponents below this are written in scientific form, as Python does.
const MIN_PLAIN_EXPONENT: i32 = -4;

/// First decimal exponent written in scientific form.
const MAX_PLAIN_EXPONENT: i32 = 16;

/// Formats a value in the compact layout (no trailing newline).
pub fn format(value: &Json) -> String {
   let mut out = String::new();
   write_layout(&mut out, value, 0);
   out
}

/// Formats a value on one line.
pub fn format_flat(value: &Json) -> String {
   let mut out = String::new();
   write_flat(&mut out, value);
   out
}

/// A value on one line with every character beyond ASCII as an escape: how messages show JSON.
pub fn format_ascii(value: &Json) -> String {
   escape_beyond_ascii(&format_flat(value))
}

/// The text layout Python's own JSON writer gave a file (an importer's text tables and fonts): saving in it changes
/// only the lines that were edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
   /// Spaces per level, or none for everything on one line.
   pub indent: Option<usize>,
   /// Whether characters beyond ASCII are written as escapes.
   pub ascii: bool,
}

/// Indents [`Layout::detect`] tries.
const DETECTED_INDENTS: [Option<usize>; 5] = [Some(1), Some(2), Some(3), Some(4), None];

impl Layout {
   /// The layout a file's text was written in, when it is one of these.
   pub fn detect(text: &str, value: &Json) -> Option<Self> {
      let layouts = DETECTED_INDENTS
         .iter()
         .flat_map(|&indent| [false, true].map(|ascii| Self { indent, ascii }));
      layouts
         .into_iter()
         .find(|layout| layout.format(value) + "\n" == text)
   }

   /// Formats a value in the layout (no trailing newline).
   pub fn format(self, value: &Json) -> String {
      let mut out = String::new();

      match self.indent {
         Some(indent) => write_indented(&mut out, value, indent, 0),
         None => write_flat(&mut out, value),
      }

      if self.ascii {
         escape_beyond_ascii(&out)
      } else {
         out
      }
   }
}

/// A value on one line as Python writes JSON by itself: characters beyond ASCII as escapes.
pub fn python_line(value: &Json) -> String {
   Layout {
      indent: None,
      ascii: true,
   }
   .format(value)
}

/// Every entry on a line of its own.
fn write_indented(out: &mut String, value: &Json, indent: usize, level: usize) {
   let (marks, entries): ([char; 2], Vec<(Option<&String>, &Json)>) = match value {
      Json::Object(entries) => (
         ['{', '}'],
         entries.iter().map(|(key, entry)| (Some(key), entry)).collect(),
      ),
      Json::Array(values) => (['[', ']'], values.iter().map(|entry| (None, entry)).collect()),
      _ => return write_flat(out, value),
   };

   if entries.is_empty() {
      out.extend(marks);
      return;
   }

   out.push(marks[0]);

   for (i, (key, entry)) in entries.into_iter().enumerate() {
      out.push_str(if i == 0 { "\n" } else { ",\n" });
      out.push_str(&" ".repeat(indent * (level + 1)));

      if let Some(key) = key {
         write_string(out, key);
         out.push_str(": ");
      }

      write_indented(out, entry, indent, level + 1);
   }

   out.push('\n');
   out.push_str(&" ".repeat(indent * level));
   out.push(marks[1]);
}

/// Text with every character beyond ASCII as `\u` escapes (such characters are only inside strings).
fn escape_beyond_ascii(text: &str) -> String {
   let mut shown = String::with_capacity(text.len());

   for c in text.chars() {
      // The delete character counts as one too.
      if c.is_ascii() && c != '\u{7f}' {
         shown.push(c);
      } else {
         let mut units = [0; 2];

         for unit in c.encode_utf16(&mut units) {
            let _ = write!(shown, "\\u{unit:04x}");
         }
      }
   }

   shown
}

/// Writes a manifest file through a temporary one, so a failed write never leaves half a manifest behind. Missing
/// folders are created.
pub fn save(path: &Path, value: &Json) -> Outcome<()> {
   save_as(path, value, None)
}

/// [`save`] in a file's own layout, if it has one.
pub fn save_as(path: &Path, value: &Json, layout: Option<Layout>) -> Outcome<()> {
   let mut temporary = path.as_os_str().to_owned();
   temporary.push(".tmp");
   let failed = |e: std::io::Error| StudioError::new(format!("{}: {e}", path.display()));

   if let Some(folder) = path.parent() {
      fs::create_dir_all(folder).map_err(failed)?;
   }

   let text = layout.map_or_else(|| format(value), |layout| layout.format(value));
   fs::write(&temporary, text + "\n").map_err(failed)?;
   fs::rename(&temporary, path).map_err(failed)
}

fn write_layout(out: &mut String, value: &Json, level: usize) {
   let flat = format_flat(value);
   let is_container = matches!(value, Json::Array(_) | Json::Object(_));

   if !is_container || flat.chars().count() + INDENT.len() * level <= LINE_WIDTH {
      out.push_str(&flat);
      return;
   }

   let inner = INDENT.repeat(level + 1);
   let outer = INDENT.repeat(level);

   match value {
      Json::Object(entries) => {
         for (i, (key, entry)) in entries.iter().enumerate() {
            out.push_str(if i == 0 { "{\n" } else { ",\n" });
            out.push_str(&inner);
            write_string(out, key);
            out.push_str(": ");
            write_layout(out, entry, level + 1);
         }

         let _ = write!(out, "\n{outer}}}");
      }
      Json::Array(values) => {
         for (i, entry) in values.iter().enumerate() {
            out.push_str(if i == 0 { "[\n" } else { ",\n" });
            out.push_str(&inner);
            write_layout(out, entry, level + 1);
         }

         let _ = write!(out, "\n{outer}]");
      }
      _ => {}
   }
}

fn write_flat(out: &mut String, value: &Json) {
   match value {
      Json::Null => out.push_str("null"),
      Json::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
      Json::Text(text) => write_string(out, text),
      Json::Array(values) => {
         out.push('[');

         for (i, entry) in values.iter().enumerate() {
            out.push_str(if i == 0 { "" } else { ", " });
            write_flat(out, entry);
         }

         out.push(']');
      }
      Json::Object(entries) => {
         out.push('{');

         for (i, (key, entry)) in entries.iter().enumerate() {
            out.push_str(if i == 0 { "" } else { ", " });
            write_string(out, key);
            out.push_str(": ");
            write_flat(out, entry);
         }

         out.push('}');
      }
      number => out.push_str(&number_text(number)),
   }
}

fn write_string(out: &mut String, value: &str) {
   out.push('"');

   for c in value.chars() {
      match c {
         '"' => out.push_str("\\\""),
         '\\' => out.push_str("\\\\"),
         '\n' => out.push_str("\\n"),
         '\r' => out.push_str("\\r"),
         '\t' => out.push_str("\\t"),
         '\u{c}' => out.push_str("\\f"),
         '\u{8}' => out.push_str("\\b"),
         c if c < ' ' => {
            let _ = write!(out, "\\u{:04x}", c as u32);
         }
         c => out.push(c),
      }
   }

   out.push('"');
}

/// A number as Python writes it: the shortest text that reads back the same. Other values give no text.
pub fn number_text(value: &Json) -> String {
   match value {
      Json::Integer(number) => number.to_string(),
      Json::BigInteger(digits) => digits.clone(),
      Json::Decimal(number) => decimal_text(*number),
      _ => String::new(),
   }
}

fn decimal_text(number: f64) -> String {
   if !number.is_finite() {
      return if number.is_nan() {
         "NaN"
      } else if number > 0.0 {
         "Infinity"
      } else {
         "-Infinity"
      }
      .to_string();
   }

   // Rust's scientific form has the shortest digits; they are laid out again by Python's rules.
   let scientific = format!("{number:e}");
   let (mantissa, exponent) = scientific
      .split_once('e')
      .expect("scientific form has an exponent");
   let exponent: i32 = exponent.parse().expect("the exponent is a number");
   let sign = if mantissa.starts_with('-') { "-" } else { "" };
   let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();

   if !(MIN_PLAIN_EXPONENT..MAX_PLAIN_EXPONENT).contains(&exponent) {
      let fraction = if digits.len() > 1 {
         format!(".{}", &digits[1..])
      } else {
         String::new()
      };
      let mark = if exponent < 0 { '-' } else { '+' };
      return format!("{sign}{}{fraction}e{mark}{:02}", &digits[..1], exponent.abs());
   }

   if exponent < 0 {
      return format!(
         "{sign}0.{}{digits}",
         "0".repeat(exponent.unsigned_abs() as usize - 1)
      );
   }

   let whole_length = exponent as usize + 1;
   let padded = format!("{digits:0<whole_length$}");
   let (whole, rest) = padded.split_at(whole_length);
   format!("{sign}{whole}.{}", if rest.is_empty() { "0" } else { rest })
}

/// A number with up to six digits, as Python's "%g" shows it.
pub fn short_number(number: f64) -> String {
   const DIGITS: usize = 6;
   let scientific = format!("{number:.*e}", DIGITS - 1);
   let Some((mantissa, exponent)) = scientific.split_once('e') else {
      return scientific;
   };
   let exponent: i32 = exponent.parse().unwrap_or_default();
   let without_zeros = |text: &str| {
      if text.contains('.') {
         text.trim_end_matches('0').trim_end_matches('.').to_string()
      } else {
         text.to_string()
      }
   };

   if !(MIN_PLAIN_EXPONENT..DIGITS as i32).contains(&exponent) {
      let mark = if exponent < 0 { '-' } else { '+' };
      return format!("{}e{mark}{:02}", without_zeros(mantissa), exponent.abs());
   }

   let decimals = (DIGITS as i32 - 1 - exponent) as usize;
   without_zeros(&format!("{number:.decimals$}"))
}

/// A value as Python's repr() shows it. The compilers' messages quote values this way, so both editors report a
/// broken manifest in the same words.
pub fn repr(value: &Json) -> String {
   match value {
      Json::Null => "None".to_string(),
      Json::Bool(flag) => if *flag { "True" } else { "False" }.to_string(),
      Json::Text(text) => repr_text(text),
      Json::Array(values) => format!("[{}]", values.iter().map(repr).collect::<Vec<_>>().join(", ")),
      Json::Object(entries) => {
         let shown: Vec<String> = entries
            .iter()
            .map(|(key, entry)| format!("{}: {}", repr_text(key), repr(entry)))
            .collect();
         format!("{{{}}}", shown.join(", "))
      }
      number => number_text(number),
   }
}

/// A value as Python's str() shows it: text as it is, anything else as repr() shows it.
pub fn plain(value: &Json) -> String {
   match value {
      Json::Text(text) => text.clone(),
      other => repr(other),
   }
}

/// Text as Python's repr() shows it.
pub fn repr_text(text: &str) -> String {
   let quote = if text.contains('\'') && !text.contains('"') {
      '"'
   } else {
      '\''
   };
   let mut shown = String::from(quote);

   for c in text.chars() {
      match c {
         '\\' => shown.push_str("\\\\"),
         '\n' => shown.push_str("\\n"),
         '\r' => shown.push_str("\\r"),
         '\t' => shown.push_str("\\t"),
         c if c == quote => {
            shown.push('\\');
            shown.push(c);
         }
         c if c < ' ' || c == '\u{7f}' => {
            let _ = write!(shown, "\\x{:02x}", c as u32);
         }
         c if !is_printable(c) => {
            let _ = match c as u32 {
               code @ ..=0xFF => write!(shown, "\\x{code:02x}"),
               code @ ..=0xFFFF => write!(shown, "\\u{code:04x}"),
               code => write!(shown, "\\U{code:08x}"),
            };
         }
         c => shown.push(c),
      }
   }

   shown.push(quote);
   shown
}

/// Whether repr() shows a character as it is: not the ones without a shape, nor spaces besides the plain one.
fn is_printable(c: char) -> bool {
   let is_hidden = matches!(
      c,
      '\u{80}'..='\u{a0}'
         | '\u{ad}'
         | '\u{600}'..='\u{605}'
         | '\u{61c}'
         | '\u{1680}'
         | '\u{180e}'
         | '\u{2000}'..='\u{200f}'
         | '\u{2028}'..='\u{202f}'
         | '\u{205f}'..='\u{206f}'
         | '\u{3000}'
         | '\u{e000}'..='\u{f8ff}'
         | '\u{feff}'
         | '\u{fff0}'..='\u{fffb}'
         | '\u{fffe}'..='\u{ffff}'
         | '\u{e0000}'..
   );
   !is_hidden
}

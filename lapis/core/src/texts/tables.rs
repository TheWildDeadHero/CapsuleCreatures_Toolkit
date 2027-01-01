//! Text tables: a language's texts by key, the box they are shown in and the fonts they are fitted in.

use std::path::{Path, PathBuf};

use super::context::TextContext;
use super::headers::{self, ENCODE_HEADER};
use crate::compilers::assets::includes::{TEXT_TABLE_SCHEMA, Wrap, read_text_table};
use crate::compilers::assets::table_text::{DEFAULT_BOX_LINES, glyphs_of, measure_lines, wrap_codes};
use crate::compilers::controls::{CONTROL_CODES, CONTROLS};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::manifests::reference_key;
use crate::compilers::text_encoder::GLYPH_PREFIX;
use crate::documents::{Document, DocumentRef};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, plain, repr_text};
use crate::refuse;

/// What the controls without arguments of their own do.
const CONTROL_NOTES: [(&str, &str); 2] = [
   ("prompt", "wait for a button, then go on"),
   ("page", "wait for a button, then a new page"),
];

/// The control that scrolls the box a line.
const SCROLL: &str = "scroll";

/// Base of the codes in the engine's header.
const HEX: u32 = 16;

/// Digits of a code in the engine's header.
const CODE_DIGITS: usize = 2;

/// Opens a text table, which keeps its text layout.
pub fn open(path: &Path) -> Outcome<DocumentRef> {
   Document::open_named_keeping_layout(path, TEXT_TABLE_SCHEMA)
}

/// A text of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRow {
   /// Its key.
   pub key: String,
   /// The text.
   pub text: String,
   /// How its lines break.
   pub wrap: String,
   /// The font it is fitted in, when it is not the box's.
   pub font: Option<String>,
}

fn row_of(key: &str, value: &Json) -> Option<TextRow> {
   let wrap = value.get("wrap").map_or(Wrap::DEFAULT.name().to_string(), plain);
   let text = match value {
      Json::Text(text) => text.clone(),
      Json::Object(_) => value.get("text").map_or(String::new(), plain),
      _ => return None,
   };
   Some(TextRow {
      key: key.to_string(),
      text,
      wrap,
      font: value.given("font").map(plain),
   })
}

fn texts(table: &Json) -> Option<&JsonObject> {
   table.get("texts").and_then(Json::as_object)
}

/// The texts of a table.
pub fn rows(table: &Json) -> Vec<TextRow> {
   texts(table)
      .into_iter()
      .flatten()
      .filter_map(|(key, value)| row_of(key, value))
      .collect()
}

fn no_text(key: &str) -> StudioError {
   StudioError::new(format!("the table has no text {}", repr_text(key)))
}

/// A text of a table.
pub fn entry(table: &Json, key: &str) -> Outcome<TextRow> {
   texts(table)
      .and_then(|texts| row_of(key, texts.get(key)?))
      .ok_or_else(|| no_text(key))
}

/// The box of a table; empty when it has none.
pub fn box_of(table: &Json) -> Json {
   table
      .get("box")
      .filter(|own| own.as_object().is_some())
      .cloned()
      .unwrap_or_else(|| Json::object([]))
}

/// The file of one of the table's fonts.
pub fn font_path(table: &Json, file: &Path, name: &str) -> Option<PathBuf> {
   let path = table.get("fonts")?.text(name)?;
   Some(resolved(&file.parent()?.join(path)))
}

fn entry_mut<'a>(table: &'a mut Json, key: &str) -> Outcome<&'a mut Json> {
   table
      .get_mut("texts")
      .and_then(|texts| texts.get_mut(key))
      .ok_or_else(|| no_text(key))
}

fn check(table: &Json, file: &Path) -> Outcome<()> {
   read_text_table(table, file).map(|_| ())
}

/// Sets a text.
pub fn set_text(table: &mut Json, file: &Path, key: &str, text: &str) -> Outcome<()> {
   let entry = entry_mut(table, key)?;

   if entry.as_object().is_some() {
      entry.set("text", text);
   } else {
      *entry = text.into();
   }

   check(table, file)
}

/// Makes a text that is only a string an object, so it can hold more.
fn widen(entry: &mut Json) {
   if entry.as_text().is_some() {
      *entry = Json::object([("text", std::mem::take(entry))]);
   }
}

/// Sets how a text's lines break.
pub fn set_wrap(table: &mut Json, file: &Path, key: &str, wrap: &str) -> Outcome<()> {
   let modes = Wrap::ALL.map(Wrap::name);

   if !modes.contains(&wrap) {
      refuse!("wrap is one of {}", modes.join(", "));
   }

   let entry = entry_mut(table, key)?;

   if entry.as_text().is_some() && wrap == Wrap::DEFAULT.name() {
      return Ok(());
   }

   widen(entry);
   entry.set("wrap", wrap);
   check(table, file)
}

/// Sets the font a text is fitted in; without one it takes the box's.
pub fn set_text_font(table: &mut Json, file: &Path, key: &str, font: Option<&str>) -> Outcome<()> {
   let entry = entry_mut(table, key)?;

   match font {
      None if entry.as_text().is_some() => return Ok(()),
      None => {
         entry.remove("font");
      }
      Some(font) => {
         widen(entry);
         entry.set("font", font);
      }
   }

   check(table, file)
}

/// Adds a text. Other tables of the same language may have its key already.
pub fn add_text(
   table: &mut Json,
   file: &Path,
   key: &str,
   text: &str,
   wrap: Option<&str>,
   taken: &[String],
) -> Outcome<()> {
   reference_key(Some(&key.into()), "asset")?;

   if texts(table).is_some_and(|texts| texts.contains_key(key)) || taken.iter().any(|own| own == key) {
      refuse!("there is a text {} already", repr_text(key));
   }

   let value = match wrap.filter(|wrap| *wrap != Wrap::DEFAULT.name()) {
      None => text.into(),
      Some(wrap) => Json::object([("text", text.into()), ("wrap", wrap.into())]),
   };

   if !table.has("texts") {
      table.set("texts", Json::object([]));
   }

   if let Some(texts) = table.get_mut("texts") {
      texts.set(key, value);
   }

   check(table, file)
}

/// Removes a text.
pub fn remove_text(table: &mut Json, key: &str) -> Outcome<()> {
   entry_mut(table, key)?;

   if let Some(texts) = table.get_mut("texts") {
      texts.remove(key);
   }

   Ok(())
}

/// Gives a text another key; it keeps its place.
pub fn rename_text(table: &mut Json, old: &str, new: &str, taken: &[String]) -> Outcome<()> {
   entry_mut(table, old)?;
   reference_key(Some(&new.into()), "asset")?;
   let is_taken =
      texts(table).is_some_and(|texts| texts.contains_key(new)) || taken.iter().any(|own| own == new);

   if new != old && is_taken {
      refuse!("there is a text {} already", repr_text(new));
   }

   let renamed: JsonObject = texts(table)
      .into_iter()
      .flatten()
      .map(|(key, value)| {
         let key = if key == old { new } else { key };
         (key.to_string(), value.clone())
      })
      .collect();
   table.set("texts", renamed);
   Ok(())
}

/// Sets the box texts are fitted in; what is left out is not in it.
pub fn set_box(
   table: &mut Json,
   file: &Path,
   font: Option<&str>,
   width: Option<i64>,
   lines: Option<i64>,
) -> Outcome<()> {
   let mut text_box = JsonObject::new();

   if let Some(font) = font {
      text_box.insert("font".to_string(), font.into());
   }

   for (key, value) in [("width", width), ("lines", lines)] {
      if let Some(value) = value {
         if value < 0 {
            refuse!("the box's {key} is a number of pixels or lines");
         }

         text_box.insert(key.to_string(), value.into());
      }
   }

   if text_box.is_empty() {
      table.remove("box");
   } else {
      table.set("box", text_box);
   }

   check(table, file)
}

/// Whether a text is a language's code: letters, digits, "-" and "_".
pub fn is_language_code(text: &str) -> bool {
   text.starts_with(|c: char| c.is_ascii_alphanumeric())
      && text
         .chars()
         .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// Sets the table's language; without one its texts count in every language.
pub fn set_language(table: &mut Json, file: &Path, language: Option<&str>) -> Outcome<()> {
   match language.filter(|language| !language.is_empty()) {
      Some(language) if !is_language_code(language) => refuse!(
         "{} is not a language code (letters, digits, - or _)",
         repr_text(language)
      ),
      Some(language) => table.set("language", language),
      None => {
         table.remove("language");
      }
   }

   check(table, file)
}

/// Names a font file for the table's texts, or takes its name out.
pub fn set_font_file(table: &mut Json, file: &Path, name: &str, path: Option<&str>) -> Outcome<()> {
   if !table.has("fonts") {
      table.set("fonts", Json::object([]));
   }

   if let Some(fonts) = table.get_mut("fonts") {
      match path {
         Some(path) => fonts.set(name, crate::assets::asset_tables::posix(path)),
         None => {
            fonts.remove(name);
         }
      }
   }

   check(table, file)
}

/// A line of a text measured against the box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineFit {
   /// The line, from 1.
   pub number: usize,
   /// Its width, pixels.
   pub width: i64,
   /// The box's width.
   pub box_width: i64,
   /// Whether it has a placeholder that counted nothing.
   pub has_placeholders: bool,
   /// The line as written.
   pub text: String,
}

impl LineFit {
   /// Whether it is wider than the box.
   pub fn is_over(&self) -> bool {
      self.width > self.box_width
   }
}

/// A text checked against its box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextFit {
   /// The text.
   pub key: String,
   /// Why it does not compile.
   pub error: Option<String>,
   /// Its codes, broken to the box when it asks for that.
   pub codes: Vec<u8>,
   /// The measured lines of a text with its own breaks.
   pub lines: Vec<LineFit>,
   /// The box's width.
   pub box_width: i64,
   /// The font's file.
   pub font: Option<PathBuf>,
}

impl TextFit {
   /// The lines wider than the box.
   pub fn over(&self) -> impl Iterator<Item = &LineFit> {
      self.lines.iter().filter(|line| line.is_over())
   }
}

/// A text parted where its author ended a line, a page or a screen.
pub fn authored_lines(text: &str) -> Vec<String> {
   let controls = CONTROL_NOTES.iter().map(|(name, _)| *name).chain([SCROLL]);
   let breaks: Vec<String> = controls.map(|name| format!("{{{name}}}")).collect();
   let mut parts = vec![text.to_string()];

   for own in breaks.iter().map(String::as_str).chain(["\n"]) {
      parts = parts
         .iter()
         .flat_map(|part| part.split(own))
         .map(str::to_string)
         .collect();
   }

   parts
}

/// Checks a text of a table: that it compiles, and that its lines fit the box.
pub fn check_text(context: &TextContext, table: &Json, file: &Path, row: &TextRow) -> TextFit {
   let mut fit = TextFit {
      key: row.key.clone(),
      ..TextFit::default()
   };

   if let Err(problem) = measure(context, table, file, row, &mut fit) {
      fit.error = Some(problem.message().to_string());
   }

   fit
}

fn measure(
   context: &TextContext,
   table: &Json,
   file: &Path,
   row: &TextRow,
   fit: &mut TextFit,
) -> Outcome<()> {
   let name = file.file_name().unwrap_or_default().to_string_lossy();
   let at = format!("{name}: {}", row.key);
   fit.codes = context.encode(&row.text, &at)?;
   let text_box = box_of(table);
   let font_name = row.font.clone().or(text_box.given("font").map(plain));
   let Some((font_name, path)) = font_name
      .filter(|_| text_box.is_true())
      .and_then(|name| font_path(table, file, &name).map(|path| (name, path)))
   else {
      return Ok(());
   };
   fit.font = Some(path.clone());
   let font = context
      .font(&path)
      .map_err(|problem| StudioError::new(format!("{at}: {problem}")))?;
   let mut missing = glyphs_of(&fit.codes);
   missing.retain(|code| !font.codes.contains(code));
   missing.sort_unstable();
   missing.dedup();

   if !missing.is_empty() {
      let shown: Vec<String> = missing
         .iter()
         .map(|&code| match context.page.decode(&[code], None) {
            text if text.is_empty() => format!("0x{code:02X}"),
            text => text,
         })
         .collect();
      refuse!(
         "{at}: the font {} has no glyph for {}",
         repr_text(&font_name),
         shown.join(", ")
      );
   }

   let width = text_box.integer("width").unwrap_or(0);
   fit.box_width = width;

   if width <= 0 {
      return Ok(());
   }

   if row.wrap == Wrap::Auto.name() {
      let lines = text_box.integer("lines").unwrap_or(DEFAULT_BOX_LINES);
      fit.codes = wrap_codes(&fit.codes, &font, width, lines);
      return Ok(());
   }

   let measured = measure_lines(&fit.codes, &font, context.field.as_deref())?;
   let mut texts = authored_lines(&row.text);

   if texts.len() != measured.len() {
      texts = vec![String::new(); measured.len()];
   }

   let lines = measured.into_iter().zip(texts).enumerate();
   fit.lines = lines
      .map(|(i, ((pixels, has_placeholders), text))| LineFit {
         number: i + 1,
         width: pixels as i64,
         box_width: width,
         has_placeholders,
         text,
      })
      .collect();
   Ok(())
}

/// How the texts of a table fit its box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableFit {
   /// Texts with their own breaks that were measured.
   pub checked: usize,
   /// Lines wider than the box.
   pub over: usize,
   /// Lines with a placeholder that counted nothing.
   pub with_placeholders: usize,
   /// The texts something is wrong with.
   pub problems: Vec<TextFit>,
}

/// Checks every text of a table.
pub fn check_table(context: &TextContext, table: &Json, file: &Path) -> TableFit {
   let mut found = TableFit::default();

   for row in rows(table) {
      let fit = check_text(context, table, file, &row);
      let over = fit.over().count();
      found.checked += usize::from(!fit.lines.is_empty());
      found.over += over;
      found.with_placeholders += fit.lines.iter().filter(|line| line.has_placeholders).count();

      if fit.error.is_some() || over > 0 {
         found.problems.push(fit);
      }
   }

   found
}

/// A control a text may use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlInfo {
   /// Its name in markup.
   pub name: &'static str,
   /// Its code.
   pub code: u8,
   /// Bytes of each argument.
   pub widths: &'static [usize],
   /// What it does.
   pub description: String,
}

impl ControlInfo {
   /// The control as a text writes it. Arguments that are not given are 0.
   pub fn markup(&self, arguments: &[i64]) -> String {
      if self.widths.is_empty() {
         return format!("{{{}}}", self.name);
      }

      let values: Vec<String> = (0..self.widths.len())
         .map(|i| arguments.get(i).copied().unwrap_or(0).to_string())
         .collect();
      format!("{{{}:{}}}", self.name, values.join(","))
   }
}

/// What the engine's header says about the control of each code.
fn control_descriptions() -> Vec<(u8, String)> {
   let text = headers::text(ENCODE_HEADER);
   let Some(start) = text.find("enum class Control") else {
      return Vec::new();
   };
   let lines = text[start..]
      .lines()
      .skip(1)
      .take_while(|line| !line.trim().starts_with("};"));
   let described = lines.filter_map(|line| {
      let (_, note) = line.split_once(",")?;
      let note = note.trim_start().strip_prefix("///<")?.trim_start();
      let code = u8::from_str_radix(note.get(..CODE_DIGITS)?, HEX).ok()?;
      let (_, description) = note[CODE_DIGITS..].split_once(':')?;
      Some((code, description.trim().trim_end_matches('.').to_string()))
   });
   described.collect()
}

/// The controls a text may use.
pub fn controls() -> Vec<ControlInfo> {
   let descriptions = control_descriptions();
   let own = CONTROLS.iter().map(|&(name, code)| {
      let note = CONTROL_NOTES.iter().find(|(own, _)| *own == name);
      ControlInfo {
         name,
         code,
         widths: &[],
         description: note.map_or("", |(_, note)| note).to_string(),
      }
   });
   let mut coded = CONTROL_CODES.to_vec();
   coded.sort_by_key(|control| control.byte);
   let coded = coded.into_iter().map(|control| {
      let description = descriptions.iter().rev().find(|(code, _)| *code == control.byte);
      ControlInfo {
         name: control.name,
         code: control.byte,
         widths: control.widths,
         description: description.map_or(String::new(), |(_, text)| text.clone()),
      }
   });
   own.chain(coded).collect()
}

/// Every name a text may have between braces: controls, placeholders, "@term" and "#glyph".
pub fn markup_names(context: &TextContext) -> Vec<String> {
   let mut names: Vec<String> = controls()
      .iter()
      .map(|control| control.name.to_string())
      .collect();

   if let Some(field) = &context.field {
      let terms = field.terms.as_ref().and_then(Json::as_object);
      names.extend(field.codes.keys().cloned());
      names.extend(terms.into_iter().flatten().map(|(term, _)| format!("@{term}")));
   }

   names.extend(
      context
         .page
         .names
         .keys()
         .map(|name| format!("{GLYPH_PREFIX}{name}")),
   );
   names
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn parts_lines_at_every_break() {
      assert_eq!(authored_lines("a\nb{page}{scroll}c"), ["a", "b", "", "c"]);
   }

   #[test]
   fn language_codes_begin_with_a_letter_or_digit() {
      assert!(is_language_code("en-US"));
      assert!(!is_language_code("-en"));
      assert!(!is_language_code(""));
   }
}

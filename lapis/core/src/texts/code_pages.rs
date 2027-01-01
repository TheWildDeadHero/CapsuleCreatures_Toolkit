//! A game's code page: which code each character of its texts gets. The project manifest names one per language; a
//! game that names none uses the engine's.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use crate::compilers::font_compiler::{self, Cell};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::text_encoder::{
   CODE_PAGE_SCHEMA, CodePage, MAX_GLYPH_CODE, Markup, composed, default_page, default_page_path,
   expand_terms,
};
use crate::documents::{Document, DocumentRef};
use crate::engine;
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr_text};
use crate::python_text::{BY_PREFIX, whole_number};
use crate::refuse;
use crate::worlds::game_file::{PROJECT_SCHEMA, find_project};

/// Folder of a game that holds its project manifest.
const REFERENCE_FOLDER: &str = "reference";

/// The project manifest's file name.
const PROJECT_FILE: &str = "project.json";

/// Where a game's own code pages go.
pub const PAGE_FOLDER: &str = "data/text";

/// What a code page's file name ends with.
pub const PAGE_SUFFIX: &str = ".codepage.json";

/// Codes in a row of the page's grid.
pub const ROW_CODES: usize = 16;

/// Opens the project manifest a path belongs to.
pub fn open_project(path: &Path) -> Outcome<DocumentRef> {
   let Some(found) = find_project(path) else {
      refuse!(
         "{}: no {REFERENCE_FOLDER}/{PROJECT_FILE} in it or above it",
         path.display()
      );
   };
   Document::open_named(&found, PROJECT_SCHEMA)
}

/// What a project manifest says about its texts.
#[derive(Clone, Debug)]
pub struct TextSettings {
   /// The game's folder.
   pub folder: PathBuf,
   /// The manifest's file name.
   file_name: String,
   section: Json,
}

impl TextSettings {
   /// Reads a project manifest.
   pub fn new(project: &Json, file: &Path) -> Outcome<Self> {
      let file_name = file
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();
      let section = project.given("text").cloned().unwrap_or_else(|| Json::object([]));

      if section.as_object().is_none() {
         refuse!("{file_name}: \"text\" must be an object");
      }

      Ok(Self {
         folder: game_folder(file),
         file_name,
         section,
      })
   }

   /// The settings of an open project.
   pub fn of(project: &Document) -> Outcome<Self> {
      Self::new(&project.data(), project.path())
   }

   /// The language of the game's page, when it has its own.
   pub fn language(&self) -> Option<&str> {
      self
         .section
         .text("language")
         .filter(|language| !language.is_empty())
   }

   /// The file of the game's page, when it has its own.
   pub fn page_path(&self) -> Outcome<Option<PathBuf>> {
      let Some(language) = self.language() else {
         return Ok(None);
      };
      let page = self
         .section
         .get("code_pages")
         .and_then(|pages| pages.text(language));

      match page.filter(|page| !page.is_empty()) {
         Some(page) => Ok(Some(resolved(&self.folder.join(page)))),
         None => refuse!(
            "{}: text.code_pages names no code page for the language {}",
            self.file_name,
            repr_text(language)
         ),
      }
   }

   /// The files of the fixed-width font: the font, then the ones that add glyphs.
   pub fn font_files(&self) -> Outcome<Vec<PathBuf>> {
      let given = self
         .language()
         .and_then(|language| self.section.get("fonts")?.given(language));
      let place = |file: &Json| resolved(&self.folder.join(plain(file)));

      match given {
         None => Ok(vec![engine::default_font()?]),
         Some(Json::Array(files)) => Ok(files.iter().map(place).collect()),
         Some(file) => Ok(vec![place(file)]),
      }
   }

   /// The game's code page.
   pub fn page(&self) -> Outcome<Rc<CodePage>> {
      match self.page_path()? {
         Some(path) => CodePage::load(&path).map(Rc::new),
         None => default_page(),
      }
   }

   /// What is wrong with the font files for a page.
   pub fn font_problem(&self, page: &CodePage) -> Option<String> {
      let compile = || {
         let files = self.font_files()?;
         let Some((first, more)) = files.split_first() else {
            refuse!("the font files do not compile: ");
         };
         let mut glyphs = font_compiler::parse_characters(first)?;

         for file in more {
            font_compiler::merge(&mut glyphs, font_compiler::parse_characters(file)?, file)?;
         }

         font_compiler::layout(&glyphs, page)
      };
      compile().err().map(|problem| problem.message().to_string())
   }

   /// The glyphs the build shows for each code of a page that has one.
   pub fn glyphs(&self, page: &CodePage) -> Outcome<Glyphs> {
      let mut files = self.font_files()?;

      if files.is_empty() {
         files.push(engine::default_font()?);
      }

      glyphs_of(&files, page)
   }
}

/// The glyphs of a fixed-width font, by code.
pub type Glyphs = IndexMap<u8, Cell>;

/// The glyphs font files give the codes of a page. A character drawn twice keeps its first glyph.
pub fn glyphs_of(files: &[PathBuf], page: &CodePage) -> Outcome<Glyphs> {
   let mut drawn = IndexMap::new();

   for file in files {
      for (character, rows) in font_compiler::parse_characters(file)? {
         drawn.entry(character).or_insert(rows);
      }
   }

   let shown = |(&code, character): (&u8, &String)| {
      let rows: &Vec<String> = drawn.get(character)?;
      Some((code, font_compiler::render(rows)))
   };
   Ok(page.characters.iter().filter_map(shown).collect())
}

/// The game's folder, from its project manifest.
pub fn game_folder(project: &Path) -> PathBuf {
   project
      .parent()
      .and_then(Path::parent)
      .unwrap_or(Path::new(""))
      .to_path_buf()
}

/// The text settings of the game a path belongs to.
pub fn settings_for(path: &Path) -> Outcome<Option<TextSettings>> {
   match find_project(path) {
      Some(found) => TextSettings::of(open_project(&found)?.as_ref()).map(Some),
      None => Ok(None),
   }
}

/// The code page of the game a path belongs to; the engine's without a game.
pub fn page_for(path: &Path) -> Outcome<Rc<CodePage>> {
   settings_for(path)?.map_or_else(default_page, |settings| settings.page())
}

/// The code page and the fixed-width font of the game a path belongs to.
pub fn font_for(path: &Path) -> Outcome<(Rc<CodePage>, Glyphs)> {
   match settings_for(path)? {
      Some(settings) => {
         let page = settings.page()?;
         let glyphs = settings.glyphs(&page)?;
         Ok((page, glyphs))
      }
      None => {
         let page = default_page()?;
         let glyphs = glyphs_of(&[engine::default_font()?], &page)?;
         Ok((page, glyphs))
      }
   }
}

/// The code of each cell a line takes; nothing for a character the page lacks.
pub fn cells(page: &CodePage, line: &str) -> Vec<Option<u8>> {
   let pieces = page.pieces(line).into_iter();
   pieces
      .flat_map(|(_, codes)| match codes {
         Some(codes) => codes.into_iter().map(Some).collect(),
         None => vec![None],
      })
      .collect()
}

/// The characters of a text the page lacks, once each.
pub fn unmapped(page: &CodePage, text: &str) -> Vec<String> {
   let mut found: Vec<String> = Vec::new();

   for (piece, codes) in text.split('\n').flat_map(|line| page.pieces(line)) {
      if codes.is_none() && !found.contains(&piece) {
         found.push(piece);
      }
   }

   found
}

/// A text without its markup, with its terms written out where they can be.
pub fn without_markup(text: &str) -> String {
   let expanded = expand_terms(text, "text", Markup::NONE.terms).unwrap_or_else(|_| text.to_string());
   let mut plain = String::new();
   let mut rest = expanded.as_str();

   while let Some(open) = rest.find('{') {
      let after = &rest[open + 1..];

      match after.find(['{', '}']) {
         Some(end) if after[end..].starts_with('}') => {
            plain.push_str(&rest[..open]);
            rest = &after[end + 1..];
         }
         _ => {
            plain.push_str(&rest[..=open]);
            rest = after;
         }
      }
   }

   plain + rest
}

/// A code as a user writes it: "0x80" or "128".
pub fn parse_code(text: &str) -> Outcome<u8> {
   let Some(number) = whole_number(text, BY_PREFIX) else {
      refuse!("a code is a number such as 0x80 or 128, got {}", repr_text(text));
   };

   match u8::try_from(number) {
      Ok(code) if code <= MAX_GLYPH_CODE => Ok(code),
      _ => refuse!("codes go from 0x00 to 0x{MAX_GLYPH_CODE:02X}"),
   }
}

/// A code as a manifest writes it.
pub fn code_key(code: u8) -> String {
   format!("0x{code:02X}")
}

fn check(data: &Json) -> Outcome<CodePage> {
   CodePage::new(data, &data.get("id").map_or("code page".to_string(), plain))
}

/// The number a manifest's key names.
fn code_of_key(key: &str) -> Option<i128> {
   whole_number(key, BY_PREFIX)
}

fn code_of_value(value: Option<&Json>) -> Option<i128> {
   match value? {
      Json::Text(text) => code_of_key(text),
      Json::Decimal(number) => Some(*number as i128),
      value => value
         .as_integer()
         .or(value.as_bool().map(i64::from))
         .map(i128::from),
   }
}

/// Takes the character of a code out of a page. Tells whether there was one.
fn take_out(data: &mut Json, code: u8) -> bool {
   let code = i128::from(code);

   if let Some(single) = data.get_mut("map").and_then(Json::as_object_mut) {
      let key = single.keys().find(|key| code_of_key(key) == Some(code)).cloned();

      if let Some(key) = key {
         single.shift_remove(&key);
         return true;
      }
   }

   let Some(ranges) = data.list_mut("ranges") else {
      return false;
   };

   for place in 0..ranges.len() {
      let range = &ranges[place];
      let (Some(first), Some(characters)) = (code_of_value(range.get("first")), range.text("chars")) else {
         continue;
      };
      let characters: Vec<char> = characters.chars().collect();
      let Some(at) = usize::try_from(code - first)
         .ok()
         .filter(|&at| at < characters.len())
      else {
         continue;
      };
      let part = |first: i128, characters: &[char]| {
         (!characters.is_empty()).then(|| {
            Json::object([
               ("first", format!("0x{first:02X}").into()),
               ("chars", characters.iter().collect::<String>().into()),
            ])
         })
      };
      let parts = [
         part(first, &characters[..at]),
         part(code + 1, &characters[at + 1..]),
      ];
      ranges.splice(place..=place, parts.into_iter().flatten());
      return true;
   }

   false
}

/// Gives a code of a page a character.
pub fn set_code(data: &mut Json, code: u8, character: &str) -> Outcome<()> {
   take_out(data, code);

   if !data.has("map") {
      data.set("map", Json::object([]));
   }

   if let Some(single) = data.get_mut("map").and_then(Json::as_object_mut) {
      single.insert(code_key(code), composed(character).into());
      single.sort_by_cached_key(|key, _| code_of_key(key).unwrap_or(0));
   }

   check(data).map(|_| ())
}

/// Leaves a code of a page without a character.
pub fn unset_code(data: &mut Json, code: u8) -> Outcome<()> {
   if !take_out(data, code) {
      refuse!("code {} has no character", code_key(code));
   }

   check(data).map(|_| ())
}

/// Makes text the page lacks encode as other text; without a target that ends.
pub fn set_alias(data: &mut Json, text: &str, target: Option<&str>) -> Outcome<()> {
   let text = composed(text);

   if !data.has("aliases") {
      data.set("aliases", Json::object([]));
   }

   if let Some(aliases) = data.get_mut("aliases").and_then(Json::as_object_mut) {
      match target {
         Some(target) => {
            aliases.insert(text, composed(target).into());
         }
         None if aliases.shift_remove(&text).is_none() => refuse!("{} has no alias", repr_text(&text)),
         None => {}
      }
   }

   check(data).map(|_| ())
}

/// Opens a game's own code page.
pub fn open_page(project: &Document) -> Outcome<DocumentRef> {
   match TextSettings::of(project)?.page_path()? {
      Some(path) => Document::open_named(&path, CODE_PAGE_SCHEMA),
      None => {
         refuse!("the game uses the engine's default code page; give it its own first (text codepage import)")
      }
   }
}

/// Gives a game its own code page: a copy of a page file (the engine's when there is none), named in the project
/// manifest. Gives the copy's path.
pub fn import_page(
   project: &mut Json,
   project_file: &Path,
   source: Option<&Path>,
   language: Option<&str>,
   replace: bool,
) -> Outcome<PathBuf> {
   let source = source.map_or_else(default_page_path, |source| Ok(source.to_path_buf()))?;
   let page = json::load(&source).ok().filter(|page| page.as_object().is_some());
   let Some(mut page) = page else {
      refuse!("cannot read {} as JSON", source.display());
   };
   let own = check(&page)?.id;
   let language = language
      .filter(|language| !language.is_empty())
      .map_or(own, str::to_string);

   if !project.has("text") {
      project.set("text", Json::object([]));
   }

   let Some(text) = project.get_mut("text").filter(|text| text.as_object().is_some()) else {
      refuse!("the project's \"text\" must be an object");
   };

   if !text.has("code_pages") {
      text.set("code_pages", Json::object([]));
   }

   if let Some(known) = text
      .get("code_pages")
      .and_then(|pages| pages.get(&language))
      .filter(|_| !replace)
   {
      refuse!(
         "the project already has a code page for {} ({}); replace it to import another",
         repr_text(&language),
         plain(known)
      );
   }

   let relative = format!("{PAGE_FOLDER}/{language}{PAGE_SUFFIX}");
   let path = game_folder(project_file).join(&relative);
   page.set("id", language.as_str());
   json::save(&path, &page)?;

   if let Some(pages) = text.get_mut("code_pages") {
      pages.set(&language, relative);
   }

   text.set("language", language);
   Ok(path)
}

/// The page as lines of a grid, 16 codes each.
pub fn grid(page: &CodePage) -> Vec<String> {
   let columns: Vec<String> = (0..ROW_CODES).map(|column| format!("{column:X}")).collect();
   let mut lines = vec![format!("     {}", columns.join(" "))];

   for row in (0..=usize::from(MAX_GLYPH_CODE)).step_by(ROW_CODES) {
      let shown: Vec<&str> = (row..row + ROW_CODES)
         .map(|code| match u8::try_from(code) {
            Ok(code) if code <= MAX_GLYPH_CODE => page.characters.get(&code).map_or(".", String::as_str),
            _ => " ",
         })
         .collect();
      lines.push(format!("{row:02X}   {}", shown.join(" ")));
   }

   lines
}

/// The page's aliases: each with the text it encodes as.
pub fn aliases(page: &CodePage) -> Vec<(String, String)> {
   let mapped: Vec<&String> = page.characters.values().collect();
   let aliases = page.aliases.iter().filter(|(text, _)| !mapped.contains(text));
   aliases
      .map(|(text, codes)| (text.clone(), page.decode(codes, None)))
      .collect()
}

/// The Unicode name of a character; empty when it has none.
pub fn character_name(character: char) -> String {
   unicode_names2::name(character).map_or(String::new(), |name| name.to_string())
}

/// The numbers of a text's characters: "U+0041+U+0301".
pub fn code_points(text: &str) -> String {
   let points: Vec<String> = text.chars().map(|c| format!("U+{:04X}", u32::from(c))).collect();
   points.join("+")
}

/// A character with its number and its name, for messages.
pub fn character_label(text: &str) -> String {
   let mut characters = text.chars();
   let name = match (characters.next(), characters.next()) {
      (Some(only), None) => character_name(only),
      _ => String::new(),
   };
   let gap = if name.is_empty() { "" } else { ", " };
   format!("{} ({}{gap}{name})", repr_text(text), code_points(text))
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn takes_markup_out() {
      assert_eq!(without_markup("a {b}c {d {e} }"), "a c {d  }");
      assert_eq!(without_markup("{"), "{");
   }

   #[test]
   fn parts_a_range_around_a_code() {
      let mut page = json::parse(r#"{"ranges": [{"first": "0x20", "chars": "abc"}]}"#).expect("valid");
      assert!(take_out(&mut page, 0x21));
      assert_eq!(
         repr_of(&page),
         "0x20:a 0x22:c",
         "the characters around it keep their codes"
      );
   }

   fn repr_of(page: &Json) -> String {
      let part = |range: &Json| {
         format!(
            "{}:{}",
            range.text("first").unwrap_or_default(),
            range.text("chars").unwrap_or_default()
         )
      };
      page
         .entries("ranges")
         .iter()
         .map(part)
         .collect::<Vec<_>>()
         .join(" ")
   }
}

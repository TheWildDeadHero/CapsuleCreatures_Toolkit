//! Encodes text to the 8-bit codes of a language's code page. Every compiler that writes text does it here.
//!
//! Codes 0x00-0xF9 are glyphs; the ones above are the reserved codes below. Text is composed (NFC) and matched
//! longest first. In markup, `{name}` is a placeholder, `{prompt}`, `{page}` and `{control:a,b}` are controls,
//! `{#name}` is a named glyph of the page and `{@concept}` or `{@concept:many}` a term.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::canonical_combining_class;

use super::controls::{CONTROL_CODES, CONTROLS, control_codes};
use super::manifests::shown;
use crate::engine;
pub use crate::error::system_reason;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr, repr_text};
use crate::python_text::whole_number;
use crate::refuse;

/// Schema of a code page.
pub const CODE_PAGE_SCHEMA: &str = "capsule.codepage/1";

/// Highest glyph code.
pub const MAX_GLYPH_CODE: u8 = 0xF9;

/// Most glyphs a font holds.
pub const MAX_FONT_GLYPHS: usize = MAX_GLYPH_CODE as usize + 1;

/// Wait for a button, then go on.
pub const CODE_PROMPT: u8 = 0xFA;

/// Wait for a button, then clear the box.
pub const CODE_PAGE_BREAK: u8 = 0xFB;

/// The next code names a control.
pub const CODE_CONTROL: u8 = 0xFC;

/// The next code names a placeholder's argument.
pub const CODE_PLACEHOLDER: u8 = 0xFD;

/// Go on in the next row.
pub const CODE_NEWLINE: u8 = 0xFE;

/// End of the text.
pub const CODE_END: u8 = 0xFF;

/// Code every page gives the space.
pub const CODE_SPACE: u8 = 0x20;

/// Code every page gives the digit 0; the others follow it.
pub const CODE_DIGIT_ZERO: u8 = 0x30;

/// First argument of a game's own placeholders.
pub const FIRST_FIELD_ARGUMENT: u8 = 0x80;

/// Highest argument of a game's own placeholders.
const LAST_FIELD_ARGUMENT: u8 = 0xFE;

/// Most placeholders of its own a game declares.
pub const MAX_FIELD_PLACEHOLDERS: usize = (LAST_FIELD_ARGUMENT - FIRST_FIELD_ARGUMENT) as usize + 1;

/// Most codes one of a game's own placeholders is replaced by.
pub const MAX_PLACEHOLDER_CODES: usize = 24;

/// Most glyphs a font may have when text goes on background 3.
pub const BG3_MAX_FONT_GLYPHS: usize = 96;

/// Placeholders of battle texts, in the order of their arguments (from 0).
pub const BATTLE_PLACEHOLDERS: [&str; 9] = [
   "user", "target", "move", "value", "stat", "party", "passive", "item", "status",
];

/// Keys a code page may have.
const KEYS: [&str; 8] = [
   "schema", "id", "name", "ranges", "map", "aliases", "names", "editor",
];

/// Keys of a range of codes.
const RANGE_KEYS: [&str; 2] = ["first", "chars"];

/// The digits every page maps.
const DIGITS: &str = "0123456789";

/// Base of codes in a manifest, which begin with [`HEX_PREFIX`].
const HEX: u32 = 16;

/// Beginning of a code written as text.
const HEX_PREFIX: &str = "0x";

/// Begins a markup item.
pub const MARKUP_OPEN: char = '{';

/// Ends a markup item.
pub const MARKUP_CLOSE: char = '}';

/// Begins a named glyph in markup.
pub const GLYPH_PREFIX: char = '#';

/// Begins a term in markup.
const TERM_HEAD: &str = "{@";

/// Parts a term's form, or a control's arguments, from its name.
const PART_SEPARATOR: char = ':';

/// The forms of a term: the one used when none is named, and the one for many.
pub const TERM_FORMS: [&str; 2] = ["one", "many"];

/// Shown for a glyph code no character has.
const UNMAPPED: &str = "\u{fffd}";

/// The engine's own code page, relative to the checkout.
const DEFAULT_PAGE: &str = "assets/text/ascii.codepage.json";

/// Placeholder names with the arguments they encode to.
pub type Placeholders = IndexMap<String, u8>;

/// What a text may hold besides characters.
#[derive(Clone, Copy, Debug)]
pub struct Markup<'a> {
   /// Placeholders allowed here.
   pub allowed: &'a [&'a str],
   /// Every placeholder there is; nothing for the battle ones.
   pub known: Option<&'a Placeholders>,
   /// Terms, each a text or an object of forms.
   pub terms: Option<&'a Json>,
   /// Whether controls are allowed.
   pub controls: bool,
}

impl<'a> Markup<'a> {
   /// Terms and named glyphs only.
   pub const NONE: Markup<'static> = Markup {
      allowed: &[],
      known: None,
      terms: None,
      controls: false,
   };

   /// A battle text with some of the battle placeholders.
   pub fn battle(allowed: &'a [&'a str], terms: Option<&'a Json>) -> Self {
      Self {
         allowed,
         terms,
         ..Markup::NONE
      }
   }

   fn argument(&self, name: &str) -> Option<u8> {
      match self.known {
         Some(known) => known.get(name).copied(),
         None => BATTLE_PLACEHOLDERS
            .iter()
            .position(|&own| own == name)
            .map(|at| at as u8),
      }
   }
}

/// One language's code page: characters and their glyph codes.
#[derive(Clone, Debug)]
pub struct CodePage {
   /// The language.
   pub id: String,
   /// Shown name.
   pub name: String,
   /// Where it came from, for messages.
   pub origin: String,
   /// The file it was read from.
   pub path: Option<PathBuf>,
   /// The character of each code, by code.
   pub characters: BTreeMap<u8, String>,
   /// The codes of each named glyph.
   pub names: IndexMap<String, Vec<u8>>,
   /// What each alias, a text no code has, encodes to.
   pub aliases: IndexMap<String, Vec<u8>>,
   /// What each text (a character or an alias) encodes to.
   table: HashMap<String, Vec<u8>>,
   /// Most characters of a text in the table.
   longest: usize,
}

/// A code of a manifest: "0x41" or a number.
fn read_code(value: Option<&Json>, at: &str) -> Outcome<u8> {
   let number = match value {
      Some(Json::Integer(number)) => Some(i128::from(*number)),
      Some(Json::Text(text)) if text.to_lowercase().starts_with(HEX_PREFIX) => whole_number(text, HEX),
      _ => None,
   };

   match number.and_then(|number| u8::try_from(number).ok()) {
      Some(code) if code <= MAX_GLYPH_CODE => Ok(code),
      _ => refuse!(
         "{at}: code {} must be 0x00-0x{MAX_GLYPH_CODE:02X} (\"0x..\" or a number)",
         shown(value)
      ),
   }
}

/// A character of a manifest: composed text without a line end.
fn read_character<'a>(value: Option<&'a Json>, at: &str) -> Outcome<&'a str> {
   let Some(text) = value.and_then(Json::as_text).filter(|text| !text.is_empty()) else {
      refuse!("{at}: a character must be a non-empty string");
   };
   check_character(text, at)?;
   Ok(text)
}

fn check_character(text: &str, at: &str) -> Outcome<()> {
   if composed(text) != text {
      refuse!("{at}: character {} is not NFC-normalised", repr_text(text));
   }

   if text.contains('\n') {
      refuse!("{at}: the newline is not a character (it is always 0x{CODE_NEWLINE:02X})");
   }

   Ok(())
}

/// Text in its composed form, as the encoder sees it.
pub fn composed(text: &str) -> String {
   text.nfc().collect()
}

/// Whether a text is a lower-case identifier.
fn is_identifier(text: &str) -> bool {
   text.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') && text.chars().all(is_identifier_part)
}

fn is_identifier_part(c: char) -> bool {
   c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
}

/// Whether a text can name a placeholder: a lower-case identifier, with one more part after a colon at most.
pub fn is_placeholder_name(text: &str) -> bool {
   match text.split_once(PART_SEPARATOR) {
      Some((name, part)) => is_identifier(name) && !part.is_empty() && part.chars().all(is_identifier_part),
      None => is_identifier(text),
   }
}

/// Sorted names, as messages list them.
fn listed<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
   let mut names: Vec<&str> = names.into_iter().collect();
   names.sort_unstable();
   names.join(", ")
}

/// The characters at a position: one, with the combining marks after it.
fn grapheme(text: &[char], at: usize) -> String {
   let marks = text[at + 1..]
      .iter()
      .take_while(|&&c| canonical_combining_class(c) != 0)
      .count();
   text[at..=at + marks].iter().collect()
}

impl CodePage {
   /// Checks a code page manifest and builds its tables. The origin (its file) begins the messages.
   pub fn new(data: &Json, origin: &str) -> Outcome<Self> {
      let Some(entries) = data.as_object() else {
         refuse!("{origin}: a code page is a JSON object");
      };
      let mut unknown: Vec<&str> = entries
         .keys()
         .map(String::as_str)
         .filter(|key| !KEYS.contains(key))
         .collect();
      unknown.sort_unstable();

      if !unknown.is_empty() {
         refuse!("{origin}: unknown keys {}", repr(&Json::array(unknown)));
      }

      if data.text("schema") != Some(CODE_PAGE_SCHEMA) {
         refuse!("{origin}: schema must be '{CODE_PAGE_SCHEMA}'");
      }

      let Some(id) = data.text("id").filter(|id| !id.is_empty()) else {
         refuse!("{origin}: needs an id (the language)");
      };
      let mut page = Self {
         id: id.to_string(),
         name: match data.get("name") {
            Some(Json::Text(name)) => name.clone(),
            Some(other) => repr(other),
            None => id.to_string(),
         },
         origin: origin.to_string(),
         path: None,
         characters: BTreeMap::new(),
         names: IndexMap::new(),
         aliases: IndexMap::new(),
         table: HashMap::new(),
         longest: 0,
      };
      page.read_ranges(data)?;
      page.read_map(data)?;
      page.check_required()?;
      page.longest = page
         .table
         .keys()
         .map(|text| text.chars().count())
         .max()
         .unwrap_or(0);
      page.read_aliases(data)?;
      page.read_names(data)?;
      Ok(page)
   }

   /// Reads a code page file.
   pub fn load(path: &Path) -> Outcome<Self> {
      let shown = path.display();
      let text = std::fs::read_to_string(path).map_err(|e| {
         StudioError::new(format!(
            "{shown}: cannot read the code page ({})",
            system_reason(&e)
         ))
      })?;
      let data = json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: invalid JSON ({e})")))?;
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let mut page = Self::new(&data, &name)?;
      page.path = Some(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
      Ok(page)
   }

   fn read_ranges(&mut self, data: &Json) -> Outcome<()> {
      let origin = self.origin.clone();
      let ranges = match data.get("ranges") {
         None => return Ok(()),
         Some(Json::Array(ranges)) => ranges,
         Some(_) => refuse!("{origin}: ranges is a list"),
      };

      for (i, range) in ranges.iter().enumerate() {
         let at = format!("{origin}: ranges[{i}]");
         let known_keys = range
            .as_object()
            .is_some_and(|keys| keys.keys().all(|key| RANGE_KEYS.contains(&key.as_str())));
         let Some(characters) = range.text("chars").filter(|_| known_keys) else {
            refuse!("{at}: {{\"first\": \"0x..\", \"chars\": \"...\"}}");
         };
         let first = read_code(range.get("first"), &at)?;

         for (k, character) in characters.chars().enumerate() {
            let number = Json::from(usize::from(first) + k);
            let code = read_code(Some(&number), &format!("{at} character {k}"))?;
            let character = character.to_string();
            check_character(&character, &at)?;
            self.add(code, &character, &at)?;
         }
      }

      Ok(())
   }

   fn read_map(&mut self, data: &Json) -> Outcome<()> {
      let origin = self.origin.clone();
      let map = match data.get("map") {
         None => return Ok(()),
         Some(Json::Object(map)) => map,
         Some(_) => refuse!("{origin}: map is an object of code -> character"),
      };

      for (key, character) in map {
         let at = format!("{origin}: map {key}");
         let code = read_code(Some(&Json::from(key.as_str())), &format!("{origin}: map"))?;
         self.add(code, read_character(Some(character), &at)?, &at)?;
      }

      Ok(())
   }

   /// Every page has the space and the digits where the engine prints them.
   fn check_required(&self) -> Outcome<()> {
      let has = |character: &str, code: u8| self.table.get(character).is_some_and(|codes| *codes == [code]);
      let origin = &self.origin;

      if !has(" ", CODE_SPACE) {
         refuse!("{origin}: the space must be code 0x{CODE_SPACE:02X}");
      }

      for (digit, code) in DIGITS.chars().zip(CODE_DIGIT_ZERO..) {
         if !has(&digit.to_string(), code) {
            refuse!("{origin}: the digit '{digit}' must be code 0x{code:02X}");
         }
      }

      Ok(())
   }

   fn read_aliases(&mut self, data: &Json) -> Outcome<()> {
      let origin = &self.origin;
      let aliases = match data.get("aliases") {
         None => return Ok(()),
         Some(Json::Object(aliases)) => aliases,
         Some(_) => refuse!("{origin}: aliases is an object of text -> mapped text"),
      };
      let mut folded = IndexMap::new();

      for (source, target) in aliases {
         let at = format!("{origin}: alias {}", repr_text(source));
         let key = Json::from(source.as_str());
         read_character(Some(&key), &at)?;

         if self.table.contains_key(source) {
            refuse!("{at}: the character is mapped itself");
         }

         let codes = self.plain_codes(read_character(Some(target), &at)?, &at)?;
         folded.insert(source.clone(), codes);
      }

      let longest = folded.keys().map(|text| text.chars().count()).max();
      self.longest = self.longest.max(longest.unwrap_or(0));
      self
         .table
         .extend(folded.iter().map(|(text, codes)| (text.clone(), codes.clone())));
      self.aliases = folded;
      Ok(())
   }

   fn read_names(&mut self, data: &Json) -> Outcome<()> {
      let origin = &self.origin;
      let names = match data.get("names") {
         None => return Ok(()),
         Some(Json::Object(names)) => names,
         Some(_) => refuse!("{origin}: names is an object of name -> [codes]"),
      };

      for (name, codes) in names {
         let at = format!("{origin}: name {}", repr_text(name));

         if !is_identifier(name) {
            refuse!("{at}: a glyph name is a lower-case identifier");
         }

         let Some(codes) = codes.as_array().filter(|codes| !codes.is_empty()) else {
            refuse!("{at}: a list of codes");
         };
         let codes: Outcome<Vec<u8>> = codes.iter().map(|code| read_code(Some(code), &at)).collect();
         self.names.insert(name.clone(), codes?);
      }

      Ok(())
   }

   fn add(&mut self, code: u8, character: &str, at: &str) -> Outcome<()> {
      let quoted = repr_text(character);

      if let Some(known) = self.characters.get(&code) {
         refuse!(
            "{at}: code 0x{code:02X} is given twice ({} and {quoted})",
            repr_text(known)
         );
      }

      if let Some(known) = self.table.get(character) {
         refuse!(
            "{at}: character {quoted} is given twice (0x{:02X} and 0x{code:02X})",
            known[0]
         );
      }

      self.characters.insert(code, character.to_string());
      self.table.insert(character.to_string(), vec![code]);
      Ok(())
   }

   /// The codes of one character, alias or mapped text.
   pub fn codes_of(&self, text: &str) -> Option<&[u8]> {
      self.table.get(text).map(Vec::as_slice)
   }

   /// The longest text of the table at a position: its codes and its length.
   fn find(&self, text: &[char], at: usize) -> Option<(&[u8], usize)> {
      let longest = self.longest.min(text.len() - at);
      (1..=longest).rev().find_map(|length| {
         let part: String = text[at..at + length].iter().collect();
         self.codes_of(&part).map(|codes| (codes, length))
      })
   }

   fn find_or_refuse(&self, text: &[char], at: usize, place: &str) -> Outcome<(&[u8], usize)> {
      match self.find(text, at) {
         Some(found) => Ok(found),
         None => refuse!(
            "{place}: character {} is not in the code page {}",
            repr_text(&grapheme(text, at)),
            repr_text(&self.id)
         ),
      }
   }

   /// The codes of composed text without markup and line ends.
   fn plain_codes(&self, text: &str, place: &str) -> Outcome<Vec<u8>> {
      let text: Vec<char> = text.chars().collect();
      let mut codes = Vec::new();
      let mut at = 0;

      while at < text.len() {
         let (found, length) = self.find_or_refuse(&text, at, place)?;
         codes.extend_from_slice(found);
         at += length;
      }

      Ok(codes)
   }

   /// A line parted as the encoder reads it: each part with its codes, or a character the page lacks.
   pub fn pieces(&self, line: &str) -> Vec<(String, Option<Vec<u8>>)> {
      let line: Vec<char> = composed(line).chars().collect();
      let mut pieces = Vec::new();
      let mut at = 0;

      while at < line.len() {
         let (piece, codes) = match self.find(&line, at) {
            Some((codes, length)) => (line[at..at + length].iter().collect(), Some(codes.to_vec())),
            None => (grapheme(&line, at), None),
         };
         at += piece.chars().count();
         pieces.push((piece, codes));
      }

      pieces
   }

   /// The codes of characters: the glyphs the page's font must have.
   pub fn glyph_codes(&self) -> Vec<u8> {
      self.characters.keys().copied().collect()
   }

   /// The codes of named glyphs no character has.
   pub fn named_codes(&self) -> Vec<u8> {
      let named: BTreeSet<u8> = self.names.values().flatten().copied().collect();
      named
         .into_iter()
         .filter(|code| !self.characters.contains_key(code))
         .collect()
   }

   /// The lowest code a font for this page covers, and how many codes from there.
   pub fn font_span(&self) -> (u8, usize) {
      let codes = || self.glyph_codes().into_iter().chain(self.named_codes());
      let first = codes().min().unwrap_or(0);
      let last = codes().max().unwrap_or(0);
      (first, usize::from(last - first) + 1)
   }

   /// The characters of a text this page cannot encode, each once. Line ends and braces count as known.
   pub fn missing(&self, text: &str) -> Vec<String> {
      let text: Vec<char> = composed(text).chars().collect();
      let mut missing = Vec::new();
      let mut at = 0;

      while at < text.len() {
         if matches!(text[at], '\n' | MARKUP_OPEN | MARKUP_CLOSE) {
            at += 1;
         } else if let Some((_, length)) = self.find(&text, at) {
            at += length;
         } else {
            let character = grapheme(&text, at);
            at += character.chars().count();

            if !missing.contains(&character) {
               missing.push(character);
            }
         }
      }

      missing
   }

   /// Encodes a manifest's text, which must be a string. See [`CodePage::encode_text`].
   pub fn encode(&self, text: Option<&Json>, place: &str, markup: Option<&Markup>) -> Outcome<Vec<u8>> {
      match text.and_then(Json::as_text) {
         Some(text) => self.encode_text(text, place, markup),
         None => refuse!("{place}: text must be a string"),
      }
   }

   /// Encodes a text, ending with [`CODE_END`]. Without markup, braces are plain characters.
   pub fn encode_text(&self, text: &str, place: &str, markup: Option<&Markup>) -> Outcome<Vec<u8>> {
      let mut text = composed(text);

      if let Some(markup) = markup {
         text = expand_terms(&text, place, markup.terms)?;
      }

      let text: Vec<char> = text.chars().collect();
      let mut codes = Vec::with_capacity(text.len() + 1);
      let mut at = 0;

      while at < text.len() {
         if let Some(markup) = markup.filter(|_| text[at] == MARKUP_OPEN) {
            let length = text[at..].iter().position(|&c| c == MARKUP_CLOSE);
            let name: String =
               length.map_or(String::new(), |length| text[at + 1..at + length].iter().collect());
            codes.extend(self.markup_codes(&name, place, markup)?);
            at += length.unwrap_or(0) + 1;
         } else if text[at] == '\n' {
            codes.push(CODE_NEWLINE);
            at += 1;
         } else {
            let (found, length) = self.find_or_refuse(&text, at, place)?;
            codes.extend_from_slice(found);
            at += length;
         }
      }

      codes.push(CODE_END);
      Ok(codes)
   }

   /// The codes of what stands between a pair of braces.
   fn markup_codes(&self, name: &str, place: &str, markup: &Markup) -> Outcome<Vec<u8>> {
      if markup.controls
         && let Some((_, code)) = CONTROLS.iter().find(|(own, _)| *own == name)
      {
         return Ok(vec![*code]);
      }

      if let Some(glyph) = name.strip_prefix(GLYPH_PREFIX) {
         return match self.names.get(glyph) {
            Some(codes) => Ok(codes.clone()),
            None => {
               let known = listed(self.names.keys().map(String::as_str));
               let known = if known.is_empty() { "none" } else { &known };
               refuse!(
                  "{place}: unknown glyph {{{name}}} (the code page {} names {known})",
                  repr_text(&self.id)
               )
            }
         };
      }

      let argument = markup.argument(name);
      let (base, arguments) = name.split_once(PART_SEPARATOR).unwrap_or((name, ""));

      if markup.controls
         && argument.is_none()
         && let Some(control) = CONTROL_CODES.iter().find(|control| control.name == base)
      {
         return control_codes(control, arguments, place);
      }

      match argument.filter(|_| markup.allowed.contains(&name)) {
         Some(argument) => Ok(vec![CODE_PLACEHOLDER, argument]),
         None => {
            let mut allowed = markup.allowed.to_vec();
            allowed.sort_unstable();
            allowed.dedup();
            let braced: Vec<String> = allowed.iter().map(|name| format!("{{{name}}}")).collect();
            let what = if argument.is_some() {
               "placeholder"
            } else {
               "unknown placeholder"
            };
            let hint = if braced.is_empty() {
               " (no placeholders here)".to_string()
            } else {
               format!(" (available: {})", braced.join(", "))
            };
            refuse!("{place}: {what} {{{name}}} is not available here{hint}")
         }
      }
   }

   /// Encodes a text of the field (a script's message, a location's name): the game's own placeholders and the
   /// controls are allowed.
   pub fn encode_field(
      &self,
      text: Option<&Json>,
      place: &str,
      field: &Placeholders,
      terms: Option<&Json>,
   ) -> Outcome<Vec<u8>> {
      let allowed: Vec<&str> = field.keys().map(String::as_str).collect();
      let markup = Markup {
         allowed: &allowed,
         known: Some(field),
         terms,
         controls: true,
      };
      self.encode(text, place, Some(&markup))
   }

   /// The text of some codes, for previews: placeholders by name (or argument), controls with arguments left out.
   pub fn decode(&self, codes: &[u8], field: Option<&Placeholders>) -> String {
      let name_of = |argument: u8| {
         let own = field.and_then(|field| field.iter().rev().find(|(_, own)| **own == argument));
         let battle = || {
            BATTLE_PLACEHOLDERS
               .get(usize::from(argument))
               .map(ToString::to_string)
         };
         own.map(|(name, _)| name.clone())
            .or_else(battle)
            .unwrap_or_else(|| format!("{argument:02X}"))
      };
      let mut text = String::new();
      let mut rest = codes.iter().copied();

      while let Some(code) = rest.next().filter(|&code| code != CODE_END) {
         match code {
            CODE_NEWLINE => text.push('\n'),
            CODE_PLACEHOLDER => {
               let name = name_of(rest.next().unwrap_or(CODE_END));
               text.push_str(&format!("{{{name}}}"));
            }
            CODE_CONTROL => {
               let byte = rest.next().unwrap_or(CODE_END);
               let control = CONTROL_CODES.iter().find(|control| control.byte == byte);
               (0..control.map_or(0, |control| control.argument_bytes())).for_each(|_| {
                  rest.next();
               });
            }
            CODE_PROMPT => text.push_str("{prompt}"),
            CODE_PAGE_BREAK => text.push_str("{page}"),
            _ => text.push_str(self.characters.get(&code).map_or(UNMAPPED, String::as_str)),
         }
      }

      text
   }
}

/// Replaces the terms of a composed text.
pub fn expand_terms(text: &str, place: &str, terms: Option<&Json>) -> Outcome<String> {
   let mut expanded = String::new();
   let mut rest = text;

   while let Some(start) = rest.find(TERM_HEAD) {
      let term_text = &rest[start..];
      let Some(end) = term_text.find(MARKUP_CLOSE) else {
         refuse!("{place}: term {} has no closing brace", repr_text(term_text));
      };
      let (concept, form) = term_text[TERM_HEAD.len()..end]
         .split_once(PART_SEPARATOR)
         .unwrap_or((&term_text[TERM_HEAD.len()..end], ""));
      let form = if form.is_empty() { TERM_FORMS[0] } else { form };
      let Some(term) = terms.and_then(|terms| terms.given(concept)) else {
         let has_terms = terms
            .and_then(Json::as_object)
            .is_some_and(|terms| !terms.is_empty());
         let hint = if has_terms { "" } else { " (no terms here)" };
         refuse!("{place}: unknown term {{@{concept}}}{hint}");
      };

      if !TERM_FORMS.contains(&form) {
         refuse!(
            "{place}: term {{@{concept}:{form}}}: the form is one of {}",
            TERM_FORMS.join(", ")
         );
      }

      let value = match term {
         Json::Text(value) => (form == TERM_FORMS[0]).then_some(value.as_str()),
         other => other.text(form),
      };
      let Some(value) = value else {
         refuse!("{place}: term {{@{concept}}} has no '{form}' form");
      };
      expanded.push_str(&rest[..start]);
      expanded.push_str(&composed(value));
      rest = &term_text[end + MARKUP_CLOSE.len_utf8()..];
   }

   expanded.push_str(rest);
   Ok(expanded)
}

/// The arguments of a game's own placeholders, in the order it declares them.
pub fn field_placeholders(names: &[Json], place: &str) -> Outcome<Placeholders> {
   let mut arguments = Placeholders::new();

   for value in names {
      let Some(name) = value.as_text().filter(|name| is_placeholder_name(name)) else {
         refuse!(
            "{place}: placeholder name {} must be a lower-case identifier",
            repr(value)
         );
      };

      if CONTROLS.iter().any(|(own, _)| *own == name)
         || CONTROL_CODES.iter().any(|control| control.name == name)
      {
         let reserved = [
            listed(CONTROLS.iter().map(|(own, _)| *own)),
            listed(CONTROL_CODES.iter().map(|control| control.name)),
         ];
         refuse!(
            "{place}: {{{name}}} is a control ({} are reserved)",
            reserved.join(", ")
         );
      }

      if arguments.contains_key(name) {
         refuse!("{place}: placeholder {{{name}}} is declared twice");
      }

      if arguments.len() == MAX_FIELD_PLACEHOLDERS {
         refuse!("{place}: at most {MAX_FIELD_PLACEHOLDERS} field placeholders");
      }

      let argument = FIRST_FIELD_ARGUMENT + arguments.len() as u8;
      arguments.insert(name.to_string(), argument);
   }

   Ok(arguments)
}

thread_local! {
   /// The engine's own page, with the file it was read from.
   static DEFAULT: RefCell<Option<Rc<CodePage>>> = const { RefCell::new(None) };
}

/// The file of the engine's own code page.
pub fn default_page_path() -> Outcome<PathBuf> {
   Ok(engine::root()?.join(DEFAULT_PAGE))
}

/// The engine's own code page (printable ASCII).
pub fn default_page() -> Outcome<Rc<CodePage>> {
   let path = default_page_path()?;

   if let Some(page) = DEFAULT.with_borrow(Clone::clone)
      && page.path.as_ref() == Some(&path)
   {
      return Ok(page);
   }

   let mut page = CodePage::load(&path)?;
   page.path = Some(path);
   let page = Rc::new(page);
   DEFAULT.set(Some(page.clone()));
   Ok(page)
}

//! Reading JSON text.

use std::fs;
use std::path::Path;

use super::value::{Json, JsonObject};
use crate::error::{Outcome, StudioError, system_message};
use crate::refuse;

/// Deepest nesting read: a damaged file cannot exhaust the stack.
const MAX_DEPTH: usize = 256;

/// Digits of a `\u` escape.
const ESCAPE_DIGITS: usize = 4;

/// Base of a `\u` escape's digits.
const HEX: u32 = 16;

/// First of the code units that begin a pair.
const HIGH_SURROGATE: u32 = 0xD800;

/// First of the code units that end a pair.
const LOW_SURROGATE: u32 = 0xDC00;

/// First code unit after the ones that end a pair.
const AFTER_SURROGATES: u32 = 0xE000;

/// Bits of a character each unit of a pair carries.
const SURROGATE_BITS: u32 = 10;

/// First character written as a pair.
const FIRST_PAIRED: u32 = 0x10000;

/// A mark some editors put before the text.
const BYTE_ORDER_MARK: char = '\u{FEFF}';

/// Parses JSON text.
pub fn parse(text: &str) -> Outcome<Json> {
   let mut reader = Reader { text, at: 0 };

   if text.starts_with(BYTE_ORDER_MARK) {
      return Err(reader.error("Unexpected UTF-8 BOM (decode using utf-8-sig)"));
   }

   let value = reader.value(0)?;
   reader.skip_space();

   if reader.at < text.len() {
      return Err(reader.error("Extra data"));
   }

   Ok(value)
}

/// Reads a manifest file, which must hold an object.
pub fn load(path: &Path) -> Outcome<Json> {
   let value = load_any(path)?;

   if value.as_object().is_none() {
      refuse!("{}: expected an object", path.display());
   }

   Ok(value)
}

/// Reads a file of which the caller checks what it holds: any value is taken.
pub fn load_any(path: &Path) -> Outcome<Json> {
   let text = fs::read_to_string(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
   parse(&text)
}

struct Reader<'a> {
   text: &'a str,
   at: usize,
}

impl Reader<'_> {
   fn error(&self, what: &str) -> StudioError {
      self.error_at(self.at, what)
   }

   fn error_at(&self, at: usize, what: &str) -> StudioError {
      let before = &self.text[..at];
      let line = before.matches('\n').count() + 1;
      let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
      StudioError::new(format!(
         "{what}: line {line} column {column} (char {})",
         before.chars().count()
      ))
   }

   fn peek(&self) -> Option<u8> {
      self.text.as_bytes().get(self.at).copied()
   }

   fn take(&mut self, wanted: u8) -> bool {
      let found = self.peek() == Some(wanted);
      self.at += usize::from(found);
      found
   }

   fn skip_space(&mut self) {
      while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
         self.at += 1;
      }
   }

   fn value(&mut self, depth: usize) -> Outcome<Json> {
      self.skip_space();

      if depth > MAX_DEPTH {
         return Err(self.error("Nested too deeply"));
      }

      match self.peek() {
         Some(b'{') => self.object(depth),
         Some(b'[') => self.array(depth),
         Some(b'"') => Ok(Json::Text(self.string()?)),
         Some(b'-' | b'0'..=b'9') => self.number(),
         _ => self.word(),
      }
   }

   fn word(&mut self) -> Outcome<Json> {
      let words = [
         ("null", Json::Null),
         ("true", Json::Bool(true)),
         ("false", Json::Bool(false)),
         ("NaN", Json::Decimal(f64::NAN)),
         ("Infinity", Json::Decimal(f64::INFINITY)),
         ("-Infinity", Json::Decimal(f64::NEG_INFINITY)),
      ];

      for (word, value) in words {
         if self.text[self.at..].starts_with(word) {
            self.at += word.len();
            return Ok(value);
         }
      }

      Err(self.error("Expecting value"))
   }

   fn object(&mut self, depth: usize) -> Outcome<Json> {
      let mut entries = JsonObject::new();
      self.at += 1;
      self.skip_space();

      if self.take(b'}') {
         return Ok(Json::Object(entries));
      }

      loop {
         self.skip_space();

         if self.peek() != Some(b'"') {
            return Err(self.error("Expecting property name enclosed in double quotes"));
         }

         let key = self.string()?;
         self.skip_space();

         if !self.take(b':') {
            return Err(self.error("Expecting ':' delimiter"));
         }

         // A key given twice keeps its first place and its last value, as in the Python editor.
         let value = self.value(depth + 1)?;
         entries.insert(key, value);
         self.skip_space();

         if self.take(b'}') {
            return Ok(Json::Object(entries));
         }

         self.comma(b'}', "object")?;
      }
   }

   fn array(&mut self, depth: usize) -> Outcome<Json> {
      let mut values = Vec::new();
      self.at += 1;
      self.skip_space();

      if self.take(b']') {
         return Ok(Json::Array(values));
      }

      loop {
         values.push(self.value(depth + 1)?);
         self.skip_space();

         if self.take(b']') {
            return Ok(Json::Array(values));
         }

         self.comma(b']', "array")?;
      }
   }

   /// Reads the comma between two entries, which the end of them must not follow.
   fn comma(&mut self, end: u8, what: &str) -> Outcome<()> {
      let at = self.at;

      if !self.take(b',') {
         return Err(self.error("Expecting ',' delimiter"));
      }

      self.skip_space();

      if self.peek() == Some(end) {
         return Err(self.error_at(at, &format!("Illegal trailing comma before end of {what}")));
      }

      Ok(())
   }

   fn digits(&mut self) -> usize {
      let start = self.at;

      while matches!(self.peek(), Some(b'0'..=b'9')) {
         self.at += 1;
      }

      self.at - start
   }

   /// Reads a number as far as it goes: what follows it is wrong by itself.
   fn number(&mut self) -> Outcome<Json> {
      let start = self.at;
      self.take(b'-');

      if !self.take(b'0') && self.digits() == 0 {
         self.at = start;
         return self.word();
      }

      let has_fraction = self.part_of_number(|reader| reader.take(b'.'));
      let has_exponent = self.part_of_number(|reader| {
         let is_exponent = reader.take(b'e') || reader.take(b'E');
         let _ = is_exponent && (reader.take(b'+') || reader.take(b'-'));
         is_exponent
      });
      let is_decimal = has_fraction || has_exponent;
      let token = &self.text[start..self.at];

      if is_decimal {
         return token
            .parse()
            .map(Json::Decimal)
            .map_err(|_| self.error("Expecting value"));
      }

      Ok(token
         .parse()
         .map_or_else(|_| Json::BigInteger(token.to_string()), Json::Integer))
   }

   /// Reads a mark and the digits after it, or nothing when either is missing.
   fn part_of_number(&mut self, mark: impl Fn(&mut Self) -> bool) -> bool {
      let start = self.at;
      let is_found = mark(self) && self.digits() > 0;

      if !is_found {
         self.at = start;
      }

      is_found
   }

   fn string(&mut self) -> Outcome<String> {
      let mut text = String::new();
      let start = self.at;
      let unterminated = |reader: &Self| reader.error_at(start, "Unterminated string starting at");
      self.at += 1;

      loop {
         let rest = &self.text[self.at..];
         let plain = rest.find(|c: char| c == '"' || c == '\\' || c < ' ');
         let Some(length) = plain else {
            return Err(unterminated(self));
         };
         text.push_str(&rest[..length]);
         self.at += length;

         if self.take(b'"') {
            return Ok(text);
         }

         if !self.take(b'\\') {
            return Err(self.error("Invalid control character at"));
         }

         if self.peek().is_none() {
            return Err(unterminated(self));
         }

         text.push(self.escape()?);
      }
   }

   fn escape(&mut self) -> Outcome<char> {
      let mark = self.peek();
      let start = self.at - 1;
      self.at += usize::from(mark.is_some_and(|c| c.is_ascii()));

      Ok(match mark {
         Some(b'"') => '"',
         Some(b'\\') => '\\',
         Some(b'/') => '/',
         Some(b'b') => '\u{8}',
         Some(b'f') => '\u{c}',
         Some(b'n') => '\n',
         Some(b'r') => '\r',
         Some(b't') => '\t',
         Some(b'u') => return self.unicode_escape(),
         _ => return Err(self.error_at(start, "Invalid \\escape")),
      })
   }

   fn unicode_escape(&mut self) -> Outcome<char> {
      let first = self.hex_unit()?;
      let mut code = first;

      if (HIGH_SURROGATE..LOW_SURROGATE).contains(&first) && self.text[self.at..].starts_with("\\u") {
         self.at += "\\u".len();
         let second = self.hex_unit()?;

         if (LOW_SURROGATE..AFTER_SURROGATES).contains(&second) {
            code = FIRST_PAIRED + ((first - HIGH_SURROGATE) << SURROGATE_BITS) + (second - LOW_SURROGATE);
         }
      }

      char::from_u32(code).ok_or_else(|| self.error("Half of a surrogate pair"))
   }

   fn hex_unit(&mut self) -> Outcome<u32> {
      let digits = self.text.get(self.at..self.at + ESCAPE_DIGITS);
      let valid = digits.filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()));
      let code = valid.and_then(|d| u32::from_str_radix(d, HEX).ok());
      self.at += if code.is_some() { ESCAPE_DIGITS } else { 0 };
      code.ok_or_else(|| self.error_at(self.at - 1, "Invalid \\uXXXX escape"))
   }
}

//! What every section of a battle's compiler uses: checks of values, fractions, names and texts.

use std::rc::Rc;

use indexmap::IndexMap;

use crate::compilers::manifests::asset_key;
use crate::compilers::text_encoder::{self, BATTLE_PLACEHOLDERS, CodePage, Markup, Placeholders};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::python_text::{is_space, stripped};
use crate::refuse;

/// The highest number of one byte.
pub const U8_MAX: i64 = 0xFF;

/// The highest number of two bytes.
pub const U16_MAX: i64 = 0xFFFF;

/// The highest number of two bytes with a sign.
pub const I16_MAX: i64 = 0x7FFF;

/// "None" in one byte.
pub const NONE8: i64 = 0xFF;

/// "None" in two bytes.
pub const NONE16: i64 = 0xFFFF;

/// A factor of 1.
pub const Q8_ONE: i64 = 256;

/// The highest factor.
const Q8_MAX: i64 = 0x7FFF;

/// All of something, in percent.
pub const PERCENT: i64 = 100;

/// The lowest number of one byte with a sign.
pub const I8_MIN: i64 = -0x80;

/// The highest number of one byte with a sign.
pub const I8_MAX: i64 = 0x7F;

/// The largest denominator a decimal becomes.
const MAX_DENOMINATOR: i128 = 4096;

/// Decimals smaller than two to this power are 0 as a fraction.
const SMALLEST_EXPONENT: i32 = -60;

/// The bits of a decimal's digits.
const MANTISSA_BITS: i32 = 52;

/// Base of decimals.
const DECIMAL: i128 = 10;

/// A value a node does not have.
const NOTHING: &Json = &Json::Null;

/// A part of a node; `null` when it has none.
pub fn part<'a>(node: &'a Json, key: &str) -> &'a Json {
   node.get(key).unwrap_or(NOTHING)
}

/// A number of a compiled record; 0 when it has none.
pub fn number(record: &Json, key: &str) -> i64 {
   record.integer(key).unwrap_or_default()
}

/// Whether a compiled record says yes to something.
pub fn is_true(record: &Json, key: &str) -> bool {
   record.get(key).and_then(Json::as_bool).unwrap_or_default()
}

/// The name of an entry or record.
pub fn name_of(record: &Json) -> &str {
   record.text("name").unwrap_or_default()
}

/// The names of entries.
pub fn names_of(records: &[Json]) -> Vec<&str> {
   records.iter().map(name_of).collect()
}

/// How a message shows a value in running text: a text as it is, anything else as the engine's compilers print it.
pub fn plain(value: Option<&Json>) -> String {
   match value {
      None => repr(NOTHING),
      Some(Json::Text(text)) => text.clone(),
      Some(other) => repr(other),
   }
}

/// The names of entries of the game's own lists, as messages show them.
pub fn plain_names(entries: &[Json]) -> String {
   joined(entries.iter().map(|entry| plain(entry.get("name"))), "")
}

/// Whether a value counts as given and not empty.
pub fn is_filled(value: Option<&Json>) -> bool {
   match value {
      None | Some(Json::Null) => false,
      Some(Json::Bool(given)) => *given,
      Some(Json::Integer(number)) => *number != 0,
      Some(Json::Decimal(number)) => *number != 0.0,
      Some(Json::Text(text)) => !text.is_empty(),
      Some(Json::Array(values)) => !values.is_empty(),
      Some(Json::Object(entries)) => !entries.is_empty(),
      Some(_) => true,
   }
}

/// The position of a text in a list of words.
pub fn position<T: AsRef<str>>(words: &[T], value: Option<&Json>) -> Option<usize> {
   let text = value?.as_text()?;
   words.iter().position(|word| word.as_ref() == text)
}

/// Names with commas between them, or a word when there are none.
pub fn joined<T: AsRef<str>>(names: impl IntoIterator<Item = T>, otherwise: &str) -> String {
   let mut out = String::new();

   for (index, name) in names.into_iter().enumerate() {
      if index > 0 {
         out.push_str(", ");
      }

      out.push_str(name.as_ref());
   }

   if out.is_empty() {
      otherwise.to_string()
   } else {
      out
   }
}

/// Names as an array.
pub fn names_from(names: &[String]) -> Json {
   Json::array(names.iter().map(String::as_str))
}

/// Refuses anything but an object with known keys.
pub fn check_keys(value: &Json, allowed: &[&str], at: &str) -> Outcome<()> {
   let Some(entries) = value.as_object() else {
      refuse!("{at}: must be an object");
   };
   let mut unknown: Vec<&str> = entries
      .keys()
      .map(String::as_str)
      .filter(|key| !allowed.contains(key))
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!("{at}: unknown key(s) {}", unknown.join(", "));
   }

   Ok(())
}

/// A whole number inside a range.
pub fn integer(value: &Json, lowest: i64, highest: i64, at: &str) -> Outcome<i64> {
   match value.as_integer() {
      Some(number) if (lowest..=highest).contains(&number) => Ok(number),
      _ => Err(StudioError::new(format!(
         "{at}: must be an integer {lowest}-{highest}, got {}",
         repr(value)
      ))),
   }
}

/// A whole number inside a range, or a default when the key is missing.
pub fn integer_or(from: &Json, key: &str, missing: i64, range: (i64, i64), at: &str) -> Outcome<i64> {
   integer(from.get(key).unwrap_or(&missing.into()), range.0, range.1, at)
}

/// True or false, or a default when the key is missing.
pub fn flag_or(from: &Json, key: &str, missing: bool, at: &str) -> Outcome<bool> {
   let found = from.get(key).map_or(Some(missing), Json::as_bool);
   found.ok_or_else(|| StudioError::new(format!("{at}.{key}: true or false")))
}

/// The nearest fraction with a small denominator.
fn nearest_fraction(value: f64) -> (i64, i64) {
   let bits = value.to_bits();
   let exponent = ((bits >> MANTISSA_BITS) & 0x7FF) as i32 - 1023;

   if exponent < SMALLEST_EXPONENT {
      return (0, 1);
   }

   let digits = i128::from((bits & ((1 << MANTISSA_BITS) - 1)) | (1 << MANTISSA_BITS));
   let shift = MANTISSA_BITS - exponent;
   let (above, below) = if shift >= 0 {
      (digits, 1_i128 << shift)
   } else {
      (digits << (-shift).min(64), 1)
   };
   let divisor = greatest_divisor(above, below);
   let (above, below) = (above / divisor, below / divisor);
   let sign = if value < 0.0 { -1 } else { 1 };
   let signed = |n: i128, d: i128| {
      let wide = i64::try_from(n).unwrap_or(i64::MAX);
      (sign * wide, d as i64)
   };

   if below <= MAX_DENOMINATOR {
      return signed(above, below);
   }

   // The best one is a convergent of the continued fraction, or lies between the last two.
   let (mut p0, mut q0, mut p1, mut q1) = (0, 1, 1, 0);
   let (mut n, mut d) = (above, below);

   loop {
      let a = n / d;
      let q2 = q0 + a * q1;

      if q2 > MAX_DENOMINATOR {
         break;
      }

      (p0, q0, p1, q1) = (p1, q1, p0 + a * p1, q2);
      (n, d) = (d, n - a * d);
   }

   let k = (MAX_DENOMINATOR - q0) / q1;
   let between = (p0 + k * p1, q0 + k * q1);
   let distance = |p: i128, q: i128| ((p * below - above * q).abs(), q);
   let (near, far) = (distance(p1, q1), distance(between.0, between.1));

   if near.0 * far.1 <= far.0 * near.1 {
      signed(p1, q1)
   } else {
      signed(between.0, between.1)
   }
}

/// The greatest number that divides both.
fn greatest_divisor(a: i128, b: i128) -> i128 {
   if b == 0 {
      a.max(1)
   } else {
      greatest_divisor(b, a % b)
   }
}

/// Digits as a number, when they are nothing else.
fn digits(text: &str) -> Option<i128> {
   let is_number = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
   text.parse().ok().filter(|_| is_number)
}

/// The fraction a text such as `1/8` or `30%` means.
fn text_fraction(text: &str) -> Option<(i64, i64)> {
   let trim = |part: &str| part.trim_matches(is_space).to_string();
   let small = |n: i128, d: i128| Some((i64::try_from(n).ok()?, i64::try_from(d).ok()?));

   if let Some((above, below)) = text.split_once('/') {
      let (above, below) = (digits(&trim(above))?, digits(&trim(below))?);
      return small(above, below).filter(|_| below > 0);
   }

   let number = trim(trim(text).strip_suffix('%')?);
   let (whole, part) = match number.split_once('.') {
      Some((whole, part)) => (digits(whole)?, part),
      None => (digits(&number)?, "0"),
   };
   let unit = DECIMAL.checked_pow(part.len() as u32)?;
   let above = whole.checked_mul(unit)?.checked_add(digits(part)?)?;
   let below = unit.checked_mul(PERCENT.into())?;
   let divisor = greatest_divisor(above, below);
   small(above / divisor, below / divisor)
}

/// A fraction: a whole number, a decimal, `"1/8"` or `"30%"`.
pub fn fraction(value: &Json, at: &str) -> Outcome<(i64, i64)> {
   let found = match value {
      Json::Bool(_) => refuse!("{at}: expected a fraction"),
      Json::Integer(number) => Some((*number, 1)),
      Json::Decimal(number) => Some(nearest_fraction(*number)),
      Json::Text(text) => text_fraction(text),
      _ => None,
   };
   found.ok_or_else(|| {
      StudioError::new(format!(
         "{at}: expected a fraction like \"1/8\", \"30%\" or 0.125, got {}",
         repr(value)
      ))
   })
}

/// A fraction as a factor: 256 for 1.
pub fn q8(value: &Json, at: &str) -> Outcome<i64> {
   q8_within(value, at, (0, Q8_MAX))
}

/// A fraction as a factor inside a range.
pub fn q8_within(value: &Json, at: &str, range: (i64, i64)) -> Outcome<i64> {
   let (above, below) = fraction(value, at)?;
   let (above, below) = (i128::from(above), i128::from(below));
   let factor = (above * i128::from(Q8_ONE) * 2 + below).div_euclid(below * 2);

   match i64::try_from(factor) {
      Ok(factor) if (range.0..=range.1).contains(&factor) => Ok(factor),
      _ => refuse!("{at}: {} is out of range", repr(value)),
   }
}

/// Odds: `[n, m]` or a fraction, at most 1.
pub fn odds(value: &Json, at: &str) -> Outcome<(i64, i64)> {
   odds_up_to(value, at, U16_MAX)
}

/// Odds with a largest denominator.
pub fn odds_up_to(value: &Json, at: &str, highest: i64) -> Outcome<(i64, i64)> {
   let (above, below) = match value.as_array().map(Vec::as_slice) {
      Some([above, below]) => (integer(above, 0, highest, at)?, integer(below, 1, highest, at)?),
      _ => fraction(value, at)?,
   };

   if below > highest || above > below {
      refuse!(
         "{at}: odds {} must be at most 1 with a denominator up to {highest}",
         repr(value)
      );
   }

   Ok((above, below))
}

/// Two numbers as an array.
pub fn pair(values: (i64, i64)) -> Json {
   Json::array([values.0, values.1])
}

/// The two numbers of an array.
pub fn pair_of(value: &Json) -> (i64, i64) {
   let at = |index: usize| {
      let item = value.as_array().and_then(|items| items.get(index));
      item.and_then(Json::as_integer).unwrap_or_default()
   };
   (at(0), at(1))
}

/// A name as a C++ constant.
pub fn constant_name(name: &str) -> String {
   let mut out = String::new();

   for c in name.chars() {
      if c.is_ascii_alphanumeric() {
         out.push(c.to_ascii_uppercase());
      } else if !out.ends_with('_') {
         out.push('_');
      }
   }

   let trimmed = out.trim_matches('_');

   if trimmed.is_empty() || trimmed.starts_with(|c: char| c.is_ascii_digit()) {
      format!("_{trimmed}")
   } else {
      trimmed.to_string()
   }
}

/// Whether a text is a lower-case identifier.
pub fn is_lower_name(name: &str) -> bool {
   name.starts_with(|c: char| c.is_ascii_lowercase())
      && name
         .chars()
         .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The numbers of a list's names.
#[derive(Clone, Debug, Default)]
pub struct Names {
   /// What one of them is called in messages.
   kind: &'static str,
   /// The numbers.
   pub index: IndexMap<String, i64>,
}

impl Names {
   /// Numbers the entries of a list. Each needs a name of its own.
   pub fn new(kind: &'static str, entries: &[Json], at: &str, first: i64) -> Outcome<Self> {
      let mut index = IndexMap::new();

      for (position, entry) in entries.iter().enumerate() {
         let Some(name) = entry.text("name").filter(|name| !stripped(name).is_empty()) else {
            refuse!("{at}[{position}]: needs a name");
         };

         if index.contains_key(name) {
            refuse!("{at}[{position}]: duplicate {kind} {}", repr_text(name));
         }

         index.insert(name.to_string(), first + position as i64);
      }

      Ok(Self { kind, index })
   }

   /// The number of a name.
   pub fn find(&self, name: &Json, at: &str) -> Outcome<i64> {
      let found = name.as_text().and_then(|name| self.index.get(name));
      match found {
         Some(number) => Ok(*number),
         None => refuse!("{at}: unknown {} {}", self.kind, repr(name)),
      }
   }

   /// The name of a number.
   pub fn name_of(&self, number: i64) -> &str {
      let found = self.index.iter().find(|(_, own)| **own == number);
      found.map_or("", |(name, _)| name)
   }
}

/// The word that stands for the current list item instead of an asset.
const LIST_ITEM: &str = "$item";

/// The key of [`LIST_ITEM`].
const LIST_ITEM_KEY: i64 = 0xFFFF_FFFF;

/// The key of an asset written as `namespace:NAME`.
pub fn reference_key(reference: &Json, at: &str) -> Outcome<i64> {
   if reference.as_text() == Some(LIST_ITEM) {
      return Ok(LIST_ITEM_KEY);
   }

   match reference.as_text().and_then(|text| text.split_once(':')) {
      Some((name_space, name)) => Ok(asset_key(name_space, name, at)?.into()),
      None => refuse!(
         "{at}: asset reference must be 'namespace:NAME', got {}",
         repr(reference)
      ),
   }
}

/// The names of a battle's lists.
#[derive(Clone, Debug, Default)]
pub struct Lookups {
   /// Its types.
   pub types: Names,
   /// Its move categories.
   pub categories: Names,
   /// Its statuses, from 1.
   pub statuses: Names,
   /// Its weathers.
   pub weathers: Names,
   /// Its moves.
   pub moves: Names,
   /// Its passives.
   pub passives: Names,
   /// Its items, from 1.
   pub items: Names,
   /// Its traits.
   pub traits: Names,
   /// Its formats.
   pub formats: Names,
   /// Its presenters.
   pub presenters: Names,
   /// Its parties.
   pub parties: Names,
   /// Its stages.
   pub stages: Names,
}

/// Encodes a battle's texts.
#[derive(Clone)]
pub struct Texts {
   /// The code page.
   pub page: Rc<CodePage>,
   /// The words of the battle's terms.
   pub terms: Option<Json>,
   /// The game's own placeholders.
   pub field: Option<Placeholders>,
}

impl Texts {
   /// The codes of a text that knows only some placeholders.
   pub fn encode(&self, text: &Json, at: &str, placeholders: &[&str]) -> Outcome<Vec<u8>> {
      let markup = Markup {
         allowed: placeholders,
         known: None,
         terms: None,
         controls: false,
      };
      self.page.encode(Some(text), at, Some(&markup))
   }

   /// The codes of a text of the engine: it knows the battle's terms and the game's placeholders too.
   pub fn encode_with_terms(&self, text: &Json, at: &str, placeholders: &[&str]) -> Outcome<Vec<u8>> {
      let Some(field) = &self.field else {
         let markup = Markup {
            allowed: placeholders,
            known: None,
            terms: self.terms.as_ref(),
            controls: false,
         };
         return self.page.encode(Some(text), at, Some(&markup));
      };
      let mut known: Placeholders = BATTLE_PLACEHOLDERS
         .iter()
         .enumerate()
         .map(|(code, name)| (name.to_string(), code as u8))
         .collect();
      known.extend(field.iter().map(|(name, code)| (name.clone(), *code)));
      let allowed: Vec<&str> = placeholders
         .iter()
         .copied()
         .chain(field.keys().map(String::as_str))
         .collect();
      let markup = Markup {
         allowed: &allowed,
         known: Some(&known),
         terms: self.terms.as_ref(),
         controls: false,
      };
      self.page.encode(Some(text), at, Some(&markup))
   }

   /// The codes of a text without placeholders, as a value.
   pub fn text(&self, text: &Json, at: &str) -> Outcome<Json> {
      Ok(codes(&self.encode(text, at, &[])?))
   }

   /// The codes of a text of the engine without placeholders, as a value.
   pub fn term_text(&self, text: &Json, at: &str) -> Outcome<Json> {
      Ok(codes(&self.encode_with_terms(text, at, &[])?))
   }
}

/// Codes as an array.
pub fn codes(codes: &[u8]) -> Json {
   Json::array(codes.iter().map(|code| i64::from(*code)))
}

/// The page most games use.
pub fn default_page() -> Outcome<Rc<CodePage>> {
   text_encoder::default_page()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_fractions() {
      let read = |value: Json| fraction(&value, "here").ok();
      assert_eq!(read(0.125.into()), Some((1, 8)));
      assert_eq!(read(0.3.into()), Some((3, 10)));
      assert_eq!(read((1.0 / 3.0).into()), Some((1, 3)));
      assert_eq!(read(1e-30.into()), Some((0, 1)));
      assert_eq!(read(" 3 / 8 ".into()), Some((3, 8)));
      assert_eq!(read("12.5%".into()), Some((1, 8)));
      assert_eq!(read("1/0".into()), None);
      assert_eq!(read("x".into()), None);
   }

   #[test]
   fn makes_constant_names() {
      assert_eq!(constant_name("Fire Punch!"), "FIRE_PUNCH");
      assert_eq!(constant_name("3rd"), "_3RD");
      assert_eq!(constant_name("?"), "_");
   }
}

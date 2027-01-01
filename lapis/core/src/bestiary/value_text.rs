//! An entry's values as text: how tables show them and how they are typed.

use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::python_text::{stripped, whole_number};
use crate::refuse;

/// The text for none: no species, no names.
pub const NONE_TEXT: &str = "-";

/// Between names.
const SEPARATOR: char = ',';

/// Between the flags of one item of a list.
const FLAG_SEPARATOR: char = '+';

/// The base that a number's prefix names.
const BY_PREFIX: u32 = 0;

/// A whole number of any size.
pub(super) fn number(text: &str) -> Option<Json> {
   let number = whole_number(text, BY_PREFIX)?;
   Some(i64::try_from(number).map_or_else(|_| Json::BigInteger(number.to_string()), Json::Integer))
}

fn split_at(text: &str, separator: char) -> Vec<String> {
   if ["", NONE_TEXT].contains(&stripped(text)) {
      return Vec::new();
   }

   let names = text
      .split(separator)
      .map(stripped)
      .filter(|name| !name.is_empty());
   names.map(str::to_string).collect()
}

/// The names of "a, b"; an empty text and "-" name none.
pub fn split_names(text: &str) -> Vec<String> {
   split_at(text, SEPARATOR)
}

fn single(kind: Option<&str>, text: &str) -> Outcome<Json> {
   match kind {
      Some("number") => {
         number(text).ok_or_else(|| StudioError::new(format!("a number, got {}", repr_text(text))))
      }
      Some("flags") => {
         let separator = if text.contains(FLAG_SEPARATOR) {
            FLAG_SEPARATOR
         } else {
            SEPARATOR
         };
         Ok(Json::array(split_at(text, separator)))
      }
      _ => Ok(stripped(text).into()),
   }
}

/// A value typed for a parameter: a number, a text as it is, a name, flags as "a, b", a list as "1, 2" (of flags:
/// "a+b, c").
pub fn parse_value(parameter: &Json, text: &str) -> Outcome<Json> {
   match parameter.text("kind") {
      Some("text") => Ok(text.into()),
      Some("list") => {
         let of = parameter.text("of");
         let item = |item: &String| match of {
            Some("flags") => Ok(Json::array(split_at(item, FLAG_SEPARATOR))),
            _ => single(of, item),
         };
         let items = split_names(text).iter().map(item).collect::<Outcome<Vec<_>>>()?;
         Ok(Json::Array(items))
      }
      kind => single(kind, text),
   }
}

fn joined(values: &[Json], separator: &str) -> String {
   values.iter().map(plain).collect::<Vec<_>>().join(separator)
}

/// A value as text, which [`parse_value`] reads back.
pub fn format_value(parameter: &Json, value: Option<&Json>) -> String {
   let is_of_flags = parameter.text("of") == Some("flags");

   match (parameter.text("kind"), value) {
      (_, None | Some(Json::Null)) => String::new(),
      (Some("list"), Some(Json::Array(items))) if is_of_flags => {
         let shown = items.iter().map(|item| match item {
            Json::Array(flags) => joined(flags, "+"),
            other => plain(other),
         });
         shown.collect::<Vec<_>>().join(", ")
      }
      (Some("list" | "flags"), Some(Json::Array(items))) => joined(items, ", "),
      (_, Some(value)) => plain(value),
   }
}

/// Whole numbers of "1, 2"; messages name what they are.
pub(super) fn numbers(text: &str, what: &str) -> Outcome<Vec<Json>> {
   let read: Option<Vec<Json>> = split_names(text).iter().map(|own| number(own)).collect();

   match read {
      Some(read) => Ok(read),
      None => refuse!("{what}: whole numbers joined with ',', got {}", repr_text(text)),
   }
}

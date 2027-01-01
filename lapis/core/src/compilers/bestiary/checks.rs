//! What every part of the bestiary compiler checks, in the words of the engine's compiler.

use indexmap::IndexSet;

use super::super::manifests::shown;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray, plain, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// Refuses anything but an object with known keys, which are given sorted.
pub fn check_keys(value: &Json, allowed: &[&str], at: &str) -> Outcome<()> {
   let Some(entries) = value.as_object() else {
      refuse!("{at}: expected an object");
   };
   let mut unknown: Vec<&str> = entries
      .keys()
      .map(String::as_str)
      .filter(|key| !allowed.contains(key))
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "{at}: unknown key(s) {} (allowed: {})",
         unknown.join(", "),
         allowed.join(", ")
      );
   }

   Ok(())
}

/// A name no other of its list has.
pub fn name_of(object: &Json, key: &str, at: &str, seen: &mut IndexSet<String>) -> Outcome<String> {
   let Some(name) = object.text(key).filter(|name| !stripped(name).is_empty()) else {
      refuse!("{at}: needs a {key}");
   };

   if !seen.insert(name.to_string()) {
      refuse!("{at}: {key} {} given twice", repr_text(name));
   }

   Ok(name.to_string())
}

/// A whole number inside a range.
pub fn integer(value: Option<&Json>, lowest: i64, highest: i64, at: &str) -> Outcome<i64> {
   match value.and_then(Json::as_integer) {
      Some(number) if (lowest..=highest).contains(&number) => Ok(number),
      _ => refuse!(
         "{at}: expected an integer {lowest} to {highest}, got {}",
         shown(value)
      ),
   }
}

/// A list of an allowed length.
pub fn list_of<'a>(value: Option<&'a Json>, least: usize, most: usize, message: &str) -> Outcome<&'a [Json]> {
   value
      .and_then(Json::as_array)
      .filter(|list| (least..=most).contains(&list.len()))
      .map(JsonArray::as_slice)
      .ok_or_else(|| StudioError::new(message))
}

/// The texts of a list that holds nothing else, each once.
pub fn distinct_texts(value: Option<&Json>) -> Option<Vec<String>> {
   let list = value?.as_array()?;
   let texts: IndexSet<&str> = list.iter().filter_map(Json::as_text).collect();
   (texts.len() == list.len()).then(|| texts.into_iter().map(str::to_string).collect())
}

/// Whether the values of a list are all different when they are shown.
pub fn are_distinct(values: &[Json]) -> bool {
   values.iter().map(plain).collect::<IndexSet<_>>().len() == values.len()
}

/// Names with commas between them, or other words when there are none.
pub fn joined<T: AsRef<str>>(names: impl IntoIterator<Item = T>, without: &str) -> String {
   let names: Vec<T> = names.into_iter().collect();

   match names.is_empty() {
      true => without.to_string(),
      false => names.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(", "),
   }
}

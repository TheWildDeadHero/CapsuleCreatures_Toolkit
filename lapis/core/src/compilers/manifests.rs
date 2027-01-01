//! Checks every compiler shares, with the engine compilers' wording.

use std::borrow::Cow;

use unicode_normalization::UnicodeNormalization;

use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray, repr, repr_text};
use crate::refuse;

/// Key of editor-only data, dropped before compiling.
const EDITOR_KEY: &str = "editor";

/// First character of keys that are dropped too.
const PRIVATE_MARK: char = '_';

/// Key of a connector plugin's block.
const EXTENSION_KEY: &str = "ext";

/// Key of a map's per-cell connector blocks.
const CELL_EXTENSION_KEY: &str = "cell_ext";

/// Starting value of the asset key hash (FNV-1a, 32 bits).
const HASH_BASIS: u32 = 0x811C_9DC5;

/// Multiplier of the asset key hash.
const HASH_PRIME: u32 = 0x0100_0193;

/// The key that means "the current list item", which no asset may hash to.
const ITEM_KEY: u32 = 0xFFFF_FFFF;

/// The reference that means "the current list item".
const ITEM_REFERENCE: &str = "$item";

/// A copy without editor-only data.
pub fn strip(value: &Json) -> Json {
   match value {
      Json::Object(entries) => {
         let kept = entries
            .iter()
            .filter(|(key, _)| *key != EDITOR_KEY && !key.starts_with(PRIVATE_MARK));
         Json::Object(kept.map(|(key, entry)| (key.clone(), strip(entry))).collect())
      }
      Json::Array(values) => Json::Array(values.iter().map(strip).collect()),
      other => other.clone(),
   }
}

/// A map without its plugins' connector blocks, which are checked on their own.
pub fn map_without_extensions(mut map: Json) -> Json {
   map.remove(EXTENSION_KEY);
   map.remove(CELL_EXTENSION_KEY);

   for layer in map.list_mut("layers").into_iter().flatten() {
      layer.remove(EXTENSION_KEY);
   }

   map
}

/// Refuses anything but an object with known keys.
pub fn check_keys(value: Option<&Json>, allowed: &[&str], at: &str) -> Outcome<()> {
   let Some(entries) = value.and_then(Json::as_object) else {
      refuse!("{at}: expected an object");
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

/// Text for a value that may be missing, as Python's repr() shows it.
pub fn shown(value: Option<&Json>) -> String {
   repr(value.unwrap_or(&Json::Null))
}

/// A whole number inside a range.
pub fn integer(value: Option<&Json>, lowest: i64, highest: i64, at: &str) -> Outcome<i64> {
   match value.and_then(Json::as_integer) {
      Some(number) if (lowest..=highest).contains(&number) => Ok(number),
      _ => Err(StudioError::new(format!(
         "{at}: expected an integer {lowest}-{highest}, got {}",
         shown(value)
      ))),
   }
}

/// A whole number inside a range, or a default when the key is missing.
pub fn integer_or(from: &Json, key: &str, missing: i64, range: (i64, i64), at: &str) -> Outcome<i64> {
   if from.has(key) {
      integer(from.get(key), range.0, range.1, at)
   } else {
      Ok(missing)
   }
}

/// A list, or an empty one when the key is missing.
pub fn list<'a>(from: &'a Json, key: &str, message: &str) -> Outcome<&'a [Json]> {
   match from.get(key) {
      None => Ok(&[]),
      Some(value) => value
         .as_array()
         .map(JsonArray::as_slice)
         .ok_or_else(|| StudioError::new(message)),
   }
}

/// The items of a list, the characters of a text, the keys of an object; nothing without either.
pub fn items_of(value: Option<&Json>) -> Cow<'_, [Json]> {
   match value {
      Some(Json::Array(items)) => Cow::Borrowed(items),
      Some(Json::Text(text)) => text.chars().map(|c| Json::from(c.to_string())).collect(),
      Some(Json::Object(entries)) => entries.keys().map(|key| Json::from(key.as_str())).collect(),
      _ => Cow::Borrowed(&[]),
   }
}

/// True or false, or a default when the key is missing.
pub fn flag(from: &Json, key: &str, missing: bool, at: &str) -> Outcome<bool> {
   let found = from.get(key).map_or(Some(missing), Json::as_bool);
   found.ok_or_else(|| StudioError::new(format!("{at}: {key} must be true or false")))
}

/// The 32-bit key of an asset: a hash of its namespace and its name in capitals, runs of spaces counted as one.
pub fn asset_key(name_space: &str, name: &str, at: &str) -> Outcome<u32> {
   let capitals = name.nfc().collect::<String>().to_uppercase();
   let canonical = capitals.split_whitespace().collect::<Vec<_>>().join(" ");
   let text = format!("{name_space}:{canonical}");
   let hash = text.bytes().fold(HASH_BASIS, |hash, byte| {
      (hash ^ u32::from(byte)).wrapping_mul(HASH_PRIME)
   });

   if hash == ITEM_KEY {
      let asset = repr_text(&format!("{name_space}:{name}"));
      refuse!("{at}: {asset} hashes to the reserved $item key; rename the asset");
   }

   Ok(hash)
}

/// The 32-bit key of a reference like "sprite:HERO", or of "$item" (the current list item).
pub fn reference_key(value: Option<&Json>, at: &str) -> Outcome<u32> {
   let text = value.and_then(Json::as_text);

   if text == Some(ITEM_REFERENCE) {
      return Ok(ITEM_KEY);
   }

   match text.and_then(|text| text.split_once(':')) {
      Some((name_space, name)) => asset_key(name_space, name, at),
      None => refuse!(
         "{at}: asset reference must be 'namespace:NAME', got {}",
         shown(value)
      ),
   }
}

/// A whole number; true and false count as 1 and 0, as in Python.
pub fn loose_integer(value: &Json) -> Option<i64> {
   value.as_integer().or_else(|| value.as_bool().map(i64::from))
}

/// A manifest without the connector plugins' blocks of its list entries, which are checked on their own.
pub fn list_without_extensions(manifest: &mut Json, key: &str) {
   for entry in manifest.list_mut(key).into_iter().flatten() {
      entry.remove(EXTENSION_KEY);
   }
}

/// Whether a manifest's path is absolute on any system the tools run on: "/x", "C:..." or "//server/share", also
/// written with backslashes.
pub fn is_absolute(path: &str) -> bool {
   let unified = path.replace('\\', "/");
   let bytes = unified.as_bytes();
   unified.starts_with('/')
      || (bytes.first().is_some_and(u8::is_ascii_alphabetic) && bytes.get(1) == Some(&b':'))
}

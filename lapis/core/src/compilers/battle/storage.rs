//! The boxes that hold the creatures outside the party.

use super::common::{Texts, check_keys, integer, part};
use super::limits::PlatformLimits;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The structure's key.
pub const STORAGE_KEY: &str = "storage";

/// Stands for a box's number in its name.
pub const NUMBER_PLACEHOLDER: &str = "{n}";

/// The names of boxes when the structure gives none.
pub const DEFAULT_NAMES: &str = "Box {n}";

/// Longest name of a box.
pub const MAX_NAME_CHARS: usize = 16;

/// Bits of a byte.
const BYTE_BITS: i64 = 8;

/// The keys of the storage.
const KEYS: [&str; 3] = ["box_count", "box_size", "names"];

/// Compiles the storage; without one there are no boxes.
pub fn compile_storage(
   source: Option<&Json>,
   record_bytes: i64,
   limits: &PlatformLimits,
   at: &str,
   texts: &Texts,
) -> Outcome<Json> {
   let made = |count: i64, size: i64, names: Json, codes: Json| {
      Json::object([
         ("box_count", count.into()),
         ("box_size", size.into()),
         ("slots", (count * size).into()),
         ("record_bytes", record_bytes.into()),
         ("bytes", (count * size * record_bytes).into()),
         ("names", names),
         ("name_codes", codes),
      ])
   };
   let source = match source {
      None | Some(Json::Null) => {
         return Ok(made(0, 0, Json::Array(Vec::new()), Json::Array(Vec::new())));
      }
      Some(source) => source,
   };
   let at = format!("{at}: {STORAGE_KEY}");
   check_keys(source, &KEYS, &at)?;
   let count = integer(
      part(source, "box_count"),
      1,
      limits.boxes,
      &format!("{at}.box_count"),
   )?;
   let size = integer(
      part(source, "box_size"),
      1,
      limits.box_slots,
      &format!("{at}.box_size"),
   )?;
   let slots = count * size;

   if slots > limits.box_slots {
      refuse!(
         "{at}: {count} boxes of {size} slots are {slots} slots; this platform holds {} (max_box_slots)",
         limits.box_slots
      );
   }

   if slots * record_bytes > limits.storage_bytes {
      refuse!(
         "{at}: {slots} records of {record_bytes} bytes are {} bytes; this platform holds {} (max_storage_bytes)",
         slots * record_bytes,
         limits.storage_bytes
      );
   }

   let numbered = |name: &str| -> Vec<String> {
      let numbers = 1..=count;
      numbers
         .map(|number| name.replace(NUMBER_PLACEHOLDER, &number.to_string()))
         .collect()
   };
   let names = match source.get("names") {
      None => Some(numbered(DEFAULT_NAMES)),
      Some(Json::Text(name)) => Some(numbered(name)),
      Some(Json::Array(names)) => names
         .iter()
         .map(|name| name.as_text().map(str::to_string))
         .collect(),
      Some(_) => None,
   };
   let Some(names) = names.filter(|names| names.len() as i64 == count) else {
      refuse!("{at}.names: a list of {count} names, or one name with {NUMBER_PLACEHOLDER}");
   };

   for (index, name) in names.iter().enumerate() {
      if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
         refuse!(
            "{at}.names[{index}]: 1 to {MAX_NAME_CHARS} letters, got {}",
            repr_text(name)
         );
      }
   }

   let codes = names
      .iter()
      .enumerate()
      .map(|(index, name)| texts.text(&name.as_str().into(), &format!("{at}.names[{index}]")))
      .collect::<Outcome<Vec<_>>>()?;
   Ok(made(count, size, Json::array(names), Json::Array(codes)))
}

/// The bytes that note which slots are used.
pub fn used_bytes(slots: i64) -> i64 {
   (slots + BYTE_BITS - 1) / BYTE_BITS
}

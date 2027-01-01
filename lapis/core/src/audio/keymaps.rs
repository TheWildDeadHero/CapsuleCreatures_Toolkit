//! Keymaps, which give each key a voice of a set, and waves, which the wave channel repeats.

use super::manifest::{AudioManifest, Kind};
use crate::compilers::audio::checks::{KEYMAP_ENTRIES, WAVE_DIGITS, whole_of};
use crate::compilers::audio::commands::{BYTE_MAX, MAX_KEY, key_name};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;

/// Highest level of a wave.
pub const WAVE_LEVEL_MAX: u8 = 15;

/// Base of a wave's digits.
const HEX: u32 = 16;

/// Neighbouring keys with the same entry.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRange {
   /// The first key.
   pub first: usize,
   /// The last key.
   pub last: usize,
   /// The entry.
   pub entry: Json,
}

impl KeyRange {
   /// Its keys, as "c4-b4".
   pub fn keys(&self) -> String {
      format!("{}-{}", key_name(self.first as i64), key_name(self.last as i64))
   }

   /// The number of the voice it names.
   pub fn voice(&self) -> Option<usize> {
      whole_of(Some(&self.entry)).and_then(|entry| usize::try_from(entry).ok())
   }
}

/// A keymap's entries as ranges of keys.
pub fn key_ranges(entries: &[Json]) -> Vec<KeyRange> {
   let mut ranges: Vec<KeyRange> = Vec::new();

   for (key, entry) in entries.iter().enumerate() {
      match ranges.last_mut() {
         Some(range) if range.entry == *entry => range.last = key,
         _ => ranges.push(KeyRange {
            first: key,
            last: key,
            entry: entry.clone(),
         }),
      }
   }

   ranges
}

/// The levels of a wave's hex digits; nothing when another letter is among them.
pub fn wave_levels(digits: &str) -> Option<Vec<u8>> {
   digits
      .chars()
      .map(|digit| digit.to_digit(HEX).map(|level| level as u8))
      .collect()
}

impl AudioManifest {
   /// A new keymap whose keys all have one entry. Gives its key.
   pub fn add_keymap(&self, name: &str, entry: i64) -> Outcome<String> {
      let key = Kind::Keymap.key(name);
      self.check_new_key(&key, Kind::Keymap)?;
      let entries = Json::array([entry; KEYMAP_ENTRIES]);
      let keymap = Json::object([("key", key.as_str().into()), ("entries", entries)]);
      self.add(Kind::Keymap, &key, keymap)?;
      Ok(key)
   }

   /// Gives a range of keys an entry: the number of a voice in a split voice's set.
   pub fn set_keys(&self, keymap: &str, first: i64, last: i64, entry: i64) -> Outcome<()> {
      if !(0 <= first && first <= last && last <= MAX_KEY) {
         refuse!("keys {first}-{last}: keys are 0-{MAX_KEY}, first <= last");
      }

      if !(0..=BYTE_MAX).contains(&entry) {
         refuse!("entry {entry}: 0-{BYTE_MAX}");
      }

      let keys = first as usize..=last as usize;
      let label = format!("Keys {}-{} of {keymap}", key_name(first), key_name(last));

      if self.entry(keymap)?.entries("entries").len() <= *keys.end() {
         refuse!("{keymap} does not have {KEYMAP_ENTRIES} entries");
      }

      self.edit_entry(&label, keymap, |keymap| {
         keymap.list_or_new("entries")[keys].fill(entry.into())
      })
   }

   /// What a split voice plays: its keymap's ranges with the voice each names.
   pub fn split_voices(&self, voice: &Json) -> Outcome<Vec<(KeyRange, Option<Json>)>> {
      let named = |field: &str| voice.get(field).map_or(String::new(), plain);
      let keymap = self.entry(&named("keymap"))?;
      let ranges = key_ranges(keymap.entries("entries")).into_iter();
      ranges
         .map(|range| {
            let voice = match range.voice() {
               Some(number) => self.window_voice(&named("instruments"), number)?,
               None => None,
            };
            Ok((range, voice))
         })
         .collect()
   }

   /// A new wave of 32 levels. Gives its key.
   pub fn add_wave(&self, name: &str, levels: &[u8]) -> Outcome<String> {
      let key = Kind::Wave.key(name);
      self.check_new_key(&key, Kind::Wave)?;

      if levels.len() != WAVE_DIGITS || levels.iter().any(|level| *level > WAVE_LEVEL_MAX) {
         refuse!("a wave has {WAVE_DIGITS} levels 0-{WAVE_LEVEL_MAX}");
      }

      let digits: String = levels.iter().map(|level| format!("{level:X}")).collect();
      let wave = Json::object([("key", key.as_str().into()), ("data", digits.into())]);
      self.add(Kind::Wave, &key, wave)?;
      Ok(key)
   }
}

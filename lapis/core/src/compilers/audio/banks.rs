//! Voice banks as the build lays them out: every bank with silent voices up to where a song can read.

use std::collections::HashMap;

use super::checks::SET_VOICES;
use crate::json::Json;

/// Voices a program change can reach from an instrument set's first one.
pub const WINDOW_REACH: usize = 256;

/// The banks of a manifest that was checked.
pub struct Banks<'a> {
   voices: Vec<Vec<&'a Json>>,
   lengths: Vec<usize>,
   sets: HashMap<&'a str, (usize, usize)>,
}

impl<'a> Banks<'a> {
   /// Lays the banks out: the manifest's, then one for each set with voices of its own.
   pub fn of(manifest: &'a Json) -> Self {
      let voices_of = |entry: &'a Json| entry.entries("voices").iter().collect::<Vec<_>>();
      let mut voices: Vec<Vec<&Json>> = Vec::new();
      let mut banks = HashMap::new();
      let mut sets = HashMap::new();

      for entry in manifest.entries("voice_banks") {
         banks.insert(entry.text("key").unwrap_or_default(), voices.len());
         voices.push(voices_of(entry));
      }

      for entry in manifest.entries("instrument_sets") {
         let key = entry.text("key").unwrap_or_default();

         if entry.has("voices") {
            sets.insert(key, (voices.len(), 0));
            voices.push(voices_of(entry));
         } else if let Some(bank) = entry.text("bank").and_then(|bank| banks.get(bank)) {
            let offset = entry.integer("offset").unwrap_or_default();
            sets.insert(key, (*bank, usize::try_from(offset).unwrap_or_default()));
         }
      }

      let mut lengths: Vec<usize> = voices.iter().map(|voices| voices.len().max(SET_VOICES)).collect();

      for (bank, offset) in sets.values() {
         lengths[*bank] = lengths[*bank].max(offset + WINDOW_REACH);
      }

      Self {
         voices,
         lengths,
         sets,
      }
   }

   /// How many banks there are.
   pub fn count(&self) -> usize {
      self.voices.len()
   }

   /// The voices of a bank with the silent ones added at its end.
   pub fn voices(&self, bank: usize) -> impl Iterator<Item = Option<&'a Json>> + '_ {
      let own = self.voices[bank].iter().copied().map(Some);
      own.chain(std::iter::repeat(None)).take(self.lengths[bank])
   }

   /// Voices of a bank with the silent ones.
   pub fn length(&self, bank: usize) -> usize {
      self.lengths[bank]
   }

   /// The bank of an instrument set, and its first voice there.
   pub fn window(&self, set: &str) -> Option<(usize, usize)> {
      self.sets.get(set).copied()
   }
}

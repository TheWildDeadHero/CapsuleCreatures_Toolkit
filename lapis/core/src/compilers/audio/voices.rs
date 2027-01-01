//! The voices of instruments: their kinds, and what a manifest may say about them.

use std::collections::HashSet;

use super::checks::whole_field;
use super::commands::{BYTE_MAX, MAX_KEY};
use super::wav_sample::BASE_KEY;
use crate::json::{Json, repr};

/// The kinds of voices, by the engine's number.
pub const VOICE_KINDS: [&str; 8] = [
   "none",
   "sample",
   "square_sweep",
   "square",
   "wave",
   "noise",
   "split",
   "drums",
];

/// The bit of a sample voice that keeps its own rate.
pub const FLAG_FIXED_RATE: i64 = 0x10;
/// The bit of a sample voice that plays backwards.
pub const FLAG_REVERSE: i64 = 0x20;
/// The bit of a tone voice that keeps to even pitches.
pub const FLAG_EVEN_PITCH: i64 = 0x40;

/// The kinds the tone channels play.
pub const TONE_KINDS: [&str; 4] = ["square_sweep", "square", "wave", "noise"];

/// Highest attack, decay and release of a tone voice.
pub const TONE_ENVELOPE_MAX: i64 = 7;
/// Highest sustain of a tone voice.
pub const TONE_SUSTAIN_MAX: i64 = 15;
/// Highest duty of a square voice.
pub const MAX_DUTY: i64 = 3;
/// Highest length of a tone.
pub const MAX_TONE_LENGTH: i64 = 63;
/// Highest period of the noise.
pub const MAX_NOISE_PERIOD: i64 = 1;

/// The keys a manifest defines, by what they name.
#[derive(Clone, Debug, Default)]
pub struct KnownKeys {
   /// Samples.
   pub samples: HashSet<String>,
   /// The samples that are compressed; nothing when their formats are not known.
   pub compressed: Option<HashSet<String>>,
   /// Waves.
   pub waves: HashSet<String>,
   /// Keymaps.
   pub keymaps: HashSet<String>,
   /// Voice banks.
   pub banks: HashSet<String>,
   /// Instrument sets.
   pub instruments: HashSet<String>,
   /// Songs.
   pub songs: HashSet<String>,
}

impl KnownKeys {
   fn of(&self, kind: &str) -> &HashSet<String> {
      match kind {
         "sample" => &self.samples,
         "wave" => &self.waves,
         "keymap" => &self.keymaps,
         _ => &self.instruments,
      }
   }
}

/// What a voice is checked with.
struct Check<'a> {
   voice: &'a Json,
   place: &'a str,
   keys: &'a KnownKeys,
   problems: &'a mut Vec<String>,
}

impl Check<'_> {
   fn number(&mut self, name: &str, highest: i64, default: i64) {
      whole_field(
         self.voice,
         name,
         (0, highest),
         self.place,
         self.problems,
         Some(default),
      );
   }

   fn reference(&mut self, name: &str, kind: &str) {
      let value = self.voice.get(name);
      let is_known = value
         .and_then(Json::as_text)
         .is_some_and(|key| self.keys.of(kind).contains(key));

      if !is_known {
         self.problems.push(format!(
            "{}: '{name}' must name a {kind}: key of the manifest, got {}",
            self.place,
            repr(value.unwrap_or(&Json::Null))
         ));
      }
   }

   /// A sampled voice can say whether its sample is compressed. The engine looks at the sample alone, the hardware's
   /// driver at both, so they have to agree.
   fn compression(&mut self) {
      let place = self.place;
      let Some(compressed) = self.voice.get("compressed") else {
         return;
      };
      let Some(compressed) = compressed.as_bool() else {
         self
            .problems
            .push(format!("{place}: 'compressed' must be true or false"));
         return;
      };
      let Some(known) = &self.keys.compressed else {
         return;
      };
      let sample = self.voice.get("sample").unwrap_or(&Json::Null);
      let is_dpcm = sample.as_text().is_some_and(|key| known.contains(key));

      if is_dpcm && !compressed {
         self.problems.push(format!(
            "{place}: 'compressed' false over the DPCM sample {}: the reference driver would play its bytes as \
             PCM, which the engine does not reproduce",
            repr(sample)
         ));
      } else if compressed && !is_dpcm && self.voice.get("reverse") != Some(&Json::Bool(true)) {
         self.problems.push(format!(
            "{place}: 'compressed' true over the PCM sample {}: the reference driver would leave it silent (it \
             mixes such a voice only reversed), which the engine does not reproduce",
            repr(sample)
         ));
      }
   }

   fn sampled(&mut self) {
      self.number("key", MAX_KEY, BASE_KEY);
      self.reference("sample", "sample");
      ["attack", "decay", "sustain", "release", "pan_sweep"]
         .iter()
         .for_each(|name| self.number(name, BYTE_MAX, 0));
      self.compression();
   }

   fn tone(&mut self, kind: &str) {
      self.number("key", MAX_KEY, BASE_KEY);
      ["attack", "decay", "release"]
         .iter()
         .for_each(|name| self.number(name, TONE_ENVELOPE_MAX, 0));
      self.number("sustain", TONE_SUSTAIN_MAX, 0);
      self.number("length", MAX_TONE_LENGTH, 0);
      self.number("pan_sweep", BYTE_MAX, 0);

      match kind {
         "square_sweep" => {
            self.number("duty", MAX_DUTY, 0);
            self.number("sweep", BYTE_MAX, 0);
         }
         "square" => self.number("duty", MAX_DUTY, 0),
         "wave" => self.reference("wave", "wave"),
         _ => self.number("period", MAX_NOISE_PERIOD, 0),
      }
   }
}

/// Finds what is wrong with a voice; messages begin with the place.
pub fn check_voice(voice: Option<&Json>, place: &str, keys: &KnownKeys, problems: &mut Vec<String>) {
   let kind = voice.and_then(|voice| voice.text("kind"));

   let (Some(voice), Some(kind)) = (voice, kind.filter(|kind| VOICE_KINDS.contains(kind))) else {
      problems.push(format!(
         "{place}: a voice needs a 'kind' of {}",
         VOICE_KINDS.join(", ")
      ));
      return;
   };

   let mut check = Check {
      voice,
      place,
      keys,
      problems,
   };

   match kind {
      "none" => {}
      "drums" => check.reference("instruments", "instruments"),
      "split" => {
         check.reference("instruments", "instruments");
         check.reference("keymap", "keymap");
      }
      "sample" => check.sampled(),
      tone => check.tone(tone),
   }
}

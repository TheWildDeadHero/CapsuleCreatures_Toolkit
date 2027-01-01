//! Voices: the banks they are in, the sets that read them, and their fields.

use std::fmt;

use super::manifest::{AudioManifest, Kind};
use crate::compilers::audio::checks::{SET_VOICES, whole_of};
use crate::compilers::audio::commands::{BYTE_MAX, MAX_KEY};
use crate::compilers::audio::voices::{
   MAX_DUTY, MAX_NOISE_PERIOD, MAX_TONE_LENGTH, TONE_ENVELOPE_MAX, TONE_SUSTAIN_MAX, VOICE_KINDS,
};
use crate::compilers::audio::wav_sample::BASE_KEY;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;

/// Voices a set can reach: a keymap's entries and the keys of drums go beyond the ones programs name.
pub const REACHED_VOICES: usize = 256;

/// What a field of a voice holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
   /// A whole number from the first to the last.
   Number(i64, i64),
   /// Yes or no.
   Switch,
   /// The key of an entry.
   Key(Kind),
}

/// A field of a voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
   /// Its name.
   pub name: &'static str,
   /// What it holds.
   pub kind: FieldKind,
}

const fn number(name: &'static str, last: i64) -> Field {
   Field {
      name,
      kind: FieldKind::Number(0, last),
   }
}

const fn switch(name: &'static str) -> Field {
   Field {
      name,
      kind: FieldKind::Switch,
   }
}

const fn key(name: &'static str, kind: Kind) -> Field {
   Field {
      name,
      kind: FieldKind::Key(kind),
   }
}

/// The highest slide of a square.
const MAX_SWEEP: i64 = BYTE_MAX;

const PLAYED_KEY: Field = number("key", MAX_KEY);
const LENGTH: Field = number("length", MAX_TONE_LENGTH);
const DUTY: Field = number("duty", MAX_DUTY);
const EVEN_PITCH: Field = switch("even_pitch");
const PAN_SWEEP: Field = number("pan_sweep", BYTE_MAX);
const INSTRUMENTS: Field = key("instruments", Kind::Instruments);
const ATTACK: Field = number("attack", TONE_ENVELOPE_MAX);
const DECAY: Field = number("decay", TONE_ENVELOPE_MAX);
const SUSTAIN: Field = number("sustain", TONE_SUSTAIN_MAX);
const RELEASE: Field = number("release", TONE_ENVELOPE_MAX);

/// The fields of a kind of voice, in the order editors show them.
pub fn fields_of(kind: &str) -> &'static [Field] {
   match kind {
      "sample" => {
         const {
            &[
               key("sample", Kind::Sample),
               PLAYED_KEY,
               switch("fixed_rate"),
               switch("reverse"),
               number("attack", BYTE_MAX),
               number("decay", BYTE_MAX),
               number("sustain", BYTE_MAX),
               number("release", BYTE_MAX),
               PAN_SWEEP,
            ]
         }
      }
      "square_sweep" => {
         const {
            &[
               DUTY,
               number("sweep", MAX_SWEEP),
               LENGTH,
               PLAYED_KEY,
               EVEN_PITCH,
               ATTACK,
               DECAY,
               SUSTAIN,
               RELEASE,
            ]
         }
      }
      "square" => {
         const {
            &[
               DUTY, LENGTH, PLAYED_KEY, EVEN_PITCH, ATTACK, DECAY, SUSTAIN, RELEASE, PAN_SWEEP,
            ]
         }
      }
      "wave" => {
         const {
            &[
               key("wave", Kind::Wave),
               LENGTH,
               PLAYED_KEY,
               EVEN_PITCH,
               ATTACK,
               DECAY,
               SUSTAIN,
               RELEASE,
               PAN_SWEEP,
            ]
         }
      }
      "noise" => {
         const {
            &[
               number("period", MAX_NOISE_PERIOD),
               LENGTH,
               PLAYED_KEY,
               EVEN_PITCH,
               ATTACK,
               DECAY,
               SUSTAIN,
               RELEASE,
               PAN_SWEEP,
            ]
         }
      }
      "split" => const { &[INSTRUMENTS, key("keymap", Kind::Keymap)] },
      "drums" => const { &[INSTRUMENTS] },
      _ => &[],
   }
}

/// The fields a new voice has with their values, in the order they are written.
fn first_values(kind: &str) -> Vec<(&'static str, Json)> {
   let nothing = Json::Null;
   let tone = |own: Vec<(&'static str, Json)>| {
      let shared = [
         ("length", 0),
         ("key", BASE_KEY),
         ("attack", 0),
         ("decay", 0),
         ("sustain", TONE_SUSTAIN_MAX),
         ("release", 0),
      ];
      let shared = shared.map(|(name, value)| (name, value.into()));
      own.into_iter().chain(shared).collect()
   };
   /// Half of a square is high.
   const EVEN_DUTY: i64 = 2;

   match kind {
      "sample" => vec![
         ("sample", nothing),
         ("key", BASE_KEY.into()),
         ("attack", BYTE_MAX.into()),
         ("decay", 0.into()),
         ("sustain", BYTE_MAX.into()),
         ("release", 0.into()),
      ],
      "square_sweep" => tone(vec![("duty", EVEN_DUTY.into()), ("sweep", 0.into())]),
      "square" => tone(vec![("duty", EVEN_DUTY.into())]),
      "wave" => tone(vec![("wave", nothing)]),
      "noise" => tone(vec![("period", 0.into())]),
      "split" => vec![("instruments", nothing.clone()), ("keymap", nothing)],
      "drums" => vec![("instruments", nothing)],
      _ => Vec::new(),
   }
}

/// A voice that a set reads.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowVoice {
   /// Its number in the set.
   pub index: usize,
   /// Its number in the list it is in; nothing behind the list's end, where there are silent voices.
   pub position: Option<usize>,
   /// The voice.
   pub voice: Option<Json>,
}

/// The voices a set reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
   /// The bank they are in, or the set itself when they are its own.
   pub container: String,
   /// The number of the first in that bank.
   pub offset: usize,
   /// The voices of the bank.
   pub length: usize,
}

/// A bank and the sets that read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankUse {
   /// The bank.
   pub key: String,
   /// Its voices.
   pub length: usize,
   /// The sets, and the first voice each reads, in the order of those.
   pub windows: Vec<(String, usize)>,
}

impl BankUse {
   /// The pairs of sets that read the same voices, and how many those are.
   pub fn overlaps(&self) -> Vec<(&str, &str, usize)> {
      let mut found = Vec::new();

      for (index, (one, start)) in self.windows.iter().enumerate() {
         for (other, next) in &self.windows[index + 1..] {
            let shared = (start + SET_VOICES).saturating_sub(*next);

            if shared > 0 {
               found.push((one.as_str(), other.as_str(), shared));
            }
         }
      }

      found
   }
}

/// The first voice a set reads.
fn offset_of(set: &Json) -> usize {
   whole_of(set.get("offset"))
      .and_then(|offset| usize::try_from(offset).ok())
      .unwrap_or_default()
}

/// A field of a voice as text; numbers that are not given count as 0.
fn shown(voice: &Json, field: &str, default: &str) -> String {
   voice.get(field).map_or(default.to_string(), plain)
}

/// One line about a voice.
pub fn voice_line(voice: Option<&Json>) -> String {
   voice.map_or("(past the bank: none)".to_string(), |voice| {
      VoiceLine(voice).to_string()
   })
}

struct VoiceLine<'a>(&'a Json);

impl fmt::Display for VoiceLine<'_> {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      let voice = self.0;
      let kind = shown(voice, "kind", "?");
      let envelope = ["attack", "decay", "sustain", "release"].map(|field| shown(voice, field, "0"));
      let ending = format!(
         "key {} ADSR {}",
         shown(voice, "key", &BASE_KEY.to_string()),
         envelope.join("/")
      );

      match kind.as_str() {
         "sample" => {
            write!(out, "sample {} {ending}", shown(voice, "sample", "None"))?;

            for flag in ["fixed_rate", "reverse"] {
               if voice.get(flag).is_some_and(Json::is_true) {
                  write!(out, " {flag}")?;
               }
            }

            Ok(())
         }
         "square_sweep" => write!(
            out,
            "square_sweep duty {} sweep {} {ending}",
            shown(voice, "duty", "0"),
            shown(voice, "sweep", "0")
         ),
         "square" => write!(out, "square duty {} {ending}", shown(voice, "duty", "0")),
         "wave" => write!(out, "wave {} {ending}", shown(voice, "wave", "None")),
         "noise" => write!(out, "noise period {} {ending}", shown(voice, "period", "0")),
         "split" => write!(
            out,
            "split {} by {}",
            shown(voice, "instruments", "None"),
            shown(voice, "keymap", "None")
         ),
         "drums" => write!(out, "drums {}", shown(voice, "instruments", "None")),
         other => write!(out, "{other}"),
      }
   }
}

impl AudioManifest {
   /// Where a set reads its voices.
   pub fn window(&self, set: &str) -> Outcome<Window> {
      let entry = self.entry(set)?;

      if entry.has("voices") {
         return Ok(Window {
            container: set.to_string(),
            offset: 0,
            length: entry.entries("voices").len(),
         });
      }

      let bank = entry.text("bank").unwrap_or_default().to_string();
      let length = self.entry(&bank)?.entries("voices").len();
      Ok(Window {
         container: bank,
         offset: offset_of(&entry),
         length,
      })
   }

   /// The first voices a set reads: 128 by programs, 256 with those keymaps and drums reach.
   pub fn window_voices(&self, set: &str, count: usize) -> Outcome<Vec<WindowVoice>> {
      let window = self.window(set)?;
      let (kind, place) = self.place(&window.container)?;
      let data = self.document.data();
      let voices = data.entries(kind.section())[place].entries("voices");
      let entry = |index: usize| {
         let position = Some(window.offset + index).filter(|at| *at < voices.len());
         WindowVoice {
            index,
            position,
            voice: position.map(|at| voices[at].clone()),
         }
      };
      Ok((0..count).map(entry).collect())
   }

   /// A voice a set reads; nothing behind its bank's end.
   pub fn window_voice(&self, set: &str, index: usize) -> Outcome<Option<Json>> {
      let window = self.window(set)?;
      let (kind, place) = self.place(&window.container)?;
      let data = self.document.data();
      let voices = data.entries(kind.section())[place].entries("voices");
      Ok(voices.get(window.offset + index).cloned())
   }

   /// The sets that read a voice of a bank: changing it changes each of them.
   pub fn sets_reading(&self, container: &str, position: usize) -> Vec<String> {
      let data = self.document.data();
      let reads = |set: &&Json| {
         let is_own = set.text("key") == Some(container) && set.has("voices");
         let first = offset_of(set);
         is_own || (set.text("bank") == Some(container) && (first..first + SET_VOICES).contains(&position))
      };
      let sets = data.entries(Kind::Instruments.section()).iter();
      sets
         .filter(reads)
         .filter_map(|set| set.text("key"))
         .map(str::to_string)
         .collect()
   }

   /// Replaces a voice a set reads: that of its bank, so every set that reads it changes. The number behind a list's
   /// last voice adds one.
   pub fn set_voice(&self, set: &str, index: i64, voice: Json) -> Outcome<()> {
      let Some(place) = usize::try_from(index).ok().filter(|index| *index < SET_VOICES) else {
         refuse!("voice {index}: a set's window has {SET_VOICES} entries");
      };
      let problems = self.voice_problems(&voice, &format!("{set} voice {index}"));

      if !problems.is_empty() {
         refuse!("{}", problems.join("; "));
      }

      let window = self.window(set)?;
      let at = window.offset + place;

      if at > window.length {
         refuse!(
            "{set} voice {index}: past the end of {} ({} voices); add voices first",
            window.container,
            window.length
         );
      }

      self.change_voices(
         &format!("Voice {index} of {set}"),
         &window.container,
         |voices| match voices.get_mut(at) {
            Some(old) => *old = voice,
            None => voices.push(voice),
         },
      )
   }

   /// Changes a field of a voice a set reads; nothing takes it off.
   pub fn set_voice_field(&self, set: &str, index: usize, field: &str, value: Option<Json>) -> Outcome<()> {
      let Some(mut voice) = self.window_voice(set, index)? else {
         refuse!("{set} voice {index}: no voice there");
      };

      match value {
         Some(value) => voice.set(field, value),
         None => {
            voice.remove(field);
         }
      }

      self.set_voice(set, index as i64, voice)
   }

   /// Adds a voice to a bank or to a set with its own voices. Gives its number.
   pub fn add_voice(&self, container: &str, voice: Json) -> Outcome<usize> {
      let entry = self.entry(container)?;
      let is_set = Kind::of_key(container)? == Kind::Instruments;
      let number = entry.entries("voices").len();

      if is_set && !entry.has("voices") {
         refuse!(
            "{container} is a window of {}: append to the bank",
            shown(&entry, "bank", "None")
         );
      }

      if is_set && number >= SET_VOICES {
         refuse!("{container} has {SET_VOICES} voices already");
      }

      let problems = self.voice_problems(&voice, &format!("{container} voice {number}"));

      if !problems.is_empty() {
         refuse!("{}", problems.join("; "));
      }

      self.change_voices(&format!("Add voice to {container}"), container, |voices| {
         voices.push(voice)
      })?;
      Ok(number)
   }

   /// Changes a list of voices whose new ones were checked: finding every problem again takes long.
   fn change_voices(&self, label: &str, container: &str, change: impl FnOnce(&mut Vec<Json>)) -> Outcome<()> {
      let (kind, place) = self.place(container)?;
      self.document.edit(label, |manifest| {
         change(manifest.list_or_new(kind.section())[place].list_or_new("voices"));
         Ok(())
      })
   }

   /// A new voice of a kind. What it names are the first entries there are; what another voice has that fits is kept.
   pub fn new_voice(&self, kind: &str, like: Option<&Json>) -> Outcome<Json> {
      if !VOICE_KINDS.contains(&kind) {
         refuse!("voice kind must be one of {}", VOICE_KINDS.join(", "));
      }

      let mut voice = Json::object([("kind", kind.into())]);

      for (name, value) in first_values(kind) {
         voice.set(name, value);
      }

      for field in fields_of(kind) {
         let old = like.and_then(|like| like.get(field.name));

         match field.kind {
            FieldKind::Key(kind) => {
               let keys = self.keys(kind);
               let kept = old
                  .and_then(Json::as_text)
                  .filter(|key| keys.iter().any(|own| own == key));
               let first = keys.iter().min().map(String::as_str);
               voice.set(field.name, kept.or(first).map_or(Json::Null, Json::from));
            }
            FieldKind::Number(first, last) => {
               if let Some(old) = old
                  && whole_of(Some(old)).is_some_and(|value| (first..=last).contains(&value))
               {
                  voice.set(field.name, old.clone());
               }
            }
            FieldKind::Switch => {}
         }
      }

      Ok(voice)
   }

   /// A new set: it reads a bank from a voice on, or has its own voices. Gives its key.
   pub fn add_set(&self, name: &str, bank: Option<(&str, i64)>) -> Outcome<String> {
      let key = Kind::Instruments.key(name);
      self.check_new_key(&key, Kind::Instruments)?;
      let mut entry = Json::object([("key", key.as_str().into())]);

      match bank {
         Some((bank, offset)) => {
            entry.set("bank", bank);
            entry.set("offset", offset);
         }
         None => entry.set("voices", Json::Array(Vec::new())),
      }

      self.add(Kind::Instruments, &key, entry)?;
      Ok(key)
   }

   /// A new bank without voices. Gives its key.
   pub fn add_bank(&self, name: &str) -> Outcome<String> {
      let key = Kind::Bank.key(name);
      self.check_new_key(&key, Kind::Bank)?;
      let entry = Json::object([("key", key.as_str().into()), ("voices", Json::Array(Vec::new()))]);
      self.add(Kind::Bank, &key, entry)?;
      Ok(key)
   }

   /// Moves what a set reads in its bank.
   pub fn set_offset(&self, set: &str, offset: i64) -> Outcome<()> {
      if !self.entry(set)?.has("bank") {
         refuse!("{set} has its own voices, not a window");
      }

      self.edit_entry(&format!("Window of {set}"), set, |entry| {
         entry.set("offset", offset)
      })
   }

   /// Every bank with the sets that read it.
   pub fn banks(&self) -> Vec<BankUse> {
      let data = self.document.data();
      let sets = data.entries(Kind::Instruments.section());
      let bank_use = |bank: &Json| {
         let key = shown(bank, "key", "?");
         let mut windows: Vec<(String, usize)> = sets
            .iter()
            .filter(|set| set.text("bank") == Some(&key))
            .map(|set| (shown(set, "key", "None"), offset_of(set)))
            .collect();
         windows.sort_by(|one, other| (one.1, &one.0).cmp(&(other.1, &other.0)));
         BankUse {
            length: bank.entries("voices").len(),
            key,
            windows,
         }
      };
      data.entries(Kind::Bank.section()).iter().map(bank_use).collect()
   }
}

//! `capsule-studio audio`: instrument sets, banks, voices, keymaps, drums and waves.

use studio_core::audio::envelopes::Envelope;
use studio_core::audio::keymaps::{key_ranges, wave_levels};
use studio_core::audio::voices::voice_line;
use studio_core::audio::{AudioManifest, Kind};
use studio_core::compilers::audio::checks::{SET_VOICES, WAVE_DIGITS};
use studio_core::compilers::audio::commands::{key_name, parse_key};
use studio_core::compilers::audio::voices::VOICE_KINDS;
use studio_core::json::{Json, JsonObject, Layout, plain, repr_text};
use studio_core::{Outcome, refuse};

use super::audio::{DONE, REMOVE_WORD, open, save, value};
use crate::parser::{Arguments, Parser};

/// Frames a note is held in an envelope, unless another number is given.
const DEFAULT_HELD: i64 = 30;

/// The layout of a voice or an entry on one line.
pub const ONE_LINE: Layout = Layout {
   indent: None,
   ascii: true,
};

/// Adds the commands of instruments.
pub fn register(group: &mut Parser) {
   register_sets(group);
   register_voices(group);
   register_keymaps(group);
   let waves = group.command("waves", "the waves (32 levels each)");
   waves.run(|given| {
      let audio = open(given)?;
      let data = audio.document.data();

      for wave in data.entries(Kind::Wave.section()) {
         println!("{}: {}", shown(wave, "key"), shown(wave, "data"));
      }

      Ok(DONE)
   });
   let add = group.command("wave-add", "a new wave from 32 hex digits");
   add.argument("name");
   add.argument("levels");
   add.run(|given| {
      let audio = open(given)?;
      let Some(levels) = wave_levels(given.text("levels")) else {
         refuse!("levels are {WAVE_DIGITS} hex digits: substring not found");
      };
      println!("{}", audio.add_wave(given.text("name"), &levels)?);
      save(&audio)
   });
}

/// A field of an entry as text.
pub fn shown(entry: &Json, field: &str) -> String {
   entry.get(field).map_or("None".to_string(), plain)
}

/// The number of a voice in a set there is.
fn index(audio: &AudioManifest, given: &Arguments) -> Outcome<usize> {
   let index = given.whole("index");
   audio.window(given.text("set"))?;

   match usize::try_from(index) {
      Ok(index) => Ok(index),
      Err(_) => refuse!("voice {index}: a set's window has {SET_VOICES} entries"),
   }
}

fn voice_of(audio: &AudioManifest, given: &Arguments) -> Outcome<Option<Json>> {
   audio.window_voice(given.text("set"), index(audio, given)?)
}

fn register_sets(group: &mut Parser) {
   let sets = group.command(
      "sets",
      "the instrument sets: their bank and window, or their own voices",
   );
   sets.run(|given| {
      let audio = open(given)?;
      let data = audio.document.data();

      for set in data.entries(Kind::Instruments.section()) {
         let place = if set.has("voices") {
            format!("own voices ({})", set.entries("voices").len())
         } else {
            let offset = set.get("offset").map_or("0".to_string(), plain);
            format!("{} from {offset}", shown(set, "bank"))
         };
         println!("{}: {place}", shown(set, "key"));
      }

      Ok(DONE)
   });
   let set = group.command("set", "a set's window: the voice each program (0-127) reads");
   set.argument("key");
   set.argument("--count").whole().default(SET_VOICES);
   set.argument("--all")
      .flag()
      .help("also the entries past the bank's end (padding)");
   set.run(show_set);
   let add = group.command(
      "set-add",
      "a new instrument set: a window of --bank at --offset, or its own voices",
   );
   add.argument("name");
   add.argument("--bank");
   add.argument("--offset").whole().default(0);
   add.run(|given| {
      let audio = open(given)?;
      let bank = given.maybe("bank").map(|bank| (bank, given.whole("offset")));
      println!("{}", audio.add_set(given.text("name"), bank)?);
      save(&audio)
   });
   let offset = group.command("set-offset", "move a set's window in its bank");
   offset.argument("key");
   offset.argument("offset").whole();
   offset.run(|given| {
      let audio = open(given)?;
      audio.set_offset(given.text("key"), given.whole("offset"))?;
      save(&audio)
   });
   let banks = group.command(
      "banks",
      "the voice banks with the windows sets read from them and their overlaps",
   );
   banks.run(|given| {
      for bank in open(given)?.banks() {
         println!("{}: {} voices", bank.key, bank.length);

         for (set, first) in &bank.windows {
            println!("   {set}: voices {first}-{}", first + SET_VOICES - 1);
         }

         for (one, other, count) in bank.overlaps() {
            println!("   {one} and {other} share {count} voices");
         }
      }

      Ok(DONE)
   });
   let add = group.command("bank-add", "a new, empty voice bank");
   add.argument("name");
   add.run(|given| {
      let audio = open(given)?;
      println!("{}", audio.add_bank(given.text("name"))?);
      save(&audio)
   });
}

fn show_set(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let key = given.text("key");
   let count = usize::try_from(given.whole("count")).unwrap_or_default();
   let window = audio.window(key)?;

   for entry in audio.window_voices(key, count)? {
      if entry.voice.is_none() && !given.flag("all") {
         continue;
      }

      let readers = entry
         .position
         .map(|position| audio.sets_reading(&window.container, position));
      let others: Vec<String> = readers
         .into_iter()
         .flatten()
         .filter(|other| other != key)
         .collect();
      let also = if others.is_empty() {
         String::new()
      } else {
         format!("  (also {})", others.join(", "))
      };
      println!("{:3}: {}{also}", entry.index, voice_line(entry.voice.as_ref()));
   }

   Ok(DONE)
}

/// The fields of words such as "duty=2"; those to take off have no value.
fn fields(words: &[String]) -> Outcome<JsonObject> {
   let mut fields = JsonObject::new();

   for word in words {
      let Some((name, text)) = word.split_once('=') else {
         refuse!("{}: fields look like FIELD=VALUE", repr_text(word));
      };
      let value = if text == REMOVE_WORD {
         Json::Null
      } else {
         value(text)
      };
      fields.insert(name.to_string(), value);
   }

   Ok(fields)
}

fn set_fields(voice: &mut Json, fields: JsonObject) {
   for (name, value) in fields {
      if value.is_null() {
         voice.remove(&name);
      } else {
         voice.set(&name, value);
      }
   }
}

fn register_voices(group: &mut Parser) {
   let voice = group.command("voice", "one voice of a set's window (JSON), the sets sharing it");
   voice.argument("set");
   voice.argument("index").whole();
   voice.run(|given| {
      let audio = open(given)?;
      let index = index(&audio, given)?;
      let window = audio.window(given.text("set"))?;
      let position = window.offset + index;
      let voice = voice_of(&audio, given)?;
      println!("{}", ONE_LINE.format(voice.as_ref().unwrap_or(&Json::Null)));

      if voice.is_some() {
         let readers = audio.sets_reading(&window.container, position).join(", ");
         println!("{} voice {position}; read by {readers}", window.container);
      } else {
         println!("past the end of {}: a none voice", window.container);
      }

      Ok(DONE)
   });
   let set = group.command(
      "voice-set",
      "a voice's fields FIELD=VALUE (JSON values; kind=KIND starts a new voice of that kind; - removes a field)",
   );
   set.argument("set");
   set.argument("index").whole();
   set.argument("fields").some();
   set.run(|given| {
      let audio = open(given)?;
      let mut fields = fields(&given.list("fields"))?;
      let old = voice_of(&audio, given)?.unwrap_or_else(|| Json::object([("kind", "none".into())]));
      let mut voice = match fields.shift_remove("kind") {
         Some(kind) => audio.new_voice(&plain(&kind), Some(&old))?,
         None => old,
      };
      set_fields(&mut voice, fields);
      let line = voice_line(Some(&voice));
      audio.set_voice(given.text("set"), given.whole("index"), voice)?;
      println!("{line}");
      save(&audio)
   });
   let add = group.command(
      "voice-add",
      "append a voice to a bank or a set with its own voices: KIND [FIELD=VALUE ...]",
   );
   add.argument("container");
   add.argument("kind")
      .help(format!("a voice kind: {}", VOICE_KINDS.join(", ")));
   add.argument("fields").any();
   add.run(|given| {
      let audio = open(given)?;
      let mut voice = audio.new_voice(given.text("kind"), None)?;
      set_fields(&mut voice, fields(&given.list("fields"))?);
      let line = voice_line(Some(&voice));
      println!(
         "voice {}: {line}",
         audio.add_voice(given.text("container"), voice)?
      );
      save(&audio)
   });
   let envelope = group.command("envelope", "a voice's envelope curve (level per frame)");
   envelope.argument("set");
   envelope.argument("index").whole();
   envelope
      .argument("--held")
      .whole()
      .default(DEFAULT_HELD)
      .help("frames the note is held");
   envelope.run(show_envelope);
}

fn show_envelope(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let has_envelope = |voice: &Json| !matches!(voice.text("kind"), Some("none" | "split" | "drums"));
   let Some(voice) = voice_of(&audio, given)?.filter(has_envelope) else {
      refuse!(
         "{} voice {} has no envelope",
         given.text("set"),
         given.whole("index")
      );
   };
   let envelope = Envelope::of(&voice);
   let held = given.whole("held");
   println!(
      "{}; level per frame (full {}), note held {held} frames:",
      voice_line(Some(&voice)),
      envelope.full()
   );
   let levels: Vec<String> = envelope.levels(held).iter().map(ToString::to_string).collect();
   println!("{}", levels.join(" "));
   Ok(DONE)
}

fn register_keymaps(group: &mut Parser) {
   let keymaps = group.command("keymaps", "the keymaps as key splits");
   keymaps.run(|given| {
      let audio = open(given)?;
      let data = audio.document.data();

      for keymap in data.entries(Kind::Keymap.section()) {
         let ranges: Vec<String> = key_ranges(keymap.entries("entries"))
            .iter()
            .map(|range| format!("{} -> {}", range.keys(), plain(&range.entry)))
            .collect();
         println!("{}: {}", shown(keymap, "key"), ranges.join(", "));
      }

      Ok(DONE)
   });
   let add = group.command("keymap-add", "a new keymap (every key on one entry)");
   add.argument("name");
   add.argument("--value").whole().default(0);
   add.run(|given| {
      let audio = open(given)?;
      println!("{}", audio.add_keymap(given.text("name"), given.whole("value"))?);
      save(&audio)
   });
   let set = group.command(
      "keymap-set",
      "a key split: FIRST LAST ENTRY (keys as numbers or names, c4 = 60)",
   );
   set.argument("key");
   set.argument("first");
   set.argument("last");
   set.argument("value").whole();
   set.run(|given| {
      let audio = open(given)?;
      let first = parse_key(given.text("first"), "key")?;
      let last = parse_key(given.text("last"), "key")?;
      audio.set_keys(given.text("key"), first, last, given.whole("value"))?;
      save(&audio)
   });
   let split = group.command("split", "what a split voice plays per key split");
   split.argument("set");
   split.argument("index").whole();
   split.run(|given| {
      let audio = open(given)?;
      let is_split = |voice: &Json| voice.text("kind") == Some("split");
      let Some(voice) = voice_of(&audio, given)?.filter(is_split) else {
         refuse!(
            "{} voice {} is not a split voice",
            given.text("set"),
            given.whole("index")
         );
      };

      for (range, voice) in audio.split_voices(&voice)? {
         let entry = plain(&range.entry);
         println!("{}: entry {entry}: {}", range.keys(), voice_line(voice.as_ref()));
      }

      Ok(DONE)
   });
   let drums = group.command("drums", "a drum set: the voice each key plays");
   drums.argument("set");
   drums.run(|given| {
      let voices = open(given)?.window_voices(given.text("set"), SET_VOICES)?;
      let heard = voices.iter().filter(|entry| {
         let kind = entry.voice.as_ref().map(|voice| voice.text("kind"));
         kind.is_some_and(|kind| kind != Some("none"))
      });

      for entry in heard {
         let key = key_name(entry.index as i64);
         println!("{:3} {key:5} {}", entry.index, voice_line(entry.voice.as_ref()));
      }

      Ok(DONE)
   });
}

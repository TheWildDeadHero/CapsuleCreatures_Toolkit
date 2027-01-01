//! Checks an audio manifest and reads the songs and samples it names.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::assembler::{Assembled, MAX_TRACKS, assemble};
use super::commands::BYTE_MAX;
use super::decoder::song_problems;
use super::dpcm;
use super::midi;
use super::voices::{KnownKeys, check_voice};
use super::wav_sample::{DPCM4, PCM8};
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, repr, repr_text};

/// The schema of an audio manifest.
pub const AUDIO_SCHEMA: &str = "capsule.audio/1";

/// The rates the mixer can have, in samples per second.
pub const RATES: [i64; 12] = [
   5734, 7884, 10512, 13379, 15768, 18157, 21024, 26758, 31536, 36314, 40137, 42048,
];

/// Channels for samples.
pub const CHANNELS: (i64, i64) = (1, 12);
/// Highest master volume.
pub const MAX_MASTER_VOLUME: i64 = 15;
/// Bits of the converter to sound.
const DAC_BITS: (i64, i64) = (6, 9);
/// Players of a table at most.
const MAX_PLAYERS: usize = 8;
/// Tracks of all players together at most.
pub const MAX_ALL_TRACKS: i64 = 40;
/// Tracks of the two players of clips.
pub const CLIP_TRACKS: i64 = 4;
/// Sounds of a table at most.
const MAX_SOUNDS: usize = 0xFFFF;
/// Voices an instrument set reads.
pub const SET_VOICES: usize = 128;
/// Entries of a keymap: one per key.
pub const KEYMAP_ENTRIES: usize = 128;
/// Hex digits of a wave.
pub const WAVE_DIGITS: usize = 32;
/// Highest numbers of 16 and 32 bits.
const WORD_MAX: i64 = 0xFFFF;
const LONG_MAX: i64 = 0xFFFF_FFFF;
/// Highest priority and reverb of a song.
pub const MAX_PRIORITY: i64 = 255;
/// See [`MAX_PRIORITY`].
pub const MAX_REVERB: i64 = 127;

/// What a mixer has when the manifest does not say it.
pub const DEFAULT_RATE: i64 = 13379;
/// See [`DEFAULT_RATE`].
pub const DEFAULT_CHANNELS: i64 = 5;
/// See [`DEFAULT_RATE`].
pub const DEFAULT_MASTER_VOLUME: i64 = 12;
/// See [`DEFAULT_RATE`].
pub const DEFAULT_DAC_BITS: i64 = 8;

/// Where the files a manifest names are read from.
pub trait DataFiles {
   /// The bytes of a file.
   fn read(&self, file: &str) -> Outcome<Vec<u8>>;
}

/// The files in a manifest's folder.
pub struct FolderFiles<'a>(pub &'a Path);

impl DataFiles for FolderFiles<'_> {
   fn read(&self, file: &str) -> Outcome<Vec<u8>> {
      let path: PathBuf = self.0.join(file).components().collect();
      std::fs::read(&path).map_err(|problem| StudioError::new(system_message(&problem, &path)))
   }
}

/// The data of a manifest.
#[derive(Clone, Debug, Default)]
pub struct AudioSet {
   /// The bytes of every sample, with zeros up to the last byte playback reads.
   pub samples: HashMap<String, Vec<u8>>,
   /// Every song's commands.
   pub songs: HashMap<String, Assembled>,
   /// What the build tells without refusing.
   pub notes: Vec<String>,
}

/// A whole number as Python takes one: true and false are none.
pub fn whole_of(value: Option<&Json>) -> Option<i64> {
   value.and_then(Json::as_integer)
}

/// Checks a whole number of an object. One that is wrong counts as the lowest.
pub(super) fn whole_field(
   entry: &Json,
   name: &str,
   (lowest, highest): (i64, i64),
   place: &str,
   problems: &mut Vec<String>,
   default: Option<i64>,
) -> i64 {
   let value = match entry.get(name) {
      Some(value) => value.clone(),
      None => default.map_or(Json::Null, Json::Integer),
   };

   match value
      .as_integer()
      .filter(|value| (lowest..=highest).contains(value))
   {
      Some(value) => value,
      None => {
         problems.push(format!(
            "{place}: '{name}' must be an integer {lowest}-{highest}, got {}",
            repr(&value)
         ));
         lowest
      }
   }
}

/// The entries of a section that have a key.
type Keyed<'a> = IndexMap<&'a str, &'a Json>;

/// Checks a manifest.
struct Checker<'a> {
   manifest: &'a Json,
   files: &'a dyn DataFiles,
   problems: Vec<String>,
   set: AudioSet,
}

impl<'a> Checker<'a> {
   fn tell(&mut self, problem: impl Into<String>) {
      self.problems.push(problem.into());
   }

   fn keyed(&mut self, section: &str, kind: &str) -> Keyed<'a> {
      let mut found = Keyed::new();
      // What is no list is read as Python does: a text by its letters, an object by its keys.
      let strays = match self.manifest.get(section) {
         Some(Json::Text(text)) => text.chars().count(),
         Some(Json::Object(entries)) => entries.len(),
         _ => 0,
      };

      for index in 0..strays {
         self.tell(format!("{section}[{index}]: an object with a 'key' is expected"));
      }

      for (index, entry) in self.manifest.entries(section).iter().enumerate() {
         let place = format!("{section}[{index}]");
         let Some(key) = entry.text("key") else {
            self.tell(format!("{place}: an object with a 'key' is expected"));
            continue;
         };

         if !key.strip_prefix(kind).is_some_and(|name| name.starts_with(':')) {
            self.tell(format!(
               "{place}: key {} must start with '{kind}:'",
               repr_text(key)
            ));
         }

         if found.insert(key, entry).is_some() {
            self.tell(format!("{place}: key {} given twice", repr_text(key)));
         }
      }

      found
   }

   fn number(
      &mut self,
      entry: &Json,
      name: &str,
      range: (i64, i64),
      place: &str,
      default: Option<i64>,
   ) -> i64 {
      whole_field(entry, name, range, place, &mut self.problems, default)
   }

   fn mixer(&mut self) {
      let nothing = Json::object([]);
      let mixer = self.manifest.get("mixer").unwrap_or(&nothing);
      let is_rate = match mixer.get("rate") {
         None => true,
         Some(rate) => RATES.iter().any(|known| *rate == Json::Integer(*known)),
      };

      if !is_rate {
         let rates: Vec<String> = RATES.iter().map(ToString::to_string).collect();
         self.tell(format!("mixer: 'rate' must be one of ({})", rates.join(", ")));
      }

      let numbers = [
         ("channels", CHANNELS, DEFAULT_CHANNELS),
         ("master_volume", (0, MAX_MASTER_VOLUME), DEFAULT_MASTER_VOLUME),
         ("dac_bits", DAC_BITS, DEFAULT_DAC_BITS),
      ];

      for (name, range, default) in numbers {
         self.number(mixer, name, range, "mixer", Some(default));
      }

      let output = mixer.get("output").map_or(Some("stereo"), Json::as_text);

      if !matches!(output, Some("stereo" | "mono")) {
         self.tell("mixer: 'output' must be stereo or mono");
      }
   }

   /// Checks the players and gives their names.
   fn players(&mut self) -> Vec<&'a str> {
      let players = match self.manifest.get("players") {
         None => &[][..],
         Some(players) => match players.as_array().filter(|players| players.len() <= MAX_PLAYERS) {
            Some(players) => players.as_slice(),
            None => {
               self.tell(format!("players: at most {MAX_PLAYERS}"));
               &[]
            }
         },
      };
      let mut names = Vec::new();
      let mut total = CLIP_TRACKS;

      for (index, player) in players.iter().enumerate() {
         let place = format!("players[{index}]");
         let Some(name) = player.text("name") else {
            self.tell(format!("{place}: needs a 'name'"));
            continue;
         };
         names.push(name);
         total += self.number(player, "tracks", (1, MAX_TRACKS as i64), &place, None);

         if player
            .get("start_check")
            .is_some_and(|check| check.as_bool().is_none())
         {
            self.tell(format!("{place}: 'start_check' must be true or false"));
         }
      }

      if total > MAX_ALL_TRACKS {
         self.tell(format!(
            "players: {total} tracks with the clip players' {CLIP_TRACKS} (at most {MAX_ALL_TRACKS})"
         ));
      }

      names
   }

   fn samples(&mut self, samples: &Keyed<'a>) {
      for (key, entry) in samples {
         let data = self.sample(entry, &format!("samples {key}"));
         self.set.samples.insert(key.to_string(), data);
      }
   }

   fn sample(&mut self, entry: &Json, place: &str) -> Vec<u8> {
      let format = entry.get("format").map_or(Some(PCM8), Json::as_text);

      if !matches!(format, Some(PCM8 | DPCM4)) {
         self.tell(format!("{place}: 'format' must be one of ('{PCM8}', '{DPCM4}')"));
      }

      self.number(entry, "pitch", (0, LONG_MAX), place, None);
      let length = self.number(entry, "length", (1, LONG_MAX), place, None);
      let is_loop = match entry.get("loop") {
         None => false,
         Some(value) => value.as_bool().unwrap_or_else(|| {
            self.tell(format!("{place}: 'loop' must be true or false"));
            value.is_true()
         }),
      };
      let start = self.number(entry, "loop_start", (0, LONG_MAX), place, Some(0));

      if is_loop && start >= length {
         self.tell(format!(
            "{place}: loop_start {start} must be below length {length}"
         ));
      }

      let Some(file) = entry.get("data") else {
         self.tell(format!(
            "{place}: 'data' names the sample's bytes ('wav' sources go through tools/audio/wav_sample.py)"
         ));
         return Vec::new();
      };
      let Some(file) = file.as_text() else {
         self.tell(format!("{place}: 'data' must be a file name, got {}", repr(file)));
         return Vec::new();
      };

      match self.files.read(file) {
         Ok(data) => self.padded(data, format == Some(DPCM4), length, place),
         Err(problem) => {
            self.tell(format!("{place}: {problem}"));
            Vec::new()
         }
      }
   }

   /// The bytes of a sample with zeros behind them, as many as playback reads.
   fn padded(&mut self, mut data: Vec<u8>, is_dpcm: bool, length: i64, place: &str) -> Vec<u8> {
      let length = length as u64;
      let needed = if is_dpcm {
         dpcm::bytes_needed(length)
      } else {
         length + 1
      };

      if (data.len() as u64) < needed {
         self.set.notes.push(format!(
            "{place}: {} bytes, padded with zeros to {needed} (playback reads them)",
            data.len()
         ));

         // The zeros of a length nobody has the memory for are not made: the renderer reads zeros there anyway.
         const MOST_ZEROS: u64 = 1 << 26;
         data.resize(data.len().max(needed.min(MOST_ZEROS) as usize), 0);
      }

      data
   }

   fn waves(&mut self, waves: &Keyed<'a>) {
      for (key, entry) in waves {
         let is_wave = entry
            .text("data")
            .is_some_and(|data| data.len() == WAVE_DIGITS && data.bytes().all(|c| c.is_ascii_hexdigit()));

         if !is_wave {
            self.tell(format!("waves {key}: 'data' must be {WAVE_DIGITS} hex nibbles"));
         }
      }
   }

   fn keymaps(&mut self, keymaps: &Keyed<'a>) {
      for (key, entry) in keymaps {
         let is_entry = |value: &Json| {
            let number = value.as_integer().or(value.as_bool().map(i64::from));
            number.is_some_and(|number| (0..=BYTE_MAX).contains(&number))
         };
         let is_keymap = entry
            .list("entries")
            .is_some_and(|entries| entries.len() == KEYMAP_ENTRIES && entries.iter().all(is_entry));

         if !is_keymap {
            self.tell(format!(
               "keymaps {key}: 'entries' must be {KEYMAP_ENTRIES} integers 0-{BYTE_MAX}"
            ));
         }
      }
   }

   fn voices(&mut self, voices: &[Json], place: &str, keys: &KnownKeys) {
      for (index, voice) in voices.iter().enumerate() {
         check_voice(
            Some(voice),
            &format!("{place} voices[{index}]"),
            keys,
            &mut self.problems,
         );
      }
   }

   fn banks(&mut self, banks: &Keyed<'a>, keys: &KnownKeys) {
      for (key, entry) in banks {
         let place = format!("voice_banks {key}");

         match entry.list("voices") {
            Some(voices) => self.voices(voices, &place, keys),
            None => self.tell(format!("{place}: 'voices' must be a list")),
         }
      }
   }

   fn instruments(&mut self, sets: &Keyed<'a>, keys: &KnownKeys) {
      for (key, entry) in sets {
         let place = format!("instrument_sets {key}");

         if let Some(voices) = entry.get("voices") {
            match voices.as_array().filter(|voices| voices.len() <= SET_VOICES) {
               Some(voices) => self.voices(voices, &place, keys),
               None => self.tell(format!(
                  "{place}: 'voices' must be a list of at most {SET_VOICES}"
               )),
            }
         } else if entry.text("bank").is_some_and(|bank| keys.banks.contains(bank)) {
            self.number(entry, "offset", (0, WORD_MAX), &place, Some(0));
         } else {
            self.tell(format!("{place}: needs 'voices', or a 'bank' and an 'offset'"));
         }
      }
   }

   fn songs(&mut self, songs: &Keyed<'a>, keys: &KnownKeys) {
      for (key, entry) in songs {
         let place = format!("songs {key}");

         if !entry
            .text("instruments")
            .is_some_and(|set| keys.instruments.contains(set))
         {
            self.tell(format!("{place}: 'instruments' must name an instruments: key"));
         }

         self.number(entry, "priority", (0, MAX_PRIORITY), &place, Some(0));

         if entry.given("reverb").is_some() {
            self.number(entry, "reverb", (0, MAX_REVERB), &place, None);
         }

         match load_song(entry, self.files, &place) {
            Ok(song) => {
               self
                  .problems
                  .extend(song_problems(&song.data, &song.tracks, &place));
               self.set.songs.insert(key.to_string(), song);
            }
            Err(problem) => self.tell(problem.message()),
         }
      }
   }

   fn clips(&mut self, clips: &Keyed<'a>, keys: &KnownKeys) {
      for (key, entry) in clips {
         if let Some(other) = entry.get("reverse_of") {
            let is_clip = other
               .as_text()
               .and_then(|other| clips.get(other))
               .is_some_and(|other| other.has("voice"));

            if !is_clip {
               self.tell(format!(
                  "clips {key}: 'reverse_of' must name a clip with a 'voice'"
               ));
            }

            continue;
         }

         let voice = entry.get("voice");
         check_voice(voice, &format!("clips {key} voice"), keys, &mut self.problems);

         if voice.is_some_and(|voice| voice.as_object().is_some() && voice.text("kind") != Some("sample")) {
            self.tell(format!("clips {key}: a clip's voice is a sample voice"));
         }
      }
   }

   fn song_table(&mut self, players: &[&str], songs: &Keyed<'a>) {
      let table = match self.manifest.get("song_table") {
         None => &[][..],
         Some(table) => match table.as_array().filter(|table| table.len() <= MAX_SOUNDS) {
            Some(table) => table.as_slice(),
            None => {
               self.tell("song_table: a list of at most 65535 entries");
               &[]
            }
         },
      };

      for (index, entry) in table.iter().enumerate() {
         let place = format!("song_table[{index}]");

         if entry.as_object().is_none() {
            self.tell(format!("{place}: an object is expected"));
            continue;
         }

         let is_song = |song: &Json| song.as_text().is_some_and(|song| songs.contains_key(song));

         if entry.given("song").is_some_and(|song| !is_song(song)) {
            self.tell(format!("{place}: 'song' must name a song: key or be null"));
         }

         if !entry
            .text("player")
            .is_some_and(|player| players.contains(&player))
         {
            self.tell(format!("{place}: 'player' must name a player"));
         }

         let is_name = |name: &Json| name.as_text().is_some_and(|name| name.contains(':'));

         if entry.get("name").is_some_and(|name| !is_name(name)) {
            self.tell(format!("{place}: 'name' is an Asset Key 'kind:NAME'"));
         }
      }
   }

   fn run(&mut self) {
      self.mixer();
      let players = self.players();
      let samples = self.keyed("samples", "sample");
      let waves = self.keyed("waves", "wave");
      let keymaps = self.keyed("keymaps", "keymap");
      let banks = self.keyed("voice_banks", "bank");
      let sets = self.keyed("instrument_sets", "instruments");
      let songs = self.keyed("songs", "song");
      let clips = self.keyed("clips", "clip");
      let names = |entries: &Keyed| entries.keys().map(ToString::to_string).collect();
      let compressed = samples
         .iter()
         .filter(|(_, entry)| entry.text("format") == Some(DPCM4));
      let keys = KnownKeys {
         compressed: Some(compressed.map(|(key, _)| key.to_string()).collect()),
         samples: names(&samples),
         waves: names(&waves),
         keymaps: names(&keymaps),
         banks: names(&banks),
         instruments: names(&sets),
         songs: names(&songs),
      };
      self.samples(&samples);
      self.waves(&waves);
      self.keymaps(&keymaps);
      self.banks(&banks, &keys);
      self.instruments(&sets, &keys);
      self.songs(&songs, &keys);
      self.clips(&clips, &keys);
      self.song_table(&players, &songs);
   }
}

/// A song's commands: its bytes and tracks, its text form, or its MIDI file converted.
pub fn load_song(entry: &Json, files: &dyn DataFiles, place: &str) -> Outcome<Assembled> {
   let refused = |problem: String| StudioError::new(format!("{place}: {problem}"));
   let file = |name: &str| {
      let value = entry.get(name)?;
      Some(
         value
            .as_text()
            .ok_or_else(|| refused(format!("'{name}' must be a file name, got {}", repr(value)))),
      )
   };
   let read = |file: &str| files.read(file).map_err(|problem| refused(problem.to_string()));

   if let Some(file) = file("asm") {
      let file = file?;
      let text = String::from_utf8(read(file)?).map_err(|_| refused(format!("{file} is no UTF-8 text")))?;
      return assemble(&text, &format!("{place} {file}"));
   }

   if let Some(file) = file("data") {
      let data = read(file?)?;
      let offset = |track: &Json| track.as_integer().or(track.as_bool().map(i64::from));
      let tracks: Option<Vec<i64>> = entry
         .list("tracks")
         .and_then(|tracks| tracks.iter().map(offset).collect());
      return match tracks {
         Some(tracks) => Ok(Assembled { data, tracks }),
         None => Err(refused(
            "'tracks' must list each track's start offset".to_string(),
         )),
      };
   }

   if let Some(file) = file("midi") {
      let file = file?;
      let data = read(file)?;
      let song = midi::Options::of_entry(entry)
         .and_then(|options| midi::convert(&data, &options, "song"))
         .map_err(|problem| StudioError::new(format!("{place} {file}: {problem}")))?;
      return Ok(Assembled {
         data: song.data,
         tracks: song.tracks.into_iter().map(i64::from).collect(),
      });
   }

   Err(refused(
      "a song needs 'data' + 'tracks', 'asm' or 'midi'".to_string(),
   ))
}

/// Finds what is wrong with a manifest, in the build's words, and reads the data it names.
pub fn check(manifest: &Json, files: &dyn DataFiles) -> (Vec<String>, AudioSet) {
   if manifest.text("schema") != Some(AUDIO_SCHEMA) {
      return (
         vec![format!("schema must be {}", repr_text(AUDIO_SCHEMA))],
         AudioSet::default(),
      );
   }

   let mut checker = Checker {
      manifest,
      files,
      problems: Vec::new(),
      set: AudioSet::default(),
   };
   checker.run();
   (checker.problems, checker.set)
}

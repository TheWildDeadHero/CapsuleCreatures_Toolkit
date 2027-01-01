//! The table the renderer plays: what a game's build compiles from an audio manifest.

use std::collections::HashMap;

use crate::compilers::audio::banks::Banks;
use crate::compilers::audio::checks::{
   DEFAULT_CHANNELS, DEFAULT_MASTER_VOLUME, DEFAULT_RATE, KEYMAP_ENTRIES, RATES,
};
use crate::compilers::audio::table_code::{REVERB_SET, clip_voices};
use crate::compilers::audio::voices::{FLAG_EVEN_PITCH, FLAG_FIXED_RATE, FLAG_REVERSE, VOICE_KINDS};
use crate::compilers::audio::wav_sample::{BASE_KEY, DPCM4};
use crate::compilers::audio::{AudioSet, dpcm};
use crate::json::Json;

/// Bytes of a wave.
pub const WAVE_BYTES: usize = 16;

/// The bits of a voice's kind that name it; the others change how it plays.
const KIND_BITS: u8 = 0x0F;
/// Kinds of voices, by the engine's number.
pub const NO_VOICE: u8 = 0;
/// A square wave that slides: the first of the four tone channels.
pub const SQUARE_SWEEP: u8 = 2;
/// Noise: the last of the tone channels.
pub const NOISE: u8 = 5;
/// A voice for each part of the keys.
pub const SPLIT: u8 = 6;
/// A voice for each key.
pub const DRUMS: u8 = 7;

/// A sample with its bytes unpacked.
#[derive(Clone, Debug, Default)]
pub struct SampleData {
   /// Hertz times 1024 at the base key.
   pub pitch: u32,
   /// Whether it loops.
   pub is_loop: bool,
   /// Whether its data was compressed.
   pub is_compressed: bool,
   /// Where the loop begins.
   pub loop_start: u32,
   /// Samples played.
   pub length: u32,
   /// The samples, and those behind them that playback reads.
   pub levels: Vec<i8>,
}

impl SampleData {
   /// A sample; before the first is what the engine finds there, and behind the last there is nothing.
   pub fn level(&self, at: i32) -> i32 {
      match usize::try_from(at) {
         Ok(at) => self.levels.get(at).copied().unwrap_or_default().into(),
         Err(_) => i32::from(self.length.to_be_bytes()[0] as i8),
      }
   }
}

/// What a voice plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
   /// A sample.
   Sample(usize),
   /// A wave.
   Wave(usize),
   /// The voices from one of a bank on.
   Voices(usize, usize),
   /// A square's duty or a noise's period.
   Value(u8),
}

/// A voice as the engine keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
   /// Its kind and what changes how it plays.
   pub kind: u8,
   /// Its base key; as a drum the key it plays.
   pub key: u8,
   /// The length of a tone.
   pub tone_length: u8,
   /// A drum's place between left and right, or a tone's slide.
   pub pan_sweep: u8,
   /// What it plays.
   pub source: Source,
   /// Attack, decay, sustain and release.
   pub envelope: [u8; 4],
   /// The keymap of a split voice.
   pub keymap: usize,
}

impl Voice {
   /// A voice that is silent.
   pub const SILENT: Self = Self {
      kind: NO_VOICE,
      key: 0,
      tone_length: 0,
      pan_sweep: 0,
      source: Source::Value(0),
      envelope: [0; 4],
      keymap: 0,
   };
}

/// The kind of a voice without what changes how it plays.
pub fn plain_kind(kind: u8) -> u8 {
   kind & KIND_BITS
}

/// Whether a kind plays on a tone channel.
pub fn is_tone(kind: u8) -> bool {
   (SQUARE_SWEEP..=NOISE).contains(&plain_kind(kind))
}

/// A song's commands and what they play.
#[derive(Clone, Debug, Default)]
pub struct SongData {
   /// Its priority.
   pub priority: u8,
   /// The reverb it sets, with a bit that says so; 0 leaves the mixer's.
   pub reverb: u8,
   /// The bank and the first voice of its instrument set.
   pub window: (usize, usize),
   /// The commands of every track.
   pub data: Vec<u8>,
   /// Where each track begins.
   pub tracks: Vec<u16>,
}

/// A player of the table.
#[derive(Clone, Copy, Debug)]
pub struct PlayerSetup {
   /// Its tracks.
   pub tracks: u8,
   /// Whether it refuses songs of a lower priority than its own.
   pub has_start_check: bool,
}

/// The table of a manifest.
#[derive(Clone, Debug, Default)]
pub struct Table {
   /// The samples.
   pub samples: Vec<SampleData>,
   /// The waves.
   pub waves: Vec<[u8; WAVE_BYTES]>,
   /// The keymaps.
   pub keymaps: Vec<[u8; KEYMAP_ENTRIES]>,
   /// The voices of the banks, the silent ones at their ends included.
   pub banks: Vec<Vec<Voice>>,
   /// The songs.
   pub songs: Vec<SongData>,
   /// The song of each sound, if it has one, and its player.
   pub sounds: Vec<(Option<usize>, usize)>,
   /// The players.
   pub players: Vec<PlayerSetup>,
   /// The voices of the clips.
   pub clips: Vec<Voice>,
   /// The mixer's rate, by its place in the list of rates.
   pub rate: usize,
   /// Channels for samples.
   pub channels: usize,
   /// The master volume.
   pub master_volume: u8,
   /// Whether it starts in mono.
   pub is_mono: bool,
}

/// The place of each key in a section.
fn places<'a>(manifest: &'a Json, section: &str) -> HashMap<&'a str, usize> {
   let entries = manifest.entries(section).iter().enumerate();
   entries
      .filter_map(|(index, entry)| Some((entry.text("key")?, index)))
      .collect()
}

/// A number of an entry, or 0.
fn number(entry: &Json, name: &str) -> i64 {
   entry.integer(name).unwrap_or_default()
}

fn is_set(entry: &Json, name: &str) -> bool {
   entry.get(name).is_some_and(Json::is_true)
}

/// What the voices of a manifest name.
struct Names<'a> {
   samples: HashMap<&'a str, usize>,
   waves: HashMap<&'a str, usize>,
   keymaps: HashMap<&'a str, usize>,
   banks: &'a Banks<'a>,
}

impl Names<'_> {
   fn voice(&self, voice: Option<&Json>, is_reversed: bool) -> Voice {
      let Some(voice) = voice else {
         return Voice::SILENT;
      };
      let kind = voice.text("kind").unwrap_or_default();
      let code = VOICE_KINDS
         .iter()
         .position(|known| *known == kind)
         .unwrap_or_default() as u8;
      let place = |names: &HashMap<&str, usize>, field: &str| {
         let place = voice.text(field).and_then(|key| names.get(key));
         place.copied().unwrap_or_default()
      };
      let mut made = Voice {
         kind: code,
         key: voice.integer("key").unwrap_or(BASE_KEY) as u8,
         tone_length: 0,
         pan_sweep: number(voice, "pan_sweep") as u8,
         source: Source::Value(0),
         envelope: ["attack", "decay", "sustain", "release"].map(|name| number(voice, name) as u8),
         keymap: 0,
      };

      match code {
         NO_VOICE => return Voice::SILENT,
         SPLIT | DRUMS => {
            let window = voice.text("instruments").and_then(|set| self.banks.window(set));
            let (bank, first) = window.unwrap_or_default();
            made.key = number(voice, "key") as u8;
            made.source = Source::Voices(bank, first);
            made.envelope = [0; 4];
            made.keymap = place(&self.keymaps, "keymap");
            return made;
         }
         _ if !is_tone(code) => {
            made.kind |= if is_set(voice, "fixed_rate") {
               FLAG_FIXED_RATE as u8
            } else {
               0
            };
            made.kind |= if is_reversed || is_set(voice, "reverse") {
               FLAG_REVERSE as u8
            } else {
               0
            };
            made.source = Source::Sample(place(&self.samples, "sample"));
            return made;
         }
         _ => (),
      }

      made.kind |= if is_set(voice, "even_pitch") {
         FLAG_EVEN_PITCH as u8
      } else {
         0
      };
      made.tone_length = number(voice, "length") as u8;
      made.source = match kind {
         "wave" => Source::Wave(place(&self.waves, "wave")),
         "noise" => Source::Value(number(voice, "period") as u8),
         _ => Source::Value(number(voice, "duty") as u8),
      };

      if code == SQUARE_SWEEP {
         made.pan_sweep = voice.integer("sweep").map_or(made.pan_sweep, |sweep| sweep as u8);
      }

      made
   }
}

fn sample(entry: &Json, data: &[u8]) -> SampleData {
   let is_compressed = entry.text("format") == Some(DPCM4);
   SampleData {
      pitch: number(entry, "pitch") as u32,
      is_loop: is_set(entry, "loop"),
      is_compressed,
      loop_start: number(entry, "loop_start") as u32,
      length: number(entry, "length") as u32,
      levels: if is_compressed {
         dpcm::unpacked(data)
      } else {
         data.iter().map(|byte| *byte as i8).collect()
      },
   }
}

/// The bytes of a wave's digits.
pub fn wave_bytes(digits: &str) -> [u8; WAVE_BYTES] {
   std::array::from_fn(|index| {
      let pair = digits.get(index * 2..index * 2 + 2);
      pair
         .and_then(|pair| u8::from_str_radix(pair, 16).ok())
         .unwrap_or_default()
   })
}

impl Table {
   /// The table of a manifest that was checked, with the data it names.
   pub fn new(manifest: &Json, set: &AudioSet) -> Self {
      let banks = Banks::of(manifest);
      let names = Names {
         samples: places(manifest, "samples"),
         waves: places(manifest, "waves"),
         keymaps: places(manifest, "keymaps"),
         banks: &banks,
      };
      let key = |entry: &'_ Json| entry.text("key").unwrap_or_default().to_string();
      let samples = manifest.entries("samples").iter().map(|entry| {
         let data = set.samples.get(&key(entry));
         sample(entry, data.map(Vec::as_slice).unwrap_or_default())
      });
      let songs = manifest.entries("songs").iter().map(|entry| {
         let song = set.songs.get(&key(entry)).cloned().unwrap_or_default();
         let reverb = entry.integer("reverb").map_or(0, |reverb| REVERB_SET | reverb);
         let window = entry.text("instruments").and_then(|set| banks.window(set));
         SongData {
            priority: number(entry, "priority") as u8,
            reverb: reverb as u8,
            window: window.unwrap_or_default(),
            data: song.data,
            tracks: song.tracks.into_iter().map(|start| start as u16).collect(),
         }
      });
      let keymaps = manifest.entries("keymaps").iter().map(|entry| {
         let entries = entry.entries("entries");
         std::array::from_fn(|key| {
            let entry = entries.get(key);
            let number = entry.and_then(|entry| entry.as_integer().or(entry.as_bool().map(i64::from)));
            number.unwrap_or_default() as u8
         })
      });
      let players = manifest.entries("players");
      let song_places = places(manifest, "songs");
      let sounds = manifest.entries("song_table").iter().map(|entry| {
         let song = entry.text("song").and_then(|song| song_places.get(song));
         let is_player = |player: &Json| player.get("name") == entry.get("player");
         let player = players.iter().rposition(is_player);
         (song.copied(), player.unwrap_or_default())
      });
      let mixer = manifest.get("mixer");
      let mixer_number =
         |name: &str, default: i64| mixer.and_then(|mixer| mixer.integer(name)).unwrap_or(default);
      let rate = mixer_number("rate", DEFAULT_RATE);

      Self {
         samples: samples.collect(),
         waves: (manifest.entries("waves").iter())
            .map(|entry| wave_bytes(entry.text("data").unwrap_or_default()))
            .collect(),
         keymaps: keymaps.collect(),
         banks: (0..banks.count())
            .map(|bank| {
               banks
                  .voices(bank)
                  .map(|voice| names.voice(voice, false))
                  .collect()
            })
            .collect(),
         songs: songs.collect(),
         sounds: sounds.collect(),
         players: players
            .iter()
            .map(|player| PlayerSetup {
               tracks: number(player, "tracks") as u8,
               has_start_check: is_set(player, "start_check"),
            })
            .collect(),
         clips: clip_voices(manifest)
            .map(|(voice, is_reversed)| names.voice(voice, is_reversed))
            .collect(),
         rate: RATES.iter().position(|known| *known == rate).unwrap_or_default(),
         channels: mixer_number("channels", DEFAULT_CHANNELS) as usize,
         master_volume: mixer_number("master_volume", DEFAULT_MASTER_VOLUME) as u8,
         is_mono: mixer.and_then(|mixer| mixer.text("output")) == Some("mono"),
      }
   }
}

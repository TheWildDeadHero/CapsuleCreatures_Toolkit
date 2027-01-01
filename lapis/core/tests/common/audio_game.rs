//! A small game with songs, instruments, samples and sound effects, all made here.

use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use studio_core::json::Json;
use studio_core::studio::audio::AudioPage;
use studio_core::studio::{
   Answer, Ask, Button, Canvas, Element, Game, GameRef, Input, Page, Pointer, Rect, accepted,
};

use super::Place;

/// The audio manifest, relative to the game's folder.
pub const MANIFEST: &str = "audio/audio.json";

const PROJECT: &str = r#"{"schema": "capsule.project/1", "name": "tiny", "sources": [], "audio": "audio/audio.json",
   "rom": {"title": "TINY", "code": "CTIN", "maker": "00"}}"#;

const AUDIO: &str = r#"{"schema": "capsule.audio/1",
   "mixer": {"rate": 13379, "channels": 5, "master_volume": 12, "dac_bits": 8, "output": "stereo"},
   "players": [
      {"name": "music", "tracks": 10, "start_check": false},
      {"name": "sfx", "tracks": 3, "start_check": true},
      {"name": "sfx2", "tracks": 3, "start_check": true}],
   "song_table": [
      {"song": "song:tune", "player": "music"},
      {"song": "song:loop", "player": "music"},
      {"song": "song:fx_low", "player": "sfx"},
      {"song": "song:fx_high", "player": "sfx2"},
      {"song": "song:kit", "player": "music"},
      {"song": null, "player": "music"},
      {"song": "song:fx_high", "player": "sfx", "name": "sound:HIGH"}],
   "samples": [
      {"key": "sample:sine", "format": "pcm8", "pitch": 13700096, "loop": true, "loop_start": 0, "length": 128, "data": "samples/sine.bin"},
      {"key": "sample:noise", "format": "pcm8", "pitch": 10764288, "loop": false, "loop_start": 0, "length": 500, "data": "samples/noise.bin"}],
   "waves": [
      {"key": "wave:tri", "data": "0123456789ABCDEFFEDCBA9876543210"}],
   "keymaps": [{"key": "keymap:halves", "entries": [KEYMAP]}],
   "voice_banks": [{"key": "bank:main", "voices": [
      {"kind": "sample", "sample": "sample:sine", "key": 60, "attack": 255, "decay": 0, "sustain": 255, "release": 200},
      {"kind": "square", "duty": 2, "length": 0, "key": 60, "attack": 0, "decay": 2, "sustain": 10, "release": 3},
      {"kind": "wave", "wave": "wave:tri", "length": 0, "key": 60, "attack": 1, "decay": 0, "sustain": 15, "release": 2},
      {"kind": "noise", "period": 0, "length": 0, "key": 60, "attack": 0, "decay": 1, "sustain": 0, "release": 0},
      {"kind": "sample", "sample": "sample:noise", "key": 72, "attack": 200, "decay": 220, "sustain": 120, "release": 150},
      {"kind": "split", "instruments": "instruments:main", "keymap": "keymap:halves"},
      {"kind": "drums", "instruments": "instruments:kit"},
      NO_VOICES,
      {"kind": "noise", "period": 1, "length": 0, "key": 60, "attack": 0, "decay": 1, "sustain": 0, "release": 0, "pan_sweep": 200},
      {"kind": "none"},
      {"kind": "square_sweep", "duty": 1, "sweep": 35, "length": 0, "key": 72, "attack": 0, "decay": 1, "sustain": 0, "release": 0}]}],
   "instrument_sets": [
      {"key": "instruments:main", "bank": "bank:main", "offset": 0},
      {"key": "instruments:kit", "bank": "bank:main", "offset": 0}],
   "songs": [
      {"key": "song:tune", "instruments": "instruments:main", "priority": 0, "reverb": null, "asm": "songs/tune.cseq"},
      {"key": "song:loop", "instruments": "instruments:main", "priority": 0, "reverb": null, "asm": "songs/loop.cseq"},
      {"key": "song:fx_low", "instruments": "instruments:main", "priority": 0, "reverb": null, "asm": "songs/fx_low.cseq"},
      {"key": "song:fx_high", "instruments": "instruments:main", "priority": 10, "reverb": null, "asm": "songs/fx_high.cseq"},
      {"key": "song:kit", "instruments": "instruments:main", "priority": 0, "reverb": null, "asm": "songs/kit.cseq"}],
   "clips": [
      {"key": "clip:beep", "voice": {"kind": "sample", "sample": "sample:sine", "key": 60, "attack": 255, "decay": 0, "sustain": 255, "release": 200}},
      {"key": "clip:beep_reverse", "reverse_of": "clip:beep"}]}"#;

/// The songs, as text.
const SONGS: [(&str, &str); 5] = [
   (
      "tune",
      "TRACK\nTEMPO 60\nPROGRAM 0\nVOLUME 100\nNOTE 24 c4 v100\nWAIT 24\nNOTE 24 e4 v100\nWAIT 24\nNOTE 24 g4 v100\nWAIT 24\nNOTE 48 c5 v100\nWAIT 48\nEND\nTRACK\nPROGRAM 1\nVOLUME 90\nNOTE 48 c2 v100\nWAIT 48\nNOTE 48 g2 v100\nWAIT 48\nNOTE 24 c2 v100\nWAIT 24\nEND\nTRACK\nPROGRAM 3\nVOLUME 80\nNOTE 6 c4 v80\nWAIT 48\nNOTE 6 c4 v80\nWAIT 48\nEND",
   ),
   (
      "loop",
      "TRACK\nPROGRAM 0\nVOLUME 100\n@top:\nNOTE 12 c4 v100\nWAIT 12\nNOTE 12 d4 v100\nWAIT 12\nJUMP @top",
   ),
   (
      "fx_low",
      "TRACK\nPROGRAM 0\nVOLUME 100\nNOTE 72 c4 v120\nWAIT 72\nEND\nTRACK\nPROGRAM 0\nVOLUME 100\nNOTE 72 e4 v120\nWAIT 72\nEND\nTRACK\nPROGRAM 0\nVOLUME 100\nNOTE 72 g4 v120\nWAIT 72\nEND",
   ),
   (
      "fx_high",
      "TRACK\nPRIORITY 10\nPROGRAM 0\nVOLUME 110\nNOTE 48 c5 v120\nWAIT 48\nEND\nTRACK\nPRIORITY 10\nPROGRAM 0\nVOLUME 110\nNOTE 48 e5 v120\nWAIT 48\nEND\nTRACK\nPRIORITY 10\nPROGRAM 4\nVOLUME 110\nNOTE 24 g5 v120\nWAIT 48\nEND",
   ),
   (
      "kit",
      "TRACK\nPROGRAM 5\nVOLUME 100\nNOTE 12 c3 v100\nWAIT 12\nNOTE 12 c5 v100\nWAIT 12\nPROGRAM 6\nNOTE 12 c2 v100\nWAIT 12\nNOTE 12 d2 v100\nWAIT 12\nEND",
   ),
];

/// Keys of a keymap that play its first and its second voice.
const LOW_KEYS: usize = 60;
const HIGH_KEYS: usize = 68;

/// Voices of the bank that are silent, between the instruments and the drums.
const NO_VOICES: usize = 29;

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// Milliseconds between two looks at the clock, and the most of them while something should come.
const FRAME: u64 = 16;
const LOOKS: u64 = 4000;

/// Writes the game; gives its project file.
pub fn audio_game(place: &Place) -> PathBuf {
   let keymap = [vec!["0"; LOW_KEYS], vec!["4"; HIGH_KEYS]].concat().join(", ");
   let silent = vec![r#"{"kind": "none"}"#; NO_VOICES].join(", ");
   let manifest = AUDIO.replace("KEYMAP", &keymap).replace("NO_VOICES", &silent);
   place.write("reference/project.json", PROJECT);
   place.write(MANIFEST, &manifest);

   for (name, text) in SONGS {
      place.write(&format!("audio/songs/{name}.cseq"), &format!("{text}\n"));
   }

   let sine = (0..128).map(|at| (f64::from(at) * TAU / 32.0).sin() * 100.0);
   let mut sine: Vec<u8> = sine.map(|level| level.round() as i8 as u8).collect();
   sine.push(0);
   let mut noise: Vec<u8> = (0..500_u32).map(|at| (at * at * 31 % 251) as u8).collect();
   noise.push(0);
   fs::create_dir_all(place.file("audio/samples")).expect("a folder");
   fs::write(place.file("audio/samples/sine.bin"), sine).expect("a sample");
   fs::write(place.file("audio/samples/noise.bin"), noise).expect("a sample");
   place.file("reference/project.json")
}

/// A WAV file of a saw with a loop.
pub fn saw_wav(length: u32, loop_start: u32) -> Vec<u8> {
   const RATE: u32 = 13_379;
   let data: Vec<u8> = (0..length)
      .flat_map(|at| (((at % 64) as i16 - 32) * 600).to_le_bytes())
      .collect();
   let words = |numbers: &[u32]| {
      numbers
         .iter()
         .flat_map(|number| number.to_le_bytes())
         .collect::<Vec<u8>>()
   };
   let chunk = |name: &[u8; 4], body: &[u8]| [&name[..], &words(&[body.len() as u32])[..], body].concat();
   let format = [
      &[1_u8, 0, 1, 0][..],
      &words(&[RATE, RATE * 2])[..],
      &[2, 0, 16, 0][..],
   ]
   .concat();
   let sampler = words(&[0, 0, 0, 60, 0, 0, 0, 1, 0, 0, 0, loop_start, length - 1, 0, 0]);
   let inside = [
      b"WAVE".to_vec(),
      chunk(b"fmt ", &format),
      chunk(b"data", &data),
      chunk(b"smpl", &sampler),
   ];
   chunk(b"RIFF", &inside.concat())
}

/// A MIDI file of one note of 96 ticks, a quarter of the length of a beat of 24 clocks each.
pub fn note_midi() -> Vec<u8> {
   let tempo = [
      &b"MTrk"[..],
      &[0, 0, 0, 11],
      &[0, 0xFF, 0x51, 3, 7, 0xA1, 0x20],
      &[0, 0xFF, 0x2F, 0],
   ];
   let notes = [
      &b"MTrk"[..],
      &[0, 0, 0, 12],
      &[0, 0x90, 60, 100],
      &[96, 0x80, 60, 0],
      &[0, 0xFF, 0x2F, 0],
   ];
   [
      &b"MThd"[..],
      &[0, 0, 0, 6, 0, 1, 0, 2, 0, 96],
      &tempo.concat(),
      &notes.concat(),
   ]
   .concat()
}

/// The Audio page with one of its tabs in front.
pub struct AudioDesk {
   pub page: AudioPage,
   pub game: GameRef,
   tab: String,
   now: u64,
}

#[allow(dead_code)]
impl AudioDesk {
   /// Opens a game and shows a tab.
   pub fn open(project: &Path, tab: &str) -> Self {
      let game = Game::open(project).expect("the game opens");
      let mut page = AudioPage::new(&game);
      page.shown();
      let mut desk = Self {
         page,
         game,
         tab: String::new(),
         now: 0,
      };
      desk.show(tab);
      desk
   }

   /// Brings a tab to the front.
   pub fn show(&mut self, tab: &str) {
      self.tab = tab.to_string();
      assert!(
         tab.is_empty() || self.page.show_part(tab),
         "no tab {tab}: {:?}",
         self.page.take_status()
      );
   }

   fn id(&self, id: &str) -> String {
      format!("{}{TAB_MARK}{id}", self.tab)
   }

   pub fn element(&self, id: &str) -> Element {
      let form = self.page.form();
      let found = form.find(&self.id(id)).or_else(|| form.find(id));
      found.unwrap_or_else(|| panic!("no element {id}")).clone()
   }

   /// What a text says.
   pub fn said(&self, id: &str) -> String {
      self.element(id).label
   }

   /// The cells of a table's rows.
   pub fn rows(&self, id: &str) -> Vec<Vec<String>> {
      let rows = self.element(id).rows;
      rows.into_iter().map(|row| row.cells).collect()
   }

   /// The lines of a text to read.
   pub fn text(&self, id: &str) -> String {
      self.rows(id).concat().join("\n")
   }

   pub fn input(&mut self, id: &str, input: Input) {
      let id = self.id(id);
      self.page.input(&id, input);
   }

   pub fn press(&mut self, id: &str) {
      assert!(self.element(id).enabled, "{id} is off");
      self.input(id, Input::Press);
   }

   pub fn set(&mut self, id: &str, value: impl ToString) {
      self.input(id, Input::Value(value.to_string()));
   }

   pub fn edit(&mut self, id: &str, row: &str, column: usize, text: &str) {
      self.input(id, Input::EditCell(row.to_string(), column, text.to_string()));
   }

   /// Answers the question asked now with a path.
   pub fn answer_path(&mut self, path: &Path) {
      let ask: Ask = self.page.take_ask().expect("a question is asked");
      let answer: Answer = accepted([("path", &path.to_string_lossy())]);
      self.page.answer(&ask.id, &answer);
   }

   /// The canvas in a view 400 pixels wide.
   pub fn canvas(&mut self, id: &str) -> &mut dyn Canvas {
      let id = self.id(id);
      let canvas = self.page.canvas(&id).expect("a canvas");
      canvas.size(400.0);
      canvas
   }

   /// How many things a canvas draws.
   pub fn drawn(&mut self, id: &str) -> usize {
      let canvas = self.canvas(id);
      let (w, h) = canvas.size(400.0);
      canvas.draw(Rect::new(0.0, 0.0, w, h)).len()
   }

   pub fn click(&mut self, id: &str, x: f64, y: f64) {
      let canvas = self.canvas(id);
      canvas.pointer(Pointer::Press(Button::Left, x, y));
      canvas.pointer(Pointer::Release);
   }

   /// Lets some milliseconds pass.
   pub fn pass(&mut self, milliseconds: u64) {
      self.now += milliseconds;
      self.page.tick(self.now);
   }

   /// Lets time pass until nothing moves.
   pub fn wait(&mut self) {
      for _ in 0..LOOKS {
         self.pass(FRAME);

         if !self.page.is_moving() {
            return;
         }

         std::thread::sleep(Duration::from_millis(5));
      }

      panic!("it never ended");
   }

   /// The manifest as it is now, saved or not.
   pub fn manifest(&self) -> Json {
      let path = self.game.named_file("audio").expect("the game names a manifest");
      let document = self.game.workspace().find(&path).expect("the manifest is open");
      document.data().clone()
   }

   /// An entry of a list of the manifest.
   pub fn entry(&self, list: &str, key: &str) -> Json {
      let manifest = self.manifest();
      let found = manifest
         .entries(list)
         .iter()
         .find(|entry| entry.text("key") == Some(key));
      found.unwrap_or_else(|| panic!("no {key}")).clone()
   }
}

//! What is heard of a manifest while it is edited: tables made of its present data for one song, sound or note, and the
//! saved table.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::cache_folder::cache_folder;
use super::manifest::{AudioManifest, EditedFiles, Kind};
use super::renderer::{Play, Table};
use super::renders::{ClipOptions, RenderJob, RenderOptions, frames_argument};
use super::song_view::{FIRST_RENDER_FRAME, muted};
use super::sounds::Sound;
use super::voices::REACHED_VOICES;
use crate::compilers::audio::assembler::assemble;
use crate::compilers::audio::checks::{self, AUDIO_SCHEMA};
use crate::compilers::audio::commands::{LENGTHS, key_name};
use crate::compilers::audio::{Assembled, DataFiles, table_code};
use crate::compilers::manifests::reference_key;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain};
use crate::refuse;

/// Ticks a note is held, unless another number is given.
pub const DEFAULT_NOTE_TICKS: i64 = 60;

/// The instrument set of a note.
const NOTE_SET: &str = "instruments:studio_note_preview";

/// How loud and how hard a note is played.
const NOTE_VOLUME: i64 = 127;

/// The folder of renders in the cache folder.
const RENDERS: &str = "renders";

/// The table a render plays from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
   /// The present data.
   Preview,
   /// The present data with the finer sound.
   FinePreview,
   /// The manifest as saved.
   SavedTable,
}

impl Target {
   /// Its name in messages.
   pub fn name(self) -> &'static str {
      match self {
         Self::Preview => "capsule_studio_audio_preview",
         Self::FinePreview => "capsule_studio_audio_preview_hq",
         Self::SavedTable => "capsule_studio_audio_table",
      }
   }
}

/// Takes the steps a render goes through: their phase and what is done.
pub type Progress<'a> = &'a dyn Fn(&str, &str);

/// A song that is not in the manifest.
#[derive(Clone, Debug)]
pub struct OwnSong {
   /// Its commands.
   pub code: Assembled,
   /// The key of its instrument set.
   pub instruments: String,
   /// Its priority.
   pub priority: i64,
}

/// A sound of a preview's table.
#[derive(Clone, Debug, Default)]
pub struct PreviewSound {
   /// The song; nothing plays the empty one.
   pub song: Option<String>,
   /// The name of its player.
   pub player: String,
   /// Its silent tracks.
   pub muted: Vec<usize>,
   /// What it plays when that is no song of the manifest.
   pub own: Option<OwnSong>,
}

/// The name of a preview's song.
fn preview_song(number: usize) -> String {
   format!("preview_{number}")
}

/// The files of a preview: its songs, and the manifest's.
struct PreviewFiles<'a> {
   songs: HashMap<String, Vec<u8>>,
   manifest: EditedFiles<'a>,
}

impl DataFiles for PreviewFiles<'_> {
   fn read(&self, file: &str) -> Outcome<Vec<u8>> {
      match self.songs.get(file) {
         Some(bytes) => Ok(bytes.clone()),
         None => self.manifest.read(file),
      }
   }
}

/// Whether a voice is made of others.
fn has_parts(voice: &Json) -> bool {
   matches!(voice.text("kind"), Some("split" | "drums"))
}

fn sample_of(voice: &Json) -> Option<&str> {
   voice
      .text("sample")
      .filter(|_| voice.text("kind") == Some("sample"))
}

/// Voices without those whose samples are left out: nothing here reaches them.
fn without_others(voices: &[Json], kept: &HashSet<String>) -> Json {
   let is_left_out = |voice: &Json| {
      voice.text("kind") == Some("sample") && sample_of(voice).is_none_or(|sample| !kept.contains(sample))
   };
   Json::array(voices.iter().map(|voice| {
      if is_left_out(voice) {
         Json::object([("kind", "none".into())])
      } else {
         voice.clone()
      }
   }))
}

fn building(target: Target, progress: Progress) {
   progress("build", &format!("building {}", target.name()));
}

fn not_built(target: Target, problems: &str) -> StudioError {
   StudioError::new(format!("building {} failed:\n{problems}", target.name()))
}

impl AudioManifest {
   /// The folder its renders go to.
   pub fn cache_folder(&self) -> PathBuf {
      cache_folder(self.document.path())
   }

   fn output(&self, name: &str) -> PathBuf {
      self.cache_folder().join(RENDERS).join(name)
   }

   /// The samples that songs with these instrument sets can play, also through the sets their voices name.
   fn reached_samples(&self, sets: Vec<String>) -> Outcome<HashSet<String>> {
      let mut samples = HashSet::new();
      let mut seen: HashSet<String> = HashSet::new();
      let mut open = sets;

      while let Some(set) = open.pop() {
         if !self.has(Kind::Instruments, &set) || !seen.insert(set.clone()) {
            continue;
         }

         let voices = self.window_voices(&set, REACHED_VOICES)?;

         for voice in voices.iter().filter_map(|entry| entry.voice.as_ref()) {
            samples.extend(sample_of(voice).map(str::to_string));

            if has_parts(voice) {
               open.extend(voice.text("instruments").map(str::to_string));
            }
         }
      }

      Ok(samples)
   }

   /// The table for some sounds. It has the samples their songs can play, and no others. A note's set is added.
   fn preview_table(
      &self,
      sounds: &[PreviewSound],
      note_set: Option<&Json>,
      target: Target,
      progress: Progress,
   ) -> Outcome<Table> {
      let mut files = PreviewFiles {
         songs: HashMap::new(),
         manifest: EditedFiles(&self.document),
      };
      let mut songs = Vec::new();
      let mut table = Vec::new();
      let mut sets = Vec::new();

      for sound in sounds {
         let mut song_key = Json::Null;

         if let Some(song) = &sound.song {
            let (entry, code) = match &sound.own {
               Some(own) => {
                  let entry = Json::object([
                     ("instruments", own.instruments.as_str().into()),
                     ("priority", own.priority.into()),
                  ]);
                  (entry, own.code.clone())
               }
               None => (self.entry(song)?, self.song_code(song)?),
            };
            let code = muted(&code, &sound.muted)?;
            let name = preview_song(songs.len());
            let given = |field: &str, default: Json| entry.get(field).cloned().unwrap_or(default);
            sets.extend(entry.text("instruments").map(str::to_string));
            song_key = Kind::Song.key(&name).into();
            songs.push(Json::object([
               ("key", song_key.clone()),
               ("instruments", given("instruments", Json::Null)),
               ("priority", given("priority", 0.into())),
               ("reverb", given("reverb", Json::Null)),
               ("data", name.as_str().into()),
               ("tracks", Json::array(code.tracks)),
            ]));
            files.songs.insert(name, code.data);
         }

         table.push(Json::object([
            ("song", song_key),
            ("player", sound.player.as_str().into()),
         ]));
      }

      let note_voices = note_set.map_or(&[][..], |set| set.entries("voices"));
      let parts = note_voices.iter().filter(|voice| has_parts(voice));
      sets.extend(parts.filter_map(|voice| voice.text("instruments").map(str::to_string)));
      let mut kept = self.reached_samples(sets)?;
      kept.extend(note_voices.iter().filter_map(sample_of).map(str::to_string));

      let data = self.document.data();
      let pruned = |entry: &Json| {
         if entry.has("voices") {
            let voices = without_others(entry.entries("voices"), &kept);
            entry.clone().with(&[("voices", voices)])
         } else {
            entry.clone()
         }
      };
      let samples = data.entries(Kind::Sample.section()).iter();
      let samples = samples.filter(|sample| sample.text("key").is_some_and(|key| kept.contains(key)));
      let sets = data.entries(Kind::Instruments.section()).iter().chain(note_set);
      let banks = data.entries(Kind::Bank.section()).iter();
      let mut manifest = Json::object([
         ("schema", AUDIO_SCHEMA.into()),
         ("song_table", Json::Array(table)),
      ]);

      for section in ["mixer", "players", Kind::Wave.section(), Kind::Keymap.section()] {
         if let Some(given) = data.get(section) {
            manifest.set(section, given.clone());
         }
      }

      manifest.set(Kind::Sample.section(), Json::array(samples.cloned()));
      manifest.set(Kind::Instruments.section(), Json::array(sets.map(&pruned)));
      manifest.set(Kind::Bank.section(), Json::array(banks.map(&pruned)));
      manifest.set(Kind::Song.section(), Json::Array(songs));
      building(target, progress);
      let (problems, set) = checks::check(&manifest, &files);

      if !problems.is_empty() {
         return Err(not_built(target, &problems.join("\n")));
      }

      Ok(Table::new(&manifest, &set))
   }

   /// The table of the manifest as saved.
   fn saved_table(&self, progress: Progress) -> Outcome<(Json, Table)> {
      let path = self.document.path();

      if !path.is_file() {
         refuse!("the whole table renders the manifest as saved: save it first");
      }

      building(Target::SavedTable, progress);
      let (manifest, set) =
         table_code::load(path).map_err(|problem| not_built(Target::SavedTable, &problem.to_string()))?;
      let table = Table::new(&manifest, &set);
      Ok((manifest, table))
   }

   /// Compiles a table as a render would, to see whether that goes.
   pub fn try_table(&self, target: Target, progress: Progress) -> Outcome<()> {
      match target {
         Target::SavedTable => self.saved_table(progress).map(|_| ()),
         _ => self.preview_table(&[], None, target, progress).map(|_| ()),
      }
   }

   /// A render of a preview's first sound.
   fn preview_job(
      &self,
      sound: PreviewSound,
      note_set: Option<&Json>,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let target = if options.is_fine {
         Target::FinePreview
      } else {
         Target::Preview
      };
      let table = self.preview_table(std::slice::from_ref(&sound), note_set, target, progress)?;
      let song = sound.song.as_deref().unwrap_or("the empty song");
      let muted = match &sound.muted[..] {
         [] => String::new(),
         muted => format!(", tracks {muted:?} muted"),
      };
      let what = format!("{song} on {}{muted}", sound.player);
      progress("run", &format!("rendering {what}"));
      Ok(RenderJob {
         table,
         request: options.request(Play::Sound(0))?,
         folder: self.output("preview"),
         with_state: options.with_state,
         what,
      })
   }

   /// The player a song plays on: that of its first sound, or the first there is.
   pub fn song_player(&self, song: &str) -> Outcome<String> {
      let sounds = self.sounds();
      let own = sounds
         .into_iter()
         .find(|sound| sound.song.as_deref() == Some(song) && sound.player_index.is_some());

      match own {
         Some(sound) => Ok(sound.player),
         None => self.first_player(),
      }
   }

   fn first_player(&self) -> Outcome<String> {
      match self.players().into_iter().next() {
         Some(player) => Ok(player.name),
         None => refuse!("the manifest has no players"),
      }
   }

   /// A render of a song with some tracks silent.
   pub fn song_job(
      &self,
      song: &str,
      player: Option<&str>,
      muted: Vec<usize>,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let player = match player.filter(|player| !player.is_empty()) {
         Some(player) => player.to_string(),
         None => self.song_player(song)?,
      };
      let sound = PreviewSound {
         song: Some(song.to_string()),
         player,
         muted,
         own: None,
      };
      self.preview_job(sound, None, options, progress)
   }

   /// A render of a song that is not in the manifest, such as a converted MIDI file, on a player or the first one.
   pub fn code_job(
      &self,
      name: &str,
      song: OwnSong,
      player: Option<&str>,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let sound = PreviewSound {
         song: Some(name.to_string()),
         player: player.map_or_else(|| self.first_player(), |player| Ok(player.to_string()))?,
         muted: Vec::new(),
         own: Some(song),
      };
      self.preview_job(sound, None, options, progress)
   }

   /// A render of one note of a voice, held for some ticks.
   pub fn note_job(
      &self,
      voice: &Json,
      key: i64,
      held: i64,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let mut lines = vec![
         "TRACK".to_string(),
         "PROGRAM 0".to_string(),
         format!("VOLUME {NOTE_VOLUME}"),
         format!("NOTE 0 {key} v{NOTE_VOLUME}"),
      ];
      let mut left = held.max(1);

      while let Some(step) = LENGTHS
         .iter()
         .rev()
         .map(|length| i64::from(*length))
         .find(|length| (1..=left).contains(length))
      {
         lines.push(format!("WAIT {step}"));
         left -= step;
      }

      lines.extend(["NOTE_OFF".to_string(), "END".to_string()]);
      let code = assemble(&(lines.join("\n") + "\n"), "note preview")?;
      let kind = voice.get("kind").map_or("None".to_string(), plain);
      let sound = PreviewSound {
         song: Some(format!("song:{kind}_note_{}", key_name(key))),
         player: self.first_player()?,
         muted: Vec::new(),
         own: Some(OwnSong {
            code,
            instruments: NOTE_SET.to_string(),
            priority: 0,
         }),
      };
      let set = Json::object([
         ("key", NOTE_SET.into()),
         ("voices", Json::Array(vec![voice.clone()])),
      ]);
      self.preview_job(sound, Some(&set), options, progress)
   }

   /// A render of a sound on its player, from the present data or from the saved table.
   pub fn sound_job(
      &self,
      number: i64,
      is_saved: bool,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let sound = self.sound(number)?;
      let song = sound.song.as_deref().unwrap_or("None");
      let what = format!("sound {number} ({song}) on {}", sound.player);

      if !is_saved {
         let preview = PreviewSound {
            song: sound.song.clone(),
            player: sound.player.clone(),
            ..PreviewSound::default()
         };
         let mut job = self.preview_job(preview, None, options, progress)?;
         job.what = what;
         return Ok(job);
      }

      let (_, table) = self.saved_table(progress)?;
      let play = || Ok(Play::Sound(sound.number));
      self.saved_job(table, play, "table", what, options, progress)
   }

   fn saved_job(
      &self,
      table: Table,
      play: impl FnOnce() -> Outcome<Play>,
      folder: &str,
      what: String,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let what = format!("{what}, saved table");
      progress("run", &format!("rendering {what}"));
      Ok(RenderJob {
         table,
         // The saved table has no finer sound.
         request: RenderOptions {
            is_fine: false,
            ..*options
         }
         .request(play()?)?,
         folder: self.output(folder),
         with_state: options.with_state,
         what,
      })
   }

   /// A render of a clip of the saved table.
   pub fn clip_job(
      &self,
      number: i64,
      clip: &ClipOptions,
      options: &RenderOptions,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let data = self.document.data();
      let clips = data.entries(Kind::Clip.section());
      let place = usize::try_from(number).ok();
      let Some((place, entry)) = place.and_then(|place| Some((place, clips.get(place)?))) else {
         refuse!("clip {number}: the manifest has {}", clips.len());
      };
      let what = format!(
         "clip {number} ({})",
         entry.get("key").map_or("None".to_string(), plain)
      );
      let (_, table) = self.saved_table(progress)?;
      let play = || clip.sound(place).map(Play::Clip);
      self.saved_job(table, play, "clip", what, options, progress)
   }

   /// A render of two sounds, the second some frames after the first, for so many frames.
   pub(super) fn pair_job(
      &self,
      sounds: [&Sound; 2],
      delay: i64,
      frames: i64,
      progress: Progress,
   ) -> Outcome<RenderJob> {
      let previews = sounds.map(|sound| PreviewSound {
         song: sound.song.clone(),
         player: sound.player.clone(),
         ..PreviewSound::default()
      });
      let table = self.preview_table(&previews, None, Target::Preview, progress)?;
      let song = |sound: &Sound| sound.song.clone().unwrap_or("None".to_string());
      let [first, second] = sounds;
      let what = format!(
         "sound {} ({}), then sound {} ({}) {delay} later",
         first.number,
         song(first),
         second.number,
         song(second)
      );
      progress("run", &format!("rendering {what}"));
      let start = frames_argument(
         FIRST_RENDER_FRAME.saturating_add(delay),
         FIRST_RENDER_FRAME,
         "--then",
      )?;
      let most_frames = frames_argument(frames.saturating_add(FIRST_RENDER_FRAME - 1), 1, "--frames")?;
      let request = RenderOptions::default().request(Play::Sound(0))?;
      Ok(RenderJob {
         table,
         request: super::renderer::Request {
            then: Some((1, start)),
            most_frames,
            is_fixed: true,
            ..request
         },
         folder: self.output("priority"),
         with_state: true,
         what,
      })
   }

   /// The saved table as the engine has it: a line for each sound, and one for the rest.
   pub fn table_lines(&self, progress: Progress) -> Outcome<Vec<String>> {
      let (manifest, table) = self.saved_table(progress)?;
      let sounds = self.sounds();
      let mut lines = Vec::new();

      for (number, entry) in manifest.entries("song_table").iter().enumerate() {
         let given = |field: &str| entry.get(field).filter(|value| value.is_true());
         let key = match given("name").or(given("song")) {
            Some(name) => reference_key(Some(name), "song_table")?,
            None => 0,
         };
         let song = sounds.get(number).map_or("?".to_string(), |sound| {
            sound.song.clone().unwrap_or("None".to_string())
         });
         let (_, player) = table.sounds[number];
         lines.push(format!(
            "sound {number}: player {player} key {key:#010x} ({song})"
         ));
      }

      let frame_samples = super::renderer::Driver::new(&table, false).frame_samples;
      lines.push(format!(
         "players {}, clips {}, {frame_samples} samples per frame",
         manifest.entries("players").len(),
         manifest.entries(Kind::Clip.section()).len()
      ));
      Ok(lines)
   }
}

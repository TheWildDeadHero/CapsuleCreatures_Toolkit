//! Songs of a manifest: their commands, MIDI files taken in, and their fields.

use std::path::Path;

use super::manifest::{AudioManifest, EditedFiles, Kind, name_of};
use super::sounds::push_sound;
use crate::compilers::audio::Assembled;
use crate::compilers::audio::checks::{self, AUDIO_SCHEMA};
use crate::compilers::audio::commands::{PROGRAM, is_note};
use crate::compilers::audio::midi::{self, Options, frames_to_end};
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, repr_text};
use crate::refuse;

/// The folder beside a manifest for new songs.
const FOLDER: &str = "songs";

/// The ending of a song's command bytes.
pub const COMMANDS_SUFFIX: &str = ".seq";

/// The ending of a song's MIDI file.
const MIDI_SUFFIX: &str = ".mid";

/// The fields of a song that can be changed.
const FIELDS: [&str; 4] = ["instruments", "priority", "reverb", "options"];

/// How a MIDI file is taken in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SongForm {
   /// The file itself and its options: the build converts it.
   #[default]
   Midi,
   /// The converted commands.
   Compiled,
}

impl SongForm {
   /// The names of the forms.
   pub const NAMES: [&str; 2] = ["midi", "compiled"];

   /// Its name.
   pub fn name(self) -> &'static str {
      Self::NAMES[self as usize]
   }

   /// The form a name means.
   pub fn of(name: &str) -> Outcome<Self> {
      match name {
         "midi" => Ok(Self::Midi),
         "compiled" => Ok(Self::Compiled),
         _ => refuse!("form must be one of {}", Self::NAMES.join(", ")),
      }
   }
}

/// Reads conversion options: a line such as "-E -R50 -G_set -V080", and a manifest's fields, which count before it.
pub fn midi_options(line: &str, fields: &Json) -> Outcome<Options> {
   let fields = fields.clone().with(&[("options", line.into())]);
   Options::of_entry(&fields)
}

/// Converts a MIDI file.
pub fn convert_midi(data: &[u8], options: &Options, name: &str) -> Outcome<midi::Song> {
   midi::convert(data, options, name).map_err(|problem| StudioError::new(format!("MIDI: {problem}")))
}

/// What a report tells of a converted song: its length, and each track's source, notes and end.
pub fn midi_report(song: &midi::Song) -> Outcome<Vec<String>> {
   let runs = song.runs()?;
   let ending = match frames_to_end(&runs) {
      Some(frames) => format!("ends after {frames} frames"),
      None => "loops (no end)".to_string(),
   };
   let mut lines = vec![format!(
      "{} tracks, {} bytes, {ending}",
      runs.len(),
      song.data.len()
   )];

   for (number, run) in runs.iter().enumerate() {
      let source = match song.sources.get(number) {
         Some((track, channel)) => format!("MIDI track {track} channel {channel}"),
         None => "-".to_string(),
      };
      let end = match (run.end_tick, run.jump_back) {
         (Some(tick), _) => format!("end tick {tick}"),
         (None, Some((tick, _))) => format!("loops at tick {tick}"),
         (None, None) => "loops at tick None".to_string(),
      };
      let is_note = |step: &&midi::Step| is_note(step.command);
      let notes = run.steps.iter().filter(is_note).count();
      let before_program = run
         .steps
         .iter()
         .take_while(|step| step.command != PROGRAM)
         .filter(is_note)
         .count();
      lines.push(format!(
         "track {number}: {source}: {notes} notes, {} commands, {end}",
         run.steps.len()
      ));

      if before_program > 0 {
         lines.push(format!(
            "   {before_program} notes come before the track's first PROGRAM (a program change): they play the track's \
             reset voice, a square with envelope 0/0/0/0 (near silent)"
         ));
      }
   }

   Ok(lines)
}

/// A MIDI file to take in.
#[derive(Clone, Debug, Default)]
pub struct MidiImport {
   /// The song's name or key.
   pub name: String,
   /// The line of options.
   pub options: String,
   /// The manifest's fields, which count before the line.
   pub fields: Option<Json>,
   /// How the song is kept.
   pub form: SongForm,
   /// The player of a new sound for it, if there is to be one.
   pub player: Option<String>,
   /// That sound's name.
   pub sound_name: Option<String>,
   /// Whether a song of that name is replaced.
   pub replaces: bool,
}

impl AudioManifest {
   /// A song's commands.
   pub fn song_code(&self, key: &str) -> Outcome<Assembled> {
      let entry = self.entry(key)?;
      let alone = Json::object([
         ("schema", AUDIO_SCHEMA.into()),
         ("songs", Json::Array(vec![entry])),
      ]);
      let (problems, mut set) = checks::check(&alone, &EditedFiles(&self.document));

      match set.songs.remove(key) {
         Some(song) => Ok(song),
         None => {
            let own: Vec<String> = problems
               .into_iter()
               .filter(|problem| problem.contains(key))
               .collect();

            if own.is_empty() {
               refuse!("{key}: cannot be loaded");
            }

            refuse!("{}", own.join("; "))
         }
      }
   }

   /// Takes a MIDI file in as a song, and adds a sound for it when it names a player. Its data waits for the next
   /// save. Gives the song's entry and the sound's number.
   pub fn import_midi(&self, path: &Path, import: &MidiImport) -> Outcome<(Json, Option<usize>)> {
      let key = Kind::Song.key(&import.name);
      let old = if import.replaces && self.has(Kind::Song, &key) {
         Some(self.place(&key)?.1)
      } else {
         self.check_new_key(&key, Kind::Song)?;
         None
      };
      let source = std::fs::read(path).map_err(|problem| {
         StudioError::new(format!("{}: {}", path.display(), system_message(&problem, path)))
      })?;
      let nothing = Json::object([]);
      let options = midi_options(&import.options, import.fields.as_ref().unwrap_or(&nothing))?;
      let song = convert_midi(&source, &options, name_of(&key))?;
      let old_entry = old.and_then(|_| self.entry(&key).ok()).unwrap_or_default();
      let stem = name_of(&key).replace('/', "_");
      let file = |field: &str, suffix: &str| {
         let kept = old_entry.text(field).map(str::to_string);
         kept.unwrap_or_else(|| self.unused_file(FOLDER, &stem, suffix))
      };
      let (file, entry, bytes) = match import.form {
         SongForm::Midi => {
            let file = file("midi", MIDI_SUFFIX);
            let entry = Json::object([
               ("key", key.as_str().into()),
               ("instruments", options.instruments.as_str().into()),
               ("priority", options.priority.into()),
               ("reverb", options.reverb.into()),
               ("midi", file.as_str().into()),
               ("options", options.line().into()),
            ]);
            (file, entry, source)
         }
         SongForm::Compiled => {
            let file = file("data", COMMANDS_SUFFIX);
            (file.clone(), song.entry(&key, &file), song.data)
         }
      };

      if let Some(player) = &import.player
         && !self.players().iter().any(|own| own.name == *player)
      {
         refuse!("no player {}", repr_text(player));
      }

      let number = self.document.data().entries("song_table").len();
      let shown = path.file_name().unwrap_or_default().to_string_lossy();
      self.import(&format!("Import {shown} as {key}"), &file, bytes, |manifest| {
         let songs = manifest.list_or_new(Kind::Song.section());

         match old {
            Some(place) => songs[place] = entry.clone(),
            None => songs.push(entry.clone()),
         }

         if let Some(player) = &import.player {
            push_sound(manifest, Some(&key), player, import.sound_name.as_deref());
         }
      })?;
      Ok((entry, import.player.as_ref().map(|_| number)))
   }

   /// Changes a field of a song; without a value its options go, or its reverb is left as it is.
   pub fn set_song_field(&self, key: &str, field: &str, value: Option<Json>) -> Outcome<()> {
      if !FIELDS.contains(&field) {
         refuse!("{field}: a song's header fields are instruments, priority, reverb (options: MIDI songs)");
      }

      self.edit_entry(&format!("{field} of {key}"), key, |song| match value {
         None if field == "options" => {
            song.remove(field);
         }
         value => song.set(field, value.unwrap_or(Json::Null)),
      })
   }
}

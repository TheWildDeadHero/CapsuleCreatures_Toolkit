//! `capsule-studio audio`: songs, their tracks and commands, and MIDI files taken in.

use std::collections::HashMap;
use std::path::Path;

use studio_core::audio::Kind;
use studio_core::audio::song_view::{Ending, Note, SongView, WALK_LIMIT, seconds};
use studio_core::audio::songs::{
   COMMANDS_SUFFIX, MidiImport, SongForm, convert_midi, midi_options, midi_report,
};
use studio_core::compilers::audio::commands::key_name;
use studio_core::compilers::audio::decoder::disassemble;
use studio_core::error::system_message;
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, StudioError, refuse};

use super::audio::{DONE, NONE_WORD, REMOVE_WORD, open, save, value};
use super::common::{stem, write_text};
use crate::parser::{Arguments, Parser, whole_number};

/// Notes of a track that are printed, unless another number is given.
const DEFAULT_NOTES: i64 = 40;

/// Adds the commands of songs.
pub fn register(group: &mut Parser) {
   let songs = group.command(
      "songs",
      "the songs: key, form, tracks, priority, reverb, instrument set, sound numbers",
   );
   songs.run(list_songs);
   let song = group.command(
      "song",
      "one song: its tracks (notes, programs, end or loop), tempo and frames to its end",
   );
   song.argument("key");
   song
      .argument("--commands")
      .flag()
      .help("the text form (.cseq disassembly)");
   song
      .argument("--track")
      .whole()
      .help("this track's commands with their ticks");
   song
      .argument("--notes")
      .flag()
      .help("each track's notes (tick, length, key, velocity)");
   song
      .argument("--limit")
      .whole()
      .default(DEFAULT_NOTES)
      .help("notes per track at most (0: all)");
   song
      .argument("--tempo")
      .flag()
      .help("the tempo map (TEMPO commands with their frames)");
   song.run(show_song);
   let set = group.command(
      "song-set",
      "a song's header field: FIELD VALUE (instruments, priority, reverb (none: leave it), options (MIDI songs; - \
       removes))",
   );
   set.argument("key");
   set.argument("field");
   set.argument("value");
   set.run(|given| {
      let audio = open(given)?;
      let (field, text) = (given.text("field"), given.text("value"));
      let value = match field {
         "options" => (text != REMOVE_WORD).then(|| text.into()),
         "reverb" if text == NONE_WORD => None,
         _ => Some(value(text)),
      };
      audio.set_song_field(given.text("key"), field, value)?;
      save(&audio)
   });
   let export = group.command(
      "export-song",
      "a song's text form to a .cseq file (or its compiled bytes to a .seq file)",
   );
   export.argument("key");
   export.argument("out");
   export.run(export_song);
}

/// Adds the command for MIDI files.
pub fn register_midi(group: &mut Parser) {
   let import = group.command(
      "midi-import",
      "a MIDI file as a song (the engine's midi_song.py), with its end-tick report",
   );
   import.argument("midi");
   import.argument("name");
   import.argument("--options").default("").help(
      "a conversion config line, given as --options=\"-E -R50 -G_main -V080\" (with the = sign, as it starts with -)",
   );
   import
      .argument("--instruments")
      .help("the instrument set (over -G)");
   import.argument("--priority").whole();
   import.argument("--reverb").help("0-127 or none");
   import.argument("--volume").whole();
   import
      .argument("--form")
      .choices(SongForm::NAMES)
      .default(SongForm::default().name())
      .help("midi: the MIDI file and its options (the build converts); compiled: the converted bytes");
   import
      .argument("--player")
      .help("also add a song table entry on this player");
   import
      .argument("--sound-name")
      .help("the entry's name key (sound:NAME)");
   import.argument("--replace").flag();
   import
      .argument("--report-only")
      .flag()
      .help("convert and report; change nothing");
   import
      .argument("--listing")
      .flag()
      .help("also print each track's commands with their ticks");
   import.run(import_midi);
}

fn list_songs(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let mut numbers: HashMap<String, Vec<String>> = HashMap::new();

   for sound in audio.sounds() {
      if let Some(song) = sound.song {
         numbers.entry(song).or_default().push(sound.number.to_string());
      }
   }

   let data = audio.document.data();

   for song in data.entries(Kind::Song.section()) {
      let shown = |field: &str, default: &str| song.get(field).map_or(default.to_string(), plain);
      let key = shown("key", "None");
      let form = ["data", "asm", "midi"].into_iter().find(|form| song.has(form));
      let tracks = match audio.song_code(&key) {
         Ok(code) => code.tracks.len().to_string(),
         Err(problem) => format!("error: {problem}"),
      };
      println!(
         "{key}  {}  tracks {tracks}  priority {}  reverb {}  {}  sounds {}",
         form.unwrap_or("?"),
         shown("priority", "0"),
         shown("reverb", "None"),
         shown("instruments", "None"),
         numbers.get(&key).map_or("-".to_string(), |own| own.join(","))
      );
   }

   Ok(DONE)
}

fn show_song(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let key = given.text("key");
   let song = SongView::of(audio.song_code(key)?);

   if given.flag("commands") {
      print!("{}", disassemble(&song.code.data, &song.code.tracks));
      return Ok(DONE);
   }

   if let Some(track) = given.maybe_whole("track") {
      let count = song.tracks.len();
      let Some(track) = usize::try_from(track).ok().filter(|track| *track < count) else {
         refuse!("track {track}: the song has {count}");
      };
      println!("{}", song.listing(track).join("\n"));
      return Ok(DONE);
   }

   let ending = match song.end_frame() {
      Some(frame) => format!("ends on frame {frame} ({:.2} s)", seconds(frame)),
      None => "loops".to_string(),
   };
   println!(
      "{key}: {} tracks, {} bytes, {} ticks, {ending}",
      song.tracks.len(),
      song.code.data.len(),
      song.length()
   );

   for track in &song.tracks {
      let programs = match &track.programs[..] {
         [] => "-".to_string(),
         programs => format!("{programs:?}"),
      };
      let ending = match &track.ending {
         Ending::Broken(problem) => problem.clone(),
         Ending::End(tick) => format!("end tick {tick}"),
         Ending::Loop(tick, target) => format!("loops at tick {tick} to @{target}"),
         Ending::RunsOn => format!("runs on past tick {WALK_LIMIT}"),
      };
      println!(
         "track {} @{}: {} notes, programs {programs}, {ending}",
         track.index,
         track.start,
         track.notes.len()
      );

      if given.flag("notes") {
         print_notes(&track.notes, given.whole("limit"));
      }
   }

   if given.flag("tempo") {
      println!("tempo: start 75 (tempo 150, a tick a frame)");

      for change in &song.tempo {
         println!(
            "   tick {:6} frame {:6} track {}: TEMPO {}",
            change.tick,
            song.frame_of(change.tick),
            change.track,
            change.beats
         );
      }
   }

   Ok(DONE)
}

/// Prints notes, at most some of them: 0 prints all, and a number below 0 leaves out so many at the end.
fn print_notes(notes: &[Note], most: i64) {
   let places = usize::try_from(most.unsigned_abs()).unwrap_or(usize::MAX);
   let count = match most {
      0 => notes.len(),
      1.. => notes.len().min(places),
      _ => notes.len().saturating_sub(places),
   };

   for note in &notes[..count] {
      println!(
         "   tick {:6} +{:<4} {:5} v{:<3}{}  program {}",
         note.tick,
         note.length,
         key_name(note.played),
         note.velocity,
         if note.is_held { " held" } else { "" },
         note.program.unwrap_or(-1)
      );
   }

   if count < notes.len() {
      println!("   ... {} more", notes.len() - count);
   }
}

fn export_song(given: &Arguments) -> Outcome<u8> {
   let song = open(given)?.song_code(given.text("key"))?;
   let out = Path::new(given.text("out"));
   let ending = out
      .extension()
      .map(|ending| format!(".{}", ending.to_string_lossy()));

   if ending.as_deref() == Some(COMMANDS_SUFFIX) {
      std::fs::write(out, &song.data).map_err(|problem| StudioError::new(system_message(&problem, out)))?;
      println!(
         "wrote {} ({} bytes; tracks {:?})",
         out.display(),
         song.data.len(),
         song.tracks
      );
   } else {
      write_text(given.text("out"), &disassemble(&song.data, &song.tracks))?;
      println!("wrote {}", out.display());
   }

   Ok(DONE)
}

fn import_midi(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let mut fields = Json::object([]);

   if let Some(set) = given.maybe("instruments").filter(|set| !set.is_empty()) {
      fields.set("instruments", Kind::Instruments.key(set));
   }

   for field in ["priority", "volume"] {
      if let Some(number) = given.maybe_whole(field) {
         fields.set(field, number);
      }
   }

   match given.maybe("reverb") {
      Some(NONE_WORD) => fields.set("reverb", Json::Null),
      Some(text) => match whole_number(text) {
         Some(number) => fields.set("reverb", number),
         None => refuse!("invalid literal for int() with base 10: {}", repr_text(text)),
      },
      None => {}
   }

   let path = Path::new(given.text("midi"));
   let source = std::fs::read(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
   let options = midi_options(given.text("options"), &fields)?;
   let song = convert_midi(&source, &options, &stem(path))?;
   println!("{}", midi_report(&song)?.join("\n"));

   if given.flag("listing") {
      print!("{}", song.listing()?);
   }

   if given.flag("report_only") {
      return Ok(DONE);
   }

   let form = SongForm::of(given.text("form"))?;
   let import = MidiImport {
      name: given.text("name").to_string(),
      options: given.text("options").to_string(),
      fields: Some(fields),
      form,
      player: given.maybe("player").map(str::to_string),
      sound_name: given.maybe("sound_name").map(str::to_string),
      replaces: given.flag("replace"),
   };
   let (entry, sound) = audio.import_midi(path, &import)?;
   let shown = |field: &str| entry.text(field).unwrap_or_default().to_string();
   let file = entry.text("midi").or(entry.text("data")).unwrap_or_default();
   let sound = match (sound, &import.player) {
      (Some(number), Some(player)) => format!(", sound {number} on {player}"),
      _ => String::new(),
   };
   println!("{}: {} form ({file}){sound}", shown("key"), form.name());
   save(&audio)
}

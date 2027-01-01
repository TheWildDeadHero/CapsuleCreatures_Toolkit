//! `capsule-studio audio MANIFEST ...`: a game's audio manifest: every action of the audio page. A change is checked as
//! the build checks it before anything is saved.

use std::path::Path;

use studio_core::audio::sounds::{PlayerChanges, SoundChanges};
use studio_core::audio::{AudioManifest, Kind};
use studio_core::compilers::audio::checks::{CLIP_TRACKS, MAX_ALL_TRACKS};
use studio_core::json::{self, Json};
use studio_core::{Outcome, refuse};

use super::{audio_renders, audio_samples, audio_songs, audio_voices};
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
pub const DONE: u8 = 0;

/// Status of a check that found problems.
const HAS_PROBLEMS: u8 = 1;

/// The word for no song, and for a reverb left as it is.
pub const NONE_WORD: &str = "none";

/// The word that takes something off.
pub const REMOVE_WORD: &str = "-";

/// The answers of a yes or no option.
const ANSWERS: [(&str, bool); 6] = [
   ("false", false),
   ("no", false),
   ("off", false),
   ("on", true),
   ("true", true),
   ("yes", true),
];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "audio",
      "a game's audio: songs, instruments, samples, MIDI import, sounds",
   );
   group
      .argument("manifest")
      .help("audio manifest (capsule.audio/1, audio.json)");
   group.commands_named("ACTION");
   register_manifest(group);
   audio_songs::register(group);
   audio_renders::register(group);
   audio_voices::register(group);
   audio_samples::register(group);
   audio_songs::register_midi(group);
   register_sounds(group);
   register_players(group);
   let remove = group.command(
      "remove",
      "remove an entry (sample:, wave:, keymap:, bank:, instruments:, song:, clip:) nothing names",
   );
   remove.argument("key");
   remove.run(|given| {
      let audio = open(given)?;
      audio.remove(given.text("key"))?;
      save(&audio)
   });
}

/// Opens the manifest.
pub fn open(given: &Arguments) -> Outcome<AudioManifest> {
   let path = Path::new(given.text("manifest"));

   if !path.is_file() {
      let path = path.display();
      refuse!("{path} does not exist (capsule-studio audio {path} new makes one)");
   }

   AudioManifest::open(path)
}

/// Saves the manifest and the data files taken in.
pub fn save(audio: &AudioManifest) -> Outcome<u8> {
   audio.document.save()?;
   let name = audio.document.path().file_name().unwrap_or_default();
   println!("saved {}", name.to_string_lossy());
   Ok(DONE)
}

/// A value: JSON when it is, or else the text.
pub fn value(text: &str) -> Json {
   json::parse(text).unwrap_or_else(|_| text.into())
}

fn register_manifest(group: &mut Parser) {
   let new = group.command(
      "new",
      "a new manifest with the default mixer and players (the file must not exist)",
   );
   new.run(|given| {
      let path = Path::new(given.text("manifest"));

      if path.exists() {
         refuse!("{} exists already", path.display());
      }

      AudioManifest::create(path)?.document.save()?;
      println!("wrote {}", path.display());
      Ok(DONE)
   });
   let check = group.command(
      "check",
      "the manifest's problems as the engine's format.py finds them (exit 1 when there are any)",
   );
   check.run(check_manifest);
   let info = group.command("info", "mixer, players and what the manifest holds");
   info.run(show_info);
   let mixer = group.command(
      "mixer-set",
      "a mixer setting: FIELD VALUE (rate, channels, master_volume, dac_bits, output)",
   );
   mixer.argument("field");
   mixer.argument("value");
   mixer.run(|given| {
      let audio = open(given)?;
      audio.set_mixer(given.text("field"), value(given.text("value")))?;
      save(&audio)
   });
}

fn check_manifest(given: &Arguments) -> Outcome<u8> {
   let problems = open(given)?.problems();

   if problems.is_empty() {
      println!("ok");
      return Ok(DONE);
   }

   problems.iter().for_each(|problem| println!("{problem}"));
   println!("{} problems", problems.len());
   Ok(HAS_PROBLEMS)
}

fn start_check(has_start_check: bool) -> &'static str {
   if has_start_check { "  start check" } else { "" }
}

fn show_info(given: &Arguments) -> Outcome<u8> {
   let audio = open(given)?;
   let settings: Vec<String> = audio
      .mixer()
      .iter()
      .map(|(name, value)| format!("{name} {value}"))
      .collect();
   println!("mixer: {}", settings.join(", "));

   for (index, player) in audio.players().iter().enumerate() {
      println!(
         "player {index}: {}  {} tracks{}",
         player.name,
         player.tracks,
         start_check(player.has_start_check)
      );
   }

   println!(
      "tracks {} of {MAX_ALL_TRACKS} (with the clip players' {CLIP_TRACKS})",
      audio.track_total()
   );
   let data = audio.document.data();

   for section in Kind::ALL.map(Kind::section).into_iter().chain(["song_table"]) {
      println!("{section}: {}", data.entries(section).len());
   }

   Ok(DONE)
}

/// The song an argument names; nothing for "none".
fn song_named(text: &str) -> Option<String> {
   (text != NONE_WORD).then(|| Kind::Song.key(text))
}

fn register_sounds(group: &mut Parser) {
   let sounds = group.command(
      "sounds",
      "the song table: number, song, player, name, priority, start check",
   );
   sounds.run(|given| {
      for sound in open(given)?.sounds() {
         println!(
            "{:4} {:24} {:10} priority {:3}{}{}",
            sound.number,
            sound.song.as_deref().unwrap_or("None"),
            sound.player,
            sound.priority,
            start_check(sound.has_start_check),
            sound
               .name
               .filter(|name| !name.is_empty())
               .map_or(String::new(), |name| format!("  {name}"))
         );
      }

      Ok(DONE)
   });
   let set = group.command("sound-set", "a song table entry");
   set.argument("number").whole();
   set.argument("--song").help("a song key or none");
   set.argument("--player");
   set.argument("--name").help("sound:NAME, or - to remove it");
   set.run(|given| {
      let audio = open(given)?;
      // An empty name changes nothing.
      let name = given.maybe("name").filter(|name| !name.is_empty());
      let changes = SoundChanges {
         song: given.maybe("song").map(song_named),
         player: given.maybe("player").map(str::to_string),
         name: name.map(|name| (name != REMOVE_WORD).then(|| name.to_string())),
      };
      audio.set_sound(given.whole("number"), changes)?;
      save(&audio)
   });
   let add = group.command("sound-add", "append a song table entry: SONG|none PLAYER");
   add.argument("song");
   add.argument("player");
   add.argument("--name");
   add.run(|given| {
      let audio = open(given)?;
      let song = song_named(given.text("song"));
      let number = audio.add_sound(song.as_deref(), given.text("player"), given.maybe("name"))?;
      println!("sound {number}");
      save(&audio)
   });
   let remove = group.command("sound-remove", "remove the last song table entry");
   remove.argument("number").whole();
   remove.run(|given| {
      let audio = open(given)?;
      audio.remove_sound(given.whole("number"))?;
      save(&audio)
   });
}

fn register_players(group: &mut Parser) {
   let players = group.command("players", "the players: tracks, start check, the sounds on each");
   players.run(|given| {
      let audio = open(given)?;
      let sounds = audio.sounds();

      for (index, player) in audio.players().iter().enumerate() {
         let own = sounds.iter().filter(|sound| sound.player_index == Some(index));
         println!(
            "{index}: {}  {} tracks{}  {} sounds",
            player.name,
            player.tracks,
            start_check(player.has_start_check),
            own.count()
         );
      }

      Ok(DONE)
   });
   let set = group.command("player-set", "a player's name, tracks or start check");
   set.argument("index").whole();
   set.argument("--name");
   set.argument("--tracks").whole();
   set.argument("--start-check")
      .choices(ANSWERS.map(|(word, _)| word));
   set.run(|given| {
      let audio = open(given)?;
      let answer = |word: &str| {
         ANSWERS
            .iter()
            .find(|(own, _)| *own == word)
            .map(|(_, answer)| *answer)
      };
      let changes = PlayerChanges {
         name: given.maybe("name").map(str::to_string),
         tracks: given.maybe_whole("tracks"),
         has_start_check: given.maybe("start_check").and_then(answer),
      };
      audio.set_player(given.whole("index"), changes)?;
      save(&audio)
   });
   let add = group.command("player-add", "a new player");
   add.argument("name");
   add.argument("tracks").whole();
   add.argument("--start-check").flag();
   add.run(|given| {
      let audio = open(given)?;
      let index = audio.add_player(
         given.text("name"),
         given.whole("tracks"),
         given.flag("start_check"),
      )?;
      println!("player {index}");
      save(&audio)
   });
}

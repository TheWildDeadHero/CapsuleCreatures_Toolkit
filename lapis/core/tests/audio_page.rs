//! The Audio page: songs, instruments, samples, MIDI files and sound effects of a small game, and how they are played.

#[path = "common/audio_game.rs"]
mod audio_game;
mod common;

use std::fs;

use audio_game::{AudioDesk, MANIFEST, audio_game, note_midi, saw_wav};
use common::Place;
use studio_core::audio::wave_file;
use studio_core::studio::{Input, Page, SoundChange, accepted};

#[test]
fn opens_and_checks_the_manifest() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_songs");
   desk.wait();
   assert!(desk.said("audio.problems").starts_with("No problems"));
   desk.page.command("audio.check");
   assert_eq!(desk.page.take_status().as_deref(), Some("No problems"));
   desk.page.command("audio.build");
   assert!(
      desk
         .page
         .take_status()
         .is_some_and(|line| line.contains("nothing else"))
   );

   let bad = desk.manifest().with(&[("players", "none".into())]);
   place.write("audio/bad.json", &studio_core::json::format(&bad));
   desk.page.command("audio.open");
   desk.answer_path(&place.file("audio/bad.json"));
   desk.wait();
   assert!(!desk.rows("audio.problems").is_empty());
}

#[test]
fn a_manifest_is_made_and_saved_under_another_name() {
   let place = Place::new();
   let project = audio_game(&place);
   let mut desk = AudioDesk::open(&project, "audio_songs");
   desk.set("priority", 9);
   desk.page.command("audio.save_as");
   desk.answer_path(&place.file("other/copy.json"));
   assert!(place.file("other/samples/sine.bin").is_file());
   assert!(place.file("other/songs/tune.cseq").is_file());
   assert_eq!(
      place.read("other/copy.json").entries("songs")[0].integer("priority"),
      Some(9)
   );
   assert_eq!(
      place.read(MANIFEST).entries("songs")[0].integer("priority"),
      Some(0)
   );
   desk.wait();
   assert!(desk.said("audio.problems").starts_with("No problems"));
   desk.page.undo();
   assert_eq!(desk.element("priority").value, "0");

   // Another one is opened only after the changes were settled.
   desk.page.command("audio.open");
   desk.answer_path(&place.file(MANIFEST));
   let ask = desk.page.take_ask().expect("changes are settled first");
   desk.page.answer(&ask.id, &accepted([]));
   assert_eq!(
      place.read("other/copy.json").entries("songs")[0].integer("priority"),
      Some(0)
   );

   fs::remove_file(place.file(MANIFEST)).expect("the manifest goes");
   let mut desk = AudioDesk::open(&project, "");
   desk.page.input("audio.create", Input::Press);
   assert!(place.file(MANIFEST).is_file());
   desk.show("audio_songs");
   assert_eq!(desk.said("facts"), "No song");
}

#[test]
fn songs_are_edited_and_heard() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_songs");
   desk.set("songs", "song:tune");
   assert!(desk.said("facts").starts_with("3 tracks, "));
   assert_eq!(desk.rows("tracks").len(), 3);
   desk.set("priority", 4);
   assert_eq!(desk.entry("songs", "song:tune").integer("priority"), Some(4));
   desk.page.undo();
   assert_eq!(desk.entry("songs", "song:tune").integer("priority"), Some(0));
   desk.edit("tracks", "2", 4, "true");
   assert!(desk.text("commands").contains("TRACK"));
   desk.set("command_track", 1);
   assert!(desk.text("commands").contains("PROGRAM 1"));
   assert_eq!(desk.rows("tempo").len(), 1);
   assert!(desk.drawn("roll") > 20);

   desk.set("bar.seconds", 2);
   desk.press("bar.render");
   assert!(!desk.element("bar.render").enabled);
   desk.wait();
   let status = desk.said("bar.status");
   assert!(status.contains("tracks [2] muted"), "{status}");
   desk.edit("tracks", "0", 5, "true");
   desk.press("bar.render");
   desk.wait();
   let status = desk.said("bar.status");
   assert!(status.contains("tracks [1, 2] muted"), "{status}");
   desk.edit("tracks", "0", 5, "false");
   desk.press("bar.render");
   desk.wait();
   assert!(desk.drawn("wave") > 300);
   assert!(desk.drawn("lanes") > 50);
   let frames = desk.canvas("lanes").size(400.0).0;
   desk.click("lanes", 52.0 + 2.0 * 20.0 + 0.5, 5.0);
   assert!(frames > 200.0);
   assert!(
      desk.said("frame").starts_with("Frame 21: "),
      "{}",
      desk.said("frame")
   );
   assert!(!desk.rows("channels").is_empty());

   desk.press("bar.play");
   let Some(SoundChange::Play(sound)) = desk.page.take_sound() else {
      panic!("nothing is played");
   };
   assert_eq!((sound.rate, sound.channels), (13_379, 2));
   desk.pass(16);
   desk.canvas("roll").take_damage();
   desk.pass(1000);
   assert!(desk.page.is_moving());
   assert!(
      desk.canvas("roll").take_damage().is_some(),
      "the playhead goes on"
   );
   desk.page.sound_failed("No sound output was found");
   assert!(desk.said("bar.status").ends_with("; No sound output was found"));
   assert!(desk.page.take_opened().is_some() && desk.page.is_moving());
   desk.press("bar.stop");
   assert_eq!(desk.page.take_sound(), Some(SoundChange::Stop));
   assert!(!desk.page.is_moving());

   desk.press("bar.play");
   desk.show("audio_samples");
   desk.page.take_sound();
   assert!(!desk.page.is_moving(), "another tab silences it");
   desk.show("audio_songs");

   desk.press("bar.save");
   desk.answer_path(&place.file("copy.wav"));
   let copy = wave_file::read(&place.file("copy.wav")).expect("a WAV file");
   assert_eq!(copy.samples, *sound.samples);
   desk.press("export");
   desk.answer_path(&place.file("tune.cseq"));
   let text = fs::read_to_string(place.file("tune.cseq")).expect("the text is written");
   assert!(text.contains("TRACK"));
}

#[test]
fn instruments_are_edited() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_instruments");
   desk.set("sets", "instruments:main");
   desk.set("voices", 1);
   assert!(desk.said("voice_facts").contains("instruments:kit"));
   let voice = |desk: &AudioDesk, at: usize| {
      let bank = desk.entry("voice_banks", "bank:main");
      bank.entries("voices")[at].clone()
   };
   desk.set("field.duty", 3);
   assert_eq!(voice(&desk, 1).integer("duty"), Some(3));
   assert!(desk.drawn("envelope") > 50);
   let label = desk.page.undo_label();
   desk.set("field.sustain", 99);
   assert_eq!(desk.page.undo_label(), label, "a wrong value is refused");
   assert!(
      desk
         .page
         .take_status()
         .is_some_and(|line| line.contains("sustain"))
   );
   desk.page.take_ask();
   desk.set("kind", "noise");
   assert_eq!(voice(&desk, 1).text("kind"), Some("noise"));
   desk.page.undo();
   assert_eq!(voice(&desk, 1).text("kind"), Some("square"));

   desk.set("voices", 5);
   assert_eq!(desk.rows("split").len(), 2);
   desk.click("keys", 60.0 * 7.0 + 1.0, 3.0);
   desk.canvas("keys").hold_shift(true);
   desk.click("keys", 71.0 * 7.0 + 1.0, 3.0);
   assert!(desk.said("key_range").ends_with("(60-71)"));
   desk.set("entry", 1);
   desk.press("set_keys");
   let entries = desk.entry("keymaps", "keymap:halves");
   assert_eq!(entries.entries("entries")[65].as_integer(), Some(1));
   assert_eq!(desk.rows("split").len(), 3);

   desk.set("voices", 6);
   assert!(!desk.rows("drums").is_empty());
   desk.input("drums", Input::ActivateRow("36".to_string()));
   assert_eq!(desk.element("sets").value, "instruments:kit");
   assert_eq!(desk.element("voices").value, "36");
   assert!(desk.text("overlaps").contains("share 128 voices"));
   assert!(desk.drawn("banks") > 5);

   desk.set("new_name", "lead");
   desk.press("add_set");
   assert_eq!(desk.element("sets").value, "instruments:lead");
   desk.set("new_kind", "square");
   desk.press("append_voice");
   let lead = desk.entry("instrument_sets", "instruments:lead");
   assert_eq!(lead.entries("voices")[0].text("kind"), Some("square"));
   desk.press("bar.render");
   desk.wait();
   let status = desk.said("bar.status");
   assert!(status.starts_with("song:square_note_"), "{status}");
}

#[test]
fn a_wav_file_becomes_a_sample() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_samples");
   fs::write(place.file("saw.wav"), saw_wav(1024, 256)).expect("a WAV file");
   desk.press("import.browse");
   desk.answer_path(&place.file("saw.wav"));
   assert_eq!(desk.element("import.name").value, "saw");
   desk.set("import.format", "dpcm4");
   desk.press("import.convert");
   let status = desk.said("import.status");
   assert!(
      status.starts_with("dpcm4, ") && status.ends_with("loop from 256"),
      "{status}"
   );
   assert!(desk.drawn("wave") > 300);
   desk.press("import.add");
   assert_eq!(desk.element("samples").value, "sample:saw");
   assert!(desk.said("facts").contains("(imported, saved with the manifest)"));
   desk.page.save().expect("it is written");
   assert!(place.file("audio/samples/saw.bin").is_file());
   desk.set("loop_start", 300);
   assert_eq!(
      desk.entry("samples", "sample:saw").integer("loop_start"),
      Some(300)
   );
   desk.press("bar.render");
   desk.wait();
   assert!(desk.said("bar.status").starts_with("song:sample_note_"));
   desk.set("import.path", "missing.wav");
   desk.press("import.convert");
   assert!(desk.said("import.status").contains("No such file"));
}

#[test]
fn a_midi_file_becomes_a_song() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_midi");
   fs::write(place.file("note.mid"), note_midi()).expect("a MIDI file");
   desk.press("convert");
   assert_eq!(desk.said("status"), "Choose a MIDI file first");
   desk.set("path", place.file("note.mid").display());
   desk.set("name", "note");
   desk.set("instruments", "instruments:main");
   desk.set("exact", "true");
   let options = desk.element("options").value;
   assert_eq!(options, "-V127 -Gmain -P0 -E");
   desk.press("convert");
   let report = desk.text("report");
   assert!(report.contains("end tick 24"), "{report}");
   assert!(report.contains("before the track's first PROGRAM"), "{report}");
   assert!(desk.text("listing").contains("track 0"));
   desk.press("bar.render");
   desk.wait();
   let status = desk.said("bar.status");
   assert!(status.starts_with("song:note on music"), "{status}");
   desk.set("player", "sfx");
   desk.press("import");
   assert_eq!(
      desk.said("status"),
      "Added song:note (midi form) as sound 7 on sfx"
   );
   let sounds = desk.manifest().entries("song_table").to_vec();
   assert_eq!(sounds[7].text("song"), Some("song:note"));
}

#[test]
fn sounds_players_and_the_mixer_are_edited() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_sounds");
   desk.set("sounds", 1);
   desk.set("player", "sfx");
   desk.press("apply");
   let table = |desk: &AudioDesk| desk.manifest().entries("song_table").to_vec();
   assert_eq!(table(&desk)[1].text("player"), Some("sfx"));
   desk.set("song", "song:kit");
   desk.press("add");
   assert_eq!(table(&desk)[7].text("song"), Some("song:kit"));
   assert_eq!(desk.element("sounds").value, "7");
   desk.press("remove_last");
   assert_eq!(table(&desk).len(), 7);
   desk.set("new_player", "extra");
   desk.press("add_player");
   desk.edit("players", "3", 1, "2");
   let players = desk.manifest().entries("players").to_vec();
   assert_eq!(
      (players[3].text("name"), players[3].integer("tracks")),
      (Some("extra"), Some(2))
   );
   desk.set("mixer.master_volume", 9);
   let manifest = desk.manifest();
   assert_eq!(
      manifest
         .get("mixer")
         .and_then(|mixer| mixer.integer("master_volume")),
      Some(9)
   );
}

#[test]
fn sounds_are_played_alone_and_together() {
   let place = Place::new();
   let mut desk = AudioDesk::open(&audio_game(&place), "audio_sounds");
   desk.input("sounds", Input::ActivateRow("3".to_string()));
   desk.wait();
   let status = desk.said("bar.status");
   assert!(status.starts_with("sound 3 (song:fx_high) on sfx2"), "{status}");

   let numbers = [("first", 2), ("second", 3), ("delay", 10), ("frames", 60)];

   for (name, value) in numbers {
      desk.set(&format!("pair.{name}"), value);
   }

   desk.press("pair_bar.render");
   desk.wait();
   assert_eq!(
      desk.said("pair_bar.status"),
      "1 channels taken; the mix is ready to play"
   );
   let outcome = desk.text("outcome");
   assert!(outcome.contains("taken from sound 2"), "{outcome}");
   assert!(desk.drawn("chart") > 50);

   desk.set("clips", 1);
   desk.set("clip.hold", 20);
   desk.press("clip_bar.render");
   desk.wait();
   let status = desk.said("clip_bar.status");
   assert!(status.starts_with("clip 1 (clip:beep_reverse)"), "{status}");
}

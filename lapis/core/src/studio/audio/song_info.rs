//! What is told of a song: its length, its tracks, its tempo, and the channels in a frame of its render.

use super::drawing::{OPAQUE, track_paint};
use crate::audio::AudioManifest;
use crate::audio::song_view::{Ending, SongView, seconds};
use crate::audio::state_timeline::StateTimeline;
use crate::compilers::audio::commands::key_name;
use crate::json::Json;
use crate::studio::form::{CellForm, Element, Row};

/// The columns of the tracks' mute and solo boxes.
pub const MUTE_COLUMN: usize = 4;
pub const SOLO_COLUMN: usize = 5;

/// The fields that hold a song's commands, which are also the names of its forms.
const FORMS: [&str; 3] = ["data", "asm", "midi"];

/// A song in a line.
pub fn summary(song: &SongView, entry: &Json) -> String {
   let form = FORMS.into_iter().find(|form| entry.has(form)).unwrap_or("?");
   let ending = match song.end_frame() {
      Some(frame) => format!("ends on frame {frame} ({:.2} s)", seconds(frame)),
      None => "loops (plays until stopped)".to_string(),
   };
   format!(
      "{} tracks, {} bytes ({form} form), {} ticks, {ending}; {} tempo changes",
      song.tracks.len(),
      song.code.data.len(),
      song.length(),
      song.tempo.len()
   )
}

/// The tracks with their boxes.
pub fn track_table(id: &str, song: Option<&SongView>, muted: &[usize], solo: &[usize]) -> Element {
   let tracks = song.map_or(&[][..], |song| &song.tracks);
   let rows = tracks.iter().map(|track| {
      let programs: Vec<String> = track.programs.iter().map(ToString::to_string).collect();
      let ending = match &track.ending {
         Ending::Broken(problem) => problem.clone(),
         Ending::End(tick) => format!("end {tick}"),
         Ending::Loop(tick, _) => format!("loops at {tick}"),
         Ending::RunsOn => "runs on".to_string(),
      };
      let cells = [
         format!("Track {}", track.index),
         track.notes.len().to_string(),
         if programs.is_empty() {
            "-".to_string()
         } else {
            programs.join(", ")
         },
         ending,
         muted.contains(&track.index).to_string(),
         solo.contains(&track.index).to_string(),
      ];
      Row::new(track.index.to_string(), cells).colored(track_paint(track.index, OPAQUE))
   });
   let columns = [
      ("Track", CellForm::Text),
      ("Notes", CellForm::Text),
      ("Programs", CellForm::Text),
      ("End", CellForm::Text),
      ("Mute", CellForm::Check),
      ("Solo", CellForm::Check),
   ];
   Element::table(id, "", columns, rows.collect())
}

/// The changes of tempo.
pub fn tempo_table(id: &str, song: Option<&SongView>) -> Element {
   let columns = ["Tick", "Frame", "Seconds", "Track", "TEMPO"].map(|title| (title, CellForm::Text));
   let row = |song: &SongView, at: usize| {
      let change = &song.tempo[at];
      let frame = song.frame_of(change.tick);
      let cells = [
         change.tick.to_string(),
         frame.to_string(),
         format!("{:.2}", seconds(frame)),
         change.track.to_string(),
         change.beats.to_string(),
      ];
      Row::new(at.to_string(), cells)
   };
   let rows = song.map(|song| (0..song.tempo.len()).map(|at| row(song, at)).collect());
   Element::table(id, "", columns, rows.unwrap_or_default()).growing()
}

/// A frame of a render in a line.
pub fn frame_line(timeline: &StateTimeline, at: usize) -> String {
   let Some(frame) = timeline.frames.get(at) else {
      return "Click a frame".to_string();
   };
   let sounding = frame.channels.iter().filter(|channel| channel.is_sounding());
   format!(
      "Frame {}: {} channels sounding, {} tracks running",
      frame.frame,
      sounding.count(),
      timeline.running_tracks(at, None)
   )
}

/// The channels that tracks have in a frame of a render.
pub fn channel_table(id: &str, state: Option<(&StateTimeline, usize)>, audio: &AudioManifest) -> Element {
   let titles = [
      "Channel", "Player", "Track", "Key", "Velocity", "Priority", "Envelope", "Status",
   ];
   let mut rows = Vec::new();

   if let Some((timeline, at)) = state
      && let Some(frame) = timeline.frames.get(at)
   {
      let players = audio.players();

      for channel in frame.channels.iter().filter(|channel| channel.track != 0) {
         let (player, track) = match timeline.owner(channel) {
            Some((player, track)) => {
               let name = players.get(player).map_or("clip", |player| &player.name);
               (name.to_string(), track.to_string())
            }
            None => ("?".to_string(), "-1".to_string()),
         };
         let state = if channel.is_sounding() { "on" } else { "idle" };
         let cells = [
            channel.index.to_string(),
            player,
            track,
            key_name(channel.key),
            channel.velocity.to_string(),
            channel.priority.to_string(),
            channel.level.to_string(),
            format!("{state} ({:#04x})", channel.status),
         ];
         rows.push(Row::new(channel.index.to_string(), cells));
      }
   }

   Element::table(id, "", titles.map(|title| (title, CellForm::Text)), rows).growing()
}

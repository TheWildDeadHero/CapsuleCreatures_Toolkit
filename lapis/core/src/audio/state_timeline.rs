//! What the driver did in each frame of a render: who had which channel, and what the players and tracks were at.

use std::path::Path;

use super::renderer::state::{channel_status, track_flags};
use crate::compilers::audio::commands::key_name;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json};

/// A player's status bit for a pause.
pub const PAUSED: i64 = 0x8000_0000;

/// A player's status bits for its tracks.
pub const TRACK_BITS: i64 = 0xFFFF;

/// Characters of a channel in an overview.
const CELL_WIDTH: usize = 8;

/// A player in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerFrame {
   /// The number of its sound.
   pub sound: i64,
   /// Its status bits.
   pub status: i64,
   /// Its ticks so far.
   pub clock: i64,
   /// Its song's priority.
   pub priority: i64,
}

impl PlayerFrame {
   /// Whether it plays.
   pub fn is_playing(&self) -> bool {
      self.status & TRACK_BITS != 0 && self.status & PAUSED == 0
   }
}

/// A track in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackFrame {
   /// The key of its last note.
   pub key: i64,
   /// How hard that was hit.
   pub velocity: i64,
   /// Its volume.
   pub volume: i64,
   /// Its voice.
   pub program: i64,
   /// Where it is in its song.
   pub offset: i64,
   /// Whether it has not ended.
   pub is_running: bool,
}

/// A channel in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelFrame {
   /// Its number: the ones for samples come before the four for tones.
   pub index: i64,
   /// Its status bits; 0 while it is free.
   pub status: i64,
   /// The rank of the track it plays for, from 1; 0 for none.
   pub track: i64,
   /// The key it plays.
   pub key: i64,
   /// How hard that was hit.
   pub velocity: i64,
   /// Its note's priority.
   pub priority: i64,
   /// How loud its envelope is.
   pub level: i64,
}

impl ChannelFrame {
   /// Whether it sounds.
   pub fn is_sounding(&self) -> bool {
      self.status & i64::from(channel_status::SOUNDING) != 0 && self.track != 0
   }
}

/// A frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameState {
   /// Its number, from 1.
   pub frame: i64,
   /// The players, those of clips last.
   pub players: Vec<PlayerFrame>,
   /// The tracks of every player.
   pub tracks: Vec<TrackFrame>,
   /// The channels.
   pub channels: Vec<ChannelFrame>,
}

/// The frames of a render.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateTimeline {
   /// The frames.
   pub frames: Vec<FrameState>,
   /// The player of each track, and its number there.
   pub owners: Vec<(usize, usize)>,
}

fn number(entry: &Json, field: &str) -> i64 {
   entry.integer(field).unwrap_or_default()
}

fn frame_state(line: &Json, number_if_missing: usize) -> FrameState {
   let player = |player: &Json| PlayerFrame {
      sound: number(player, "sound"),
      status: number(player, "status"),
      clock: number(player, "clock"),
      priority: number(player, "priority"),
   };
   let track = |track: &Json| TrackFrame {
      key: number(track, "key"),
      velocity: number(track, "velocity"),
      volume: number(track, "vol"),
      program: number(track, "program"),
      offset: number(track, "offset"),
      is_running: number(track, "flags") & i64::from(track_flags::EXISTS) != 0,
   };
   let channel = |(index, channel): (usize, &Json)| ChannelFrame {
      index: channel.integer("index").unwrap_or(index as i64),
      status: number(channel, "status"),
      track: number(channel, "track"),
      key: number(channel, "key"),
      velocity: number(channel, "velocity"),
      priority: number(channel, "priority"),
      level: number(channel, "env"),
   };
   FrameState {
      frame: line.integer("frame").unwrap_or(number_if_missing as i64),
      players: line.entries("players").iter().map(player).collect(),
      tracks: line.entries("tracks").iter().map(track).collect(),
      channels: line.entries("channels").iter().enumerate().map(channel).collect(),
   }
}

impl StateTimeline {
   /// Reads the state a render wrote.
   pub fn read(path: &Path) -> Outcome<Self> {
      let text =
         std::fs::read_to_string(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
      let mut timeline = Self::default();

      for line in text.lines().filter(|line| !line.trim().is_empty()) {
         let line = json::parse(line)?;

         if timeline.owners.is_empty() {
            let players = line.entries("players").iter().enumerate();
            timeline.owners = players
               .flat_map(|(index, player)| {
                  let tracks = usize::try_from(number(player, "track_count")).unwrap_or_default();
                  (0..tracks).map(move |track| (index, track))
               })
               .collect();
         }

         let next = timeline.frames.len() + 1;
         timeline.frames.push(frame_state(&line, next));
      }

      Ok(timeline)
   }

   /// The player a channel plays for, and the track there.
   pub fn owner(&self, channel: &ChannelFrame) -> Option<(usize, usize)> {
      let place = usize::try_from(channel.track).ok()?.checked_sub(1)?;
      self.owners.get(place).copied()
   }

   /// A channel's owner as text; "-1.-1" when it has none.
   fn owner_text(&self, channel: &ChannelFrame, between: &str) -> String {
      match self.owner(channel) {
         Some((player, track)) => format!("{player}{between}{track}"),
         None => format!("-1{between}-1"),
      }
   }

   /// The tracks that have not ended in a frame, of one player or of all.
   pub fn running_tracks(&self, frame: usize, player: Option<usize>) -> usize {
      let tracks = self.frames.get(frame).map_or(&[][..], |state| &state.tracks);
      let owners = self.owners.iter().zip(tracks);
      owners
         .filter(|((owner, _), track)| track.is_running && player.is_none_or(|player| player == *owner))
         .count()
   }

   /// The channels over time: one line for every few frames, with the player, track and key each has.
   pub fn overview(&self, most_lines: usize, every: usize) -> Vec<String> {
      let Some(first) = self.frames.first() else {
         return vec!["(no frames)".to_string()];
      };
      let heads: Vec<String> = first
         .channels
         .iter()
         .map(|channel| format!("ch{:<6}", channel.index))
         .collect();
      let mut lines = vec![format!("frame  {}", heads.join(" "))];

      for state in self.frames.iter().step_by(every.max(1)).take(most_lines) {
         let cells: Vec<String> = state
            .channels
            .iter()
            .map(|channel| {
               let text = if channel.is_sounding() {
                  let owner = self.owner_text(channel, ".");
                  format!("{owner}:{:4}", key_name(channel.key))
               } else {
                  ".".to_string()
               };
               format!("{text:CELL_WIDTH$.CELL_WIDTH$}")
            })
            .collect();
         lines.push(format!("{:5}  {}", state.frame, cells.join(" ")));
      }

      lines
   }

   /// A frame's players and the channels that sound.
   pub fn frame_lines(&self, state: &FrameState) -> Vec<String> {
      let players = state.players.iter().enumerate().map(|(index, player)| {
         let paused = if player.status & PAUSED != 0 {
            " paused"
         } else {
            ""
         };
         format!(
            "player {index}: sound {} tracks {:#06x}{paused} clock {} priority {}",
            player.sound,
            player.status & TRACK_BITS,
            player.clock,
            player.priority
         )
      });
      let sounding = state.channels.iter().filter(|channel| channel.is_sounding());
      let channels = sounding.map(|channel| {
         format!(
            "channel {}: player {} key {} v{} priority {} envelope {}",
            channel.index,
            self.owner_text(channel, " track "),
            key_name(channel.key),
            channel.velocity,
            channel.priority,
            channel.level
         )
      });
      players.chain(channels).collect()
   }
}

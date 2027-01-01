//! Two sounds at once: which one has each channel, what one takes from the other, and whether a player refuses the
//! second.

use std::sync::atomic::AtomicBool;

use super::manifest::AudioManifest;
use super::previews::Progress;
use super::renderer::files::SEGMENTS_FILE;
use super::renders::{Render, RenderJob};
use super::song_view::FIRST_RENDER_FRAME;
use super::sounds::Sound;
use super::state_timeline::{ChannelFrame, FrameState, StateTimeline};
use super::wave_file::SIDES;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::repr_text;
use crate::refuse;

/// Frames two sounds run, unless another number is given.
pub const DEFAULT_FRAMES: i64 = 300;

/// Which of the two sounds has a channel, and with which track.
pub type Holder = (usize, usize);

/// A channel that a note of one sound took from the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Steal {
   /// The frame, from the start of the first sound.
   pub frame: usize,
   /// The channel.
   pub channel: i64,
   /// Who had it, and with which priority.
   pub lost: (Holder, i64),
   /// Who took it, and with which priority.
   pub taken: (Holder, i64),
}

/// What the player of two sounds is asked for.
pub struct PriorityJob {
   render: RenderJob,
   sounds: [usize; 2],
   players: [usize; 2],
   delay: i64,
   frames: i64,
}

/// What came of two sounds.
#[derive(Clone, Debug, PartialEq)]
pub struct Priority {
   /// Their numbers.
   pub sounds: [usize; 2],
   /// Frames between their starts.
   pub delay: i64,
   /// The numbers of the channels.
   pub channels: Vec<i64>,
   /// For each frame, who has each channel while it sounds.
   pub owners: Vec<Vec<Option<Holder>>>,
   /// For each frame, whether each sound plays.
   pub playing: Vec<[bool; 2]>,
   /// The channels one took from the other.
   pub steals: Vec<Steal>,
   /// Whether the second was refused: its player keeps what is more important.
   pub is_refused: bool,
   /// Whether both have the same player: then the second replaces the first.
   pub has_one_player: bool,
   /// What was heard from the start of the first sound on, in stereo.
   pub samples: Vec<i16>,
   /// Samples in a second.
   pub rate: u32,
   /// The render it was read from.
   pub render: Render,
}

impl AudioManifest {
   /// Prepares two sounds, the second some frames after the first.
   pub fn priority_job(
      &self,
      first: i64,
      second: i64,
      delay: i64,
      frames: i64,
      progress: Progress,
   ) -> Outcome<PriorityJob> {
      let sounds = [self.sound(first)?, self.sound(second)?];
      let player = |sound: &Sound| match sound.player_index {
         Some(player) => Ok(player),
         None => refuse!("no player {}", repr_text(&sound.player)),
      };
      Ok(PriorityJob {
         players: [player(&sounds[0])?, player(&sounds[1])?],
         render: self.pair_job([&sounds[0], &sounds[1]], delay, frames, progress)?,
         sounds: sounds.map(|sound| sound.number),
         delay,
         frames,
      })
   }
}

impl PriorityJob {
   /// Plays the sounds. Another thread stops it by setting the flag.
   pub fn run(&self, stop: &AtomicBool) -> Outcome<Priority> {
      let render = self.render.run(stop)?;
      let timeline = render.timeline()?;
      let wave = render.wave()?;
      let frame_samples = usize::try_from(render.number("output_samples_per_frame")).unwrap_or_default();
      let frame_samples = frame_samples * wave.sides;
      let frames = usize::try_from(self.frames).unwrap_or_default();
      // The first frame of a render is empty.
      let empty = (FIRST_RENDER_FRAME - 1) as usize;
      let samples = wave
         .samples
         .iter()
         .skip(empty * frame_samples)
         .take(frames * frame_samples);
      let mut priority = Priority {
         sounds: self.sounds,
         delay: self.delay,
         channels: Vec::new(),
         owners: Vec::new(),
         playing: Vec::new(),
         steals: Vec::new(),
         is_refused: false,
         has_one_player: self.players[0] == self.players[1],
         samples: samples.copied().collect(),
         rate: wave.rate,
         render,
      };
      let states = timeline.frames.iter().skip(empty).take(frames);
      priority.follow(&timeline, states, self.players);
      Ok(priority)
   }
}

/// The sound and track a channel is linked to, whether it sounds or not: a note can end in the frame it starts.
fn holder(
   timeline: &StateTimeline,
   state: &FrameState,
   channel: &ChannelFrame,
   players: [usize; 2],
) -> Option<Holder> {
   let (player, track) = timeline.owner(channel)?;
   let playing = state.players.get(player)?.sound;
   // When both have the same player, the second replaced the first.
   let sound = [1, 0]
      .into_iter()
      .find(|sound| players[*sound] == player && playing == *sound as i64)?;
   Some((sound, track))
}

impl Priority {
   fn follow<'a>(
      &mut self,
      timeline: &StateTimeline,
      states: impl Iterator<Item = &'a FrameState>,
      players: [usize; 2],
   ) {
      let mut last: Vec<Option<(Holder, i64)>> = Vec::new();

      for (frame, state) in states.enumerate() {
         if frame == 0 {
            self.channels = state.channels.iter().map(|channel| channel.index).collect();
            last = vec![None; self.channels.len()];
         }

         let mut owners = Vec::new();

         for (channel, last) in state.channels.iter().zip(&mut last) {
            let holder = holder(timeline, state, channel, players);

            if let (Some(taken), Some(lost)) = (holder, *last)
               && lost.0.0 != taken.0
               && !self.has_one_player
            {
               self.steals.push(Steal {
                  frame,
                  channel: channel.index,
                  lost,
                  taken: (taken, channel.priority),
               });
            }

            let owner = holder.filter(|_| channel.is_sounding());
            *last = owner.map(|owner| (owner, channel.priority));
            owners.push(owner);
         }

         let plays = |sound: usize| {
            let player = state.players.get(players[sound]);
            player.is_some_and(|player| player.sound == sound as i64 && player.is_playing())
         };
         self.owners.push(owners);
         self.playing.push([plays(0), plays(1)]);

         if frame as i64 == self.delay + 1 {
            let playing = state.players.get(players[1]);
            self.is_refused = playing.is_none_or(|player| player.sound != 1);
         }
      }
   }

   /// What came of it, as text.
   pub fn lines(&self) -> Vec<String> {
      let [first, second] = self.sounds;
      let delay = self.delay;
      let start = if self.is_refused {
         "refused (its player's start check: a higher-priority song was playing)"
      } else {
         "started"
      };
      let mut lines = vec![format!(
         "sound {first} at frame 0, sound {second} at frame {delay}: {start}"
      )];

      if self.has_one_player && !self.is_refused {
         lines.push(format!(
            "both play on one player: sound {second} replaced sound {first} at frame {delay}"
         ));
      }

      for steal in &self.steals {
         let shown = |((sound, track), priority)| {
            format!("sound {} track {track} (priority {priority})", self.sounds[sound])
         };
         lines.push(format!(
            "frame {}: channel {} taken from {} by {}",
            steal.frame,
            steal.channel,
            shown(steal.lost),
            shown(steal.taken)
         ));
      }

      if self.steals.is_empty() && !self.has_one_player {
         lines.push("no channel was taken from a sounding note".to_string());
      }

      lines
   }

   /// The mix of the channels for samples alone, without the tones, in 16 bits.
   pub fn sample_mix(&self) -> Outcome<Vec<i16>> {
      let path = self.render.folder.join(SEGMENTS_FILE);
      let mix = std::fs::read(&path).map_err(|problem| StudioError::new(system_message(&problem, &path)))?;
      let side = usize::try_from(self.render.number("samples_per_frame")).unwrap_or_default();
      let mut samples = Vec::with_capacity(mix.len());

      if side == 0 {
         return Ok(samples);
      }

      for frame in mix
         .chunks_exact(side * SIDES)
         .skip((FIRST_RENDER_FRAME - 1) as usize)
      {
         let (right, left) = frame.split_at(side);
         let pairs = right.iter().zip(left).flat_map(|(right, left)| [*right, *left]);
         samples.extend(pairs.map(|level| i16::from(level as i8) << u8::BITS));
      }

      Ok(samples)
   }
}

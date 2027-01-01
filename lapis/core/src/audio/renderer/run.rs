//! Plays a sound or a clip from its start to its end, a frame at a time.

use super::chip::PlayedFrame;
use super::clips::ClipSound;
use super::driver::Driver;
use super::state::MAX_PLAYERS;
use super::table::Table;
use crate::error::Outcome;

/// Frames played after the end, to hear notes fade.
pub const DEFAULT_TAIL: u32 = 30;

/// What is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
   /// A sound of the table.
   Sound(usize),
   /// A clip.
   Clip(ClipSound),
}

/// What is rendered, and how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
   /// What is played from the second frame on.
   pub play: Play,
   /// A second sound, and the frame it begins at.
   pub then: Option<(usize, u32)>,
   /// Frames played after everything ended.
   pub tail: u32,
   /// Frames played at most.
   pub most_frames: u32,
   /// Whether all of those are played, whatever ends: then nobody looks for the ends.
   pub is_fixed: bool,
   /// Whether it is mono.
   pub is_mono: bool,
   /// Whether the samples are the fine ones.
   pub is_fine: bool,
}

/// When a sound ended; 0 while it did not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct End {
   /// The frame its last track ended in.
   pub frame: u32,
   /// The frame its player told so: a tick later.
   pub status_frame: u32,
}

/// When the sounds of a render ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ends {
   /// The first.
   pub sound: End,
   /// The second.
   pub then: End,
}

/// What takes the frames.
pub trait FrameTaker {
   /// Takes a frame; frames count from 1. An error ends the render.
   fn take(&mut self, number: u32, driver: &Driver, played: &PlayedFrame) -> Outcome<()>;
}

/// A sound that plays.
#[derive(Clone, Copy)]
enum Voice {
   Player(usize),
   Clip(usize),
   Nothing,
}

impl Driver<'_> {
   /// Plays a sound on its player.
   fn play_sound(&mut self, sound: usize) -> Voice {
      let Some((song, player)) = self.table.sounds.get(sound).copied() else {
         return Voice::Nothing;
      };

      if player >= self.player_count {
         return Voice::Nothing;
      }

      self.begin_song(player, song, sound as u16);
      Voice::Player(player)
   }

   /// Notes when a sound ended.
   fn note_end(&self, end: &mut End, voice: Voice, frame: u32) {
      let (slot, is_over) = match voice {
         Voice::Player(player) => (player, self.players[player].has_ended()),
         Voice::Clip(number) => (MAX_PLAYERS + number, !self.is_clip_heard(number)),
         Voice::Nothing => (0, true),
      };
      let has_tracks = || {
         self.players[slot]
            .tracks()
            .any(|track| self.tracks[track].exists())
      };

      if end.frame == 0 && (matches!(voice, Voice::Nothing) || !has_tracks()) {
         end.frame = frame;
      }

      if end.status_frame == 0 && is_over {
         end.status_frame = frame;
      }
   }
}

/// Renders a sound or a clip. The first frame is empty, as after a game's start.
pub fn render(table: &Table, request: &Request, taker: &mut dyn FrameTaker) -> Outcome<Ends> {
   let mut driver = Driver::new(table, request.is_fine);
   let mut ends = Ends::default();
   let mut then_voice = None;
   let mut frame = 0;

   if request.is_mono {
      driver.play_in_mono();
   }

   let mut next_frame = |driver: &mut Driver| {
      if frame > 0 {
         driver.count_frame();
      }

      frame += 1;
      driver.run_frame();
      let played = driver.chip.play_frame(&driver.right, &driver.left);
      taker.take(frame, driver, &played).map(|()| frame)
   };

   let mut now = next_frame(&mut driver)?;
   let voice = match &request.play {
      Play::Sound(sound) => driver.play_sound(*sound),
      Play::Clip(clip) => Voice::Clip(driver.play_clip(clip)),
   };
   let then = request.then.filter(|_| matches!(request.play, Play::Sound(_)));

   while now < request.most_frames {
      if let Some((sound, _)) = then.filter(|(_, start)| now + 1 == *start) {
         then_voice = Some(driver.play_sound(sound));
      }

      now = next_frame(&mut driver)?;

      if request.is_fixed {
         continue;
      }

      driver.note_end(&mut ends.sound, voice, now);

      if let Some(voice) = then_voice {
         driver.note_end(&mut ends.then, voice, now);
      }

      let is_over = ends.sound.status_frame != 0 && (then.is_none() || ends.then.status_frame != 0);
      let last = ends.sound.status_frame.max(ends.then.status_frame);

      if is_over && now >= last.saturating_add(request.tail) {
         break;
      }
   }

   Ok(ends)
}

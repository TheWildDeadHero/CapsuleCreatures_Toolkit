//! Clips: single samples games play over their songs, as a song made for each.

use super::driver::{CLIP_SONG_BYTES, ClipSong, Driver};
use super::state::{CLIP_PLAYERS, MAX_PLAYERS, Playing};
use crate::compilers::audio::commands;

/// How a clip is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClipSound {
   /// The clip.
   pub clip: usize,
   /// 0 to 127.
   pub volume: u8,
   /// The place between left and right, from -64 to 63.
   pub pan: i8,
   /// The key times 256, and its fine part.
   pub pitch: i16,
   /// Ticks before it is let go.
   pub hold: u16,
   /// Its release.
   pub release: u8,
   /// A second track is tuned by this; 0 for none.
   pub chorus: u8,
   /// Its priority.
   pub priority: u8,
   /// Samples left out at its start.
   pub offset: u32,
}

/// The bits an argument has.
const ARGUMENT_BITS: u8 = 0x7F;
/// The place in the middle.
const CENTRE: u8 = 64;

impl Driver<'_> {
   /// Plays a clip on the clip player that is free or played longest. Gives its place among the clip players.
   pub fn play_clip(&mut self, sound: &ClipSound) -> usize {
      if sound.clip >= self.table.clips.len() {
         return 0;
      }

      let mut longest = 0;
      let mut chosen = 0;

      for number in 0..CLIP_PLAYERS {
         let player = &self.players[MAX_PLAYERS + number];
         let track = &self.tracks[usize::from(player.first_track)];

         if track.flags == 0 && !self.is_clip_heard(number) {
            chosen = number;
            break;
         }

         if longest < player.clock {
            longest = player.clock;
            chosen = number;
         }
      }

      let (data, starts) = clip_song(sound);
      let track_count = if sound.chorus != 0 { starts.len() } else { 1 };
      let song = ClipSong {
         data,
         clip: sound.clip,
      };
      self.clip_songs[chosen] = song;
      self.begin_tracks(
         MAX_PLAYERS + chosen,
         Playing::Clip,
         sound.clip as u16,
         sound.priority,
         &starts[..track_count],
      );
      chosen
   }

   /// Whether a clip player's first track has a channel.
   pub fn is_clip_heard(&self, number: usize) -> bool {
      let track = self.players[MAX_PLAYERS + number].first_track;
      let channel = self.tracks[usize::from(track)].channel;
      channel.is_some_and(|channel| self.channels[usize::from(channel)].track == track + 1)
   }
}

/// The song of a clip: two tracks that tune themselves and go on with the same commands.
fn clip_song(sound: &ClipSound) -> ([u8; CLIP_SONG_BYTES], [u16; 2]) {
   const ROUNDED: i16 = 0x80;
   const LOUDEST: u8 = 127;
   const SECOND_TRACK: u16 = 5;
   const BODY: u16 = 7;
   let pitch = sound.pitch.wrapping_add(ROUNDED);
   let key = (pitch >> 8) as u8 & ARGUMENT_BITS;
   let tune = (pitch >> 1) as u8 & ARGUMENT_BITS;
   let pan = (sound.pan as u8).wrapping_add(CENTRE) & ARGUMENT_BITS;
   let [body, body_high] = BODY.to_le_bytes();
   let offset = sound.offset.to_le_bytes();
   let hold = sound.hold.to_le_bytes();
   let first = [commands::FINE_TUNE, tune, commands::JUMP, body, body_high];
   let second = [
      commands::FINE_TUNE,
      sound.chorus.wrapping_add(tune) & ARGUMENT_BITS,
   ];
   let voice = [
      commands::PROGRAM,
      0,
      commands::VOLUME,
      sound.volume & ARGUMENT_BITS,
      commands::EXT,
      commands::EXT_START_OFFSET,
   ];
   let place = [
      commands::EXT,
      commands::EXT_RELEASE,
      sound.release,
      commands::PAN,
      pan,
   ];
   let note = [commands::NOTE, key, LOUDEST, commands::EXT, commands::EXT_HOLD];
   let end = [commands::NOTE_OFF, commands::END];
   let parts: [&[u8]; 8] = [&first, &second, &voice, &offset, &place, &note, &hold, &end];
   let mut data = [0; CLIP_SONG_BYTES];

   for (to, from) in data.iter_mut().zip(parts.into_iter().flatten()) {
      *to = *from;
   }

   (data, [0, SECOND_TRACK])
}

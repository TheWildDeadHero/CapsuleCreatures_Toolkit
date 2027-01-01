//! Notes: which channel plays one, how it begins and ends, and how fast keys are.

use super::driver::Driver;
use super::state::{Channel, SAMPLE_CHANNELS, channel_status, track_flags};
use super::table::{DRUMS, NO_VOICE, NOISE, SPLIT, SQUARE_SWEEP, Source, is_tone, plain_kind};
use crate::compilers::audio::commands::{COMMAND_FIRST, LENGTHS};

/// Keys of an octave.
const OCTAVE: u8 = 12;

/// How fast the keys of an octave are, 2^31 for the first.
const KEY_SPEEDS: [u32; OCTAVE as usize] = [
   2_147_483_648,
   2_275_179_671,
   2_410_468_894,
   2_553_802_834,
   2_705_659_852,
   2_866_546_760,
   3_037_000_500,
   3_217_589_947,
   3_408_917_802,
   3_611_622_603,
   3_826_380_858,
   4_053_909_305,
];

/// The register values of a tone's lowest octave, less 2048.
const TONE_PERIODS: [i32; OCTAVE as usize] = [
   -2004, -1891, -1785, -1685, -1591, -1501, -1417, -1337, -1262, -1192, -1125, -1062,
];

/// The register values of the noise's keys.
const NOISE_VALUES: [u8; 60] = [
   215, 214, 213, 212, 199, 198, 197, 196, 183, 182, 181, 180, 167, 166, 165, 164, 151, 150, 149, 148, 135,
   134, 133, 132, 119, 118, 117, 116, 103, 102, 101, 100, 87, 86, 85, 84, 71, 70, 69, 68, 55, 54, 53, 52, 39,
   38, 37, 36, 23, 22, 21, 20, 7, 6, 5, 4, 3, 2, 1, 0,
];

/// The number of the wave among the tone channels, and of the noise.
pub const WAVE_NUMBER: usize = 2;
/// See [`WAVE_NUMBER`].
pub const NOISE_NUMBER: usize = 3;

/// The bit of a voice's place and slide that says it is a drum's place.
const IS_PLACE: u8 = 0x80;

/// The upper half of a product.
fn upper(one: u32, other: u32) -> u32 {
   ((u64::from(one) * u64::from(other)) >> 32) as u32
}

/// Samples a second of a key; the fine part is in 256ths of a key.
fn sample_frequency(pitch: u32, key: u8, fine: u8) -> u32 {
   const HIGHEST: u8 = 178;
   const TOP_OCTAVE: u8 = 14;
   let (key, fine) = if key > HIGHEST {
      (HIGHEST, u8::MAX)
   } else {
      (key, fine)
   };
   let speed = |key: u8| KEY_SPEEDS[usize::from(key % OCTAVE)] >> (TOP_OCTAVE - key / OCTAVE);
   let (this, next) = (speed(key), speed(key + 1));
   upper(
      pitch,
      this.wrapping_add(upper(next.wrapping_sub(this), u32::from(fine) << 24)),
   )
}

/// What a tone channel's register says for a key.
fn tone_frequency(number: usize, key: u8, fine: u8) -> u32 {
   const LOWEST: u8 = 36;
   const HIGHEST: u8 = 130;
   const LOWEST_NOISE: u8 = 21;
   const REGISTER_BASE: i32 = 2048;

   if number == NOISE_NUMBER {
      let at = usize::from(key.saturating_sub(LOWEST_NOISE)).min(NOISE_VALUES.len() - 1);
      return NOISE_VALUES[at].into();
   }

   let (key, fine) = match key.checked_sub(LOWEST) {
      None => (0, 0),
      Some(key) if key > HIGHEST => (HIGHEST, u8::MAX),
      Some(key) => (key, fine),
   };
   let period = |key: u8| TONE_PERIODS[usize::from(key % OCTAVE)] >> (key / OCTAVE);
   let (this, next) = (period(key), period(key + 1));
   (this + ((i32::from(fine) * (next - this)) >> 8) + REGISTER_BASE) as u32
}

/// The number of a tone kind's channel, from 0 on.
fn tone_number(kind: u8) -> usize {
   usize::from(plain_kind(kind) - SQUARE_SWEEP)
}

impl Driver<'_> {
   /// An argument, if the track is at one.
   fn argument(&mut self, slot: usize, track: usize) -> Option<u8> {
      let at = self.tracks[track].offset;
      let byte = self.command_byte(slot, at);

      if byte >= COMMAND_FIRST {
         return None;
      }

      self.tracks[track].offset = at.wrapping_add(1);
      Some(byte)
   }

   /// Begins a note; its key, velocity and more ticks may follow.
   pub(super) fn begin_note(&mut self, slot: usize, track: usize, length: usize) {
      self.tracks[track].gate = LENGTHS[length];

      if let Some(key) = self.argument(slot, track) {
         self.tracks[track].key = key;

         if let Some(velocity) = self.argument(slot, track) {
            self.tracks[track].velocity = velocity;

            if let Some(ticks) = self.argument(slot, track) {
               let here = &mut self.tracks[track];
               here.gate = here.gate.wrapping_add(ticks);
            }
         }
      }

      let here = self.tracks[track];
      let (mut voice, mut key, mut drum_pan) = (here.voice, here.key, 0);
      let kind = plain_kind(voice.kind);

      if kind == SPLIT || kind == DRUMS {
         let Source::Voices(bank, first) = voice.source else {
            return;
         };
         let part = if kind == SPLIT {
            let keymap = self.table.keymaps.get(voice.keymap);
            keymap.map_or(0, |keymap| keymap[usize::from(here.key)])
         } else {
            here.key
         };
         voice = self.bank_voice(bank, first + usize::from(part));

         if matches!(plain_kind(voice.kind), SPLIT | DRUMS) {
            return;
         }

         if kind == DRUMS {
            const PLACE_CENTRE: u8 = 0xC0;
            key = voice.key;

            if voice.pan_sweep & IS_PLACE != 0 {
               drum_pan = voice.pan_sweep.wrapping_sub(PLACE_CENTRE).wrapping_mul(2) as i8;
            }
         }
      }

      if plain_kind(voice.kind) == NO_VOICE {
         return;
      }

      let priority = self.players[slot].priority.saturating_add(here.priority);
      let rank = track as u8 + 1;
      let is_tone = is_tone(voice.kind);
      let found = if is_tone {
         self.free_tone_channel(tone_number(voice.kind), priority, rank)
      } else {
         self.free_sample_channel(priority, rank)
      };
      let Some(channel) = found else {
         return;
      };

      self.link(channel, track);
      let here = &mut self.tracks[track];
      here.wave_delay_left = here.wave_delay;

      if here.wave_delay != 0 {
         self.clear_modulation(track);
      }

      self.compute_volume_and_pitch(track);
      let here = self.tracks[track];
      let index = usize::from(channel);
      self.channels[index] = Channel {
         gate: here.gate,
         note_key: here.key,
         velocity: here.velocity,
         priority,
         key,
         drum_pan,
         kind: voice.kind,
         source: voice.source,
         envelope: voice.envelope,
         echo_volume: here.echo_volume,
         echo_length: here.echo_length,
         ..self.channels[index]
      };
      self.set_channel_volume(index, track);

      if is_tone {
         self.channels[index].length = voice.tone_length;
         self.channels[index].sweep = tone_sweep(voice.pan_sweep);
      } else {
         self.channels[index].count = here.start_offset as i32;
      }

      self.set_channel_pitch(index, track);
      self.channels[index].status = channel_status::START;
      self.tracks[track].flags &= track_flags::KEPT;
   }

   /// The channel a note on a sample takes. Notes that were let go are cut off first, then those of a lower priority,
   /// then those of tracks further behind.
   fn free_sample_channel(&self, priority: u8, rank: u8) -> Option<u8> {
      let (mut lowest, mut last) = (priority, rank);
      let mut is_letting_go = false;
      let mut found = None;

      for (index, channel) in (0..).zip(&self.channels[..self.channel_count]) {
         if !channel.is_on() {
            return Some(index);
         }

         let is_let_go = channel.status & channel_status::STOP != 0;

         if is_let_go && !is_letting_go {
            is_letting_go = true;
            (lowest, last, found) = (channel.priority, channel.track, Some(index));
            continue;
         }

         if is_letting_go && !is_let_go {
            continue;
         }

         let is_as_low = channel.priority == lowest && channel.track >= last;

         if channel.priority < lowest || is_as_low {
            (lowest, last, found) = (channel.priority, channel.track, Some(index));
         }
      }

      found
   }

   /// The channel of a tone, if a note may take it.
   fn free_tone_channel(&self, number: usize, priority: u8, rank: u8) -> Option<u8> {
      let index = Self::tone_slot(number);
      let channel = &self.channels[index];
      let is_free = !channel.is_on()
         || channel.status & channel_status::STOP != 0
         || channel.priority < priority
         || (channel.priority == priority && channel.track >= rank);
      is_free.then_some(index as u8)
   }

   /// Puts a channel at the start of a track's list.
   fn link(&mut self, channel: u8, track: usize) {
      self.unlink(channel);
      let next = self.tracks[track].channel.replace(channel);

      if let Some(next) = next {
         self.channels[usize::from(next)].previous = Some(channel);
      }

      let here = &mut self.channels[usize::from(channel)];
      here.previous = None;
      here.next = next;
      here.track = track as u8 + 1;
   }

   /// Takes a channel out of its track's list. It keeps its own neighbours, as the engine's does.
   pub(super) fn unlink(&mut self, channel: u8) {
      let Channel {
         track,
         previous,
         next,
         ..
      } = self.channels[usize::from(channel)];

      if track == 0 {
         return;
      }

      match previous {
         Some(previous) => self.channels[usize::from(previous)].next = next,
         None => self.tracks[usize::from(track) - 1].channel = next,
      }

      if let Some(next) = next {
         self.channels[usize::from(next)].previous = previous;
      }

      self.channels[usize::from(channel)].track = 0;
   }

   /// Ends a track; its notes are let go.
   pub(super) fn end_track(&mut self, track: usize) {
      let mut at = self.tracks[track].channel;

      while let Some(channel) = at {
         let here = &mut self.channels[usize::from(channel)];
         here.status |= if here.is_on() { channel_status::STOP } else { 0 };
         self.unlink(channel);
         at = self.channels[usize::from(channel)].next;
      }

      self.tracks[track].flags = 0;
   }

   /// Cuts off the notes of a track.
   pub(super) fn stop_track(&mut self, track: usize) {
      if !self.tracks[track].exists() {
         return;
      }

      let mut at = self.tracks[track].channel.take();

      while let Some(channel) = at {
         let here = &mut self.channels[usize::from(channel)];
         let (was_playing, kind) = (here.status != 0, here.kind);
         here.status = 0;
         here.track = 0;
         at = here.next;

         if was_playing && is_tone(kind) {
            self.silence_tone(tone_number(kind));
         }
      }
   }

   /// Lets a held note go: the key may follow.
   pub(super) fn let_note_go(&mut self, slot: usize, track: usize) {
      if let Some(key) = self.argument(slot, track) {
         self.tracks[track].key = key;
      }

      let key = self.tracks[track].key;
      let mut at = self.tracks[track].channel;

      while let Some(channel) = at {
         let here = &mut self.channels[usize::from(channel)];
         let is_held = here.status & (channel_status::START | channel_status::PHASE) != 0
            && here.status & channel_status::STOP == 0;

         if is_held && here.note_key == key {
            here.status |= channel_status::STOP;
            return;
         }

         at = here.next;
      }
   }

   /// Gives a channel its volume from its track's.
   pub(super) fn set_channel_volume(&mut self, channel: usize, track: usize) {
      const SHIFT: i32 = 14;
      let track = &self.tracks[track];
      let channel = &mut self.channels[channel];
      let side = |bias: i32, volume: u8| {
         let volume = (i32::from(channel.velocity) * bias * i32::from(volume)) >> SHIFT;
         // Below 0 the engine reads a very high number.
         (volume as u32).min(u8::MAX.into()) as u8
      };
      let right = side(128 + i32::from(channel.drum_pan), track.right);
      let left = side(127 - i32::from(channel.drum_pan), track.left);
      channel.right = right;
      channel.left = left;
   }

   /// Gives a channel its frequency from its key and its track's pitch.
   pub(super) fn set_channel_pitch(&mut self, channel: usize, track: usize) {
      let track = &self.tracks[track];
      let here = &mut self.channels[channel];
      let key = (i32::from(here.key) + i32::from(track.key_added)).max(0) as u8;
      here.frequency = if channel < SAMPLE_CHANNELS {
         let sample = self.table.samples.get(here.sample());
         sample.map_or(0, |sample| sample_frequency(sample.pitch, key, track.fine_added))
      } else {
         tone_frequency(tone_number(here.kind), key, track.fine_added)
      };
   }
}

/// The slide of a tone from its voice; without one the register has a value of its own.
fn tone_sweep(pan_sweep: u8) -> u8 {
   const TIME_BITS: u8 = 0x70;
   const NO_SWEEP: u8 = 8;

   if pan_sweep & IS_PLACE != 0 || pan_sweep & TIME_BITS == 0 {
      NO_SWEEP
   } else {
      pan_sweep
   }
}

const _: () = assert!(NOISE - SQUARE_SWEEP == NOISE_NUMBER as u8);

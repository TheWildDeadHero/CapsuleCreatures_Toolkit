//! The tone channels: their envelopes in steps, and what is written to the sound chip.

use super::chip::registers::{self, ChannelRegisters};
use super::driver::Driver;
use super::notes::{NOISE_NUMBER, WAVE_NUMBER};
use super::state::{TONE_CHANNELS, channel_status, tone_change};
use super::table::Source;
use crate::compilers::audio::voices::FLAG_EVEN_PITCH;

/// Frames until the tones step twice in one.
const CLOCK_FRAMES: u8 = 14;
/// Frames between two writes of a volume that stays.
const SUSTAIN_FRAMES: u8 = 7;

/// What the wave's volume register holds for each volume.
const WAVE_VOLUMES: [u8; 16] = [0, 0, 96, 96, 96, 96, 64, 64, 64, 64, 128, 128, 128, 128, 32, 32];

/// The direction bit of an envelope: louder.
const LOUDER: u8 = 0x08;
/// The bits of an envelope's direction and speed.
const ENVELOPE_BITS: u8 = 0x0F;
/// What a silent envelope register holds.
const SILENT_ENVELOPE: u8 = 8;
/// The bit that begins a tone.
const TRIGGER: u8 = 0x80;
/// The bit that lets a tone end by its length.
const HAS_LENGTH: u8 = 0x40;
/// The bit that selects the wave's other bank, so this one can be written.
const OTHER_BANK: u8 = 0x40;
/// The bit that turns the wave on.
const WAVE_ON: u8 = 0x80;
/// The bit of a slide that goes down.
const SLIDES_DOWN: u8 = 0x08;
/// The bit of the noise that makes it shorter.
const SHORT_NOISE: u8 = 0x08;

/// Where a tone's step goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
   /// The envelope counts or moves on.
   Step,
   /// The attack is over.
   Decay,
   /// The decay is over.
   Sustain,
   /// The volume stays.
   Stay,
   /// The release is over.
   Echo,
   /// A step was done.
   Counted,
   /// The registers are written.
   Write,
   /// The tone is over.
   Off,
}

impl Driver<'_> {
   /// Silences a tone.
   pub(super) fn silence_tone(&mut self, number: usize) {
      let of = registers::CHANNELS[number];

      if number == WAVE_NUMBER {
         self.chip.write(of.first, 0);
      } else {
         self.chip.write(of.envelope, SILENT_ENVELOPE);
         self.chip.write(of.control, TRIGGER);
      }
   }

   /// A frame of every tone.
   pub(super) fn step_tones(&mut self) {
      self.tone_clock = self.tone_clock.checked_sub(1).unwrap_or(CLOCK_FRAMES);

      for number in 0..TONE_CHANNELS {
         if self.channels[Self::tone_slot(number)].is_on() {
            self.step_tone(number);
         }
      }
   }

   /// Computes where a tone's envelope goes and stays, and its sides.
   fn set_tone_goals(&mut self, number: usize) {
      const ALL: u8 = 0xFF;
      const ONLY_RIGHT: u8 = 0x0F;
      const ONLY_LEFT: u8 = 0xF0;
      const LOUDEST: u8 = 15;
      let is_mono = self.is_mono;
      let channel = &mut self.channels[Self::tone_slot(number)];
      let (right, left) = (channel.right, channel.left);
      channel.sides = match right >= left {
         _ if is_mono => ALL,
         true if right / 2 >= left => ONLY_RIGHT,
         false if left / 2 >= right => ONLY_LEFT,
         _ => ALL,
      };
      let goal = left.wrapping_add(right) / 16;
      channel.level_right = goal.min(LOUDEST);
      let sustain = u32::from(channel.level_right) * u32::from(channel.envelope[2]) + 15;
      channel.sustain_goal = (sustain >> 4) as u8;
      channel.sides &= channel.side_bits;
   }

   /// Begins a tone. Gives where it goes on, and the direction of its envelope.
   fn begin_tone(&mut self, number: usize, mut direction: u8) -> (Next, u8) {
      let slot = Self::tone_slot(number);
      let of = registers::CHANNELS[number];
      self.channels[slot].status = channel_status::ATTACK;
      self.channels[slot].changed = tone_change::PITCH | tone_change::VOLUME;
      self.set_tone_goals(number);
      let channel = self.channels[slot];
      let attack = channel.envelope[0];
      let value = match channel.source {
         Source::Value(value) => value,
         _ => 0,
      };
      let mut control = if channel.length != 0 { HAS_LENGTH } else { 0 };

      if number == WAVE_NUMBER {
         self.load_wave(slot, of);
         self.chip.write(of.first, 0);
         self.chip.write(of.length, channel.length);
         control |= TRIGGER;
      } else {
         direction = attack.wrapping_add(LOUDER);

         if number == NOISE_NUMBER {
            self.chip.write(of.length, channel.length);
            self.chip.write(of.frequency, value << 3);
         } else {
            if number == 0 {
               self.chip.write(of.first, channel.sweep);
            }

            self
               .chip
               .write(of.length, (value << 6).wrapping_add(channel.length));
         }
      }

      let channel = &mut self.channels[slot];
      channel.control = control;
      channel.level_left = attack;

      if attack != 0 {
         channel.level = 0;
         (Next::Counted, direction)
      } else {
         (Next::Decay, direction)
      }
   }

   /// Gives the chip a wave it does not have yet.
   fn load_wave(&mut self, slot: usize, of: ChannelRegisters) {
      let Source::Wave(wave) = self.channels[slot].source else {
         return;
      };

      if self.channels[slot].loaded_wave == Some(wave) {
         return;
      }

      let bytes = self.table.waves.get(wave).copied().unwrap_or_default();
      self.chip.write(of.first, OTHER_BANK);
      self.chip.write_wave(&bytes);
      self.channels[slot].loaded_wave = Some(wave);
   }

   /// A frame of a tone.
   fn step_tone(&mut self, number: usize) {
      let slot = Self::tone_slot(number);
      let of = registers::CHANNELS[number];
      let is_wave = number == WAVE_NUMBER;
      let mut clock = self.tone_clock;
      let mut direction = self.chip.written(of.envelope);
      let mut next = Next::Step;
      let status = self.channels[slot].status;

      if status & channel_status::START != 0 {
         if status & channel_status::STOP != 0 {
            next = Next::Off;
         } else {
            (next, direction) = self.begin_tone(number, direction);
         }
      } else if status & channel_status::ECHO != 0 {
         let channel = &mut self.channels[slot];
         channel.echo_length = channel.echo_length.wrapping_sub(1);
         next = if channel.echo_length as i8 <= 0 {
            Next::Off
         } else {
            Next::Write
         };
      } else if status & channel_status::STOP != 0 && status & channel_status::PHASE != 0 {
         let channel = &mut self.channels[slot];
         let release = channel.envelope[3];
         channel.status &= !channel_status::PHASE;
         channel.level_left = release;

         if release != 0 {
            channel.changed |= tone_change::VOLUME;
            direction = if is_wave { direction } else { release };
            next = Next::Counted;
         } else {
            next = Next::Echo;
         }
      }

      loop {
         if next == Next::Step && self.channels[slot].level_left == 0 {
            if is_wave {
               self.channels[slot].changed |= tone_change::VOLUME;
            }

            self.set_tone_goals(number);
         }

         let channel = &mut self.channels[slot];
         let [_, decay, sustain, _] = channel.envelope;
         let turned = |new: u8| if is_wave { direction } else { new };

         match next {
            Next::Step => next = step_envelope(channel),
            Next::Decay => {
               channel.status -= 1;
               channel.level_left = decay;

               if decay != 0 {
                  channel.changed |= tone_change::VOLUME;
                  channel.level = channel.level_right;
                  direction = turned(decay);
                  next = Next::Counted;
               } else {
                  next = Next::Sustain;
               }
            }
            Next::Sustain if sustain == 0 => {
               channel.status &= !channel_status::PHASE;
               next = Next::Echo;
            }
            Next::Sustain => {
               channel.status -= 1;
               channel.changed |= tone_change::VOLUME;
               direction = turned(LOUDER);
               next = Next::Stay;
            }
            Next::Stay => {
               channel.level = channel.sustain_goal;
               channel.level_left = SUSTAIN_FRAMES;
               next = Next::Counted;
            }
            Next::Echo => {
               let level = u32::from(channel.level_right) * u32::from(channel.echo_volume) + 255;
               channel.level = (level >> 8) as u8;

               if channel.level != 0 {
                  channel.status |= channel_status::ECHO;
                  channel.changed |= tone_change::VOLUME;
                  direction = turned(LOUDER);
                  next = Next::Write;
               } else {
                  next = Next::Off;
               }
            }
            Next::Counted => {
               channel.level_left = channel.level_left.wrapping_sub(1);

               if clock == 0 {
                  // The one frame with two steps.
                  clock = u8::MAX;
                  next = Next::Step;
               } else {
                  next = Next::Write;
               }
            }
            Next::Off => {
               channel.status = 0;
               channel.changed = 0;
               self.silence_tone(number);
               return;
            }
            Next::Write => {
               self.write_tone(number, direction);
               self.channels[slot].changed = 0;
               return;
            }
         }
      }
   }

   /// Writes what changed of a tone.
   fn write_tone(&mut self, number: usize, direction: u8) {
      let slot = Self::tone_slot(number);
      let changed = self.channels[slot].changed;

      if changed & tone_change::PITCH != 0 {
         self.write_tone_pitch(number);
      }

      if changed & tone_change::VOLUME != 0 {
         self.write_tone_volume(number, direction);
      }
   }

   fn write_tone_pitch(&mut self, number: usize) {
      const KEPT: u8 = 0xC0;
      let of = registers::CHANNELS[number];
      let accuracy = self.chip.written(registers::BIAS_HIGH);
      let channel = &mut self.channels[Self::tone_slot(number)];

      if number != NOISE_NUMBER && channel.kind & FLAG_EVEN_PITCH as u8 != 0 {
         // The chip's faster outputs want frequencies without their lowest bits.
         channel.frequency = match accuracy {
            0..0x40 => (channel.frequency + 2) & 0x7FC,
            0x40..0x80 => (channel.frequency + 1) & 0x7FE,
            _ => channel.frequency,
         };
      }

      let [low, high, ..] = channel.frequency.to_le_bytes();
      channel.control = (channel.control & KEPT).wrapping_add(high);
      let control = channel.control;
      let kept = if number == NOISE_NUMBER {
         self.chip.written(of.frequency) & SHORT_NOISE
      } else {
         0
      };
      self.chip.write(of.frequency, kept | low);
      self.chip.write(of.control, control);
   }

   fn write_tone_volume(&mut self, number: usize, direction: u8) {
      let of = registers::CHANNELS[number];
      let slot = Self::tone_slot(number);
      let channel = self.channels[slot];
      let sides = self.chip.written(registers::SIDES);
      self
         .chip
         .write(registers::SIDES, sides & !channel.side_bits | channel.sides);

      if number == WAVE_NUMBER {
         self.chip.write(
            of.envelope,
            WAVE_VOLUMES[usize::from(channel.level) % WAVE_VOLUMES.len()],
         );

         if channel.control & TRIGGER != 0 {
            self.chip.write(of.first, WAVE_ON);
            self.chip.write(of.control, channel.control);
            self.channels[slot].control &= !TRIGGER;
         }

         return;
      }

      let envelope = (direction & ENVELOPE_BITS).wrapping_add(channel.level << 4);
      self.chip.write(of.envelope, envelope);
      self.chip.write(of.control, channel.control | TRIGGER);

      if number == 0 && self.chip.written(of.first) & SLIDES_DOWN == 0 {
         self.chip.write(of.control, channel.control | TRIGGER);
      }
   }
}

/// A step of a tone's envelope, once its counter is down.
fn step_envelope(channel: &mut super::state::Channel) -> Next {
   if channel.level_left != 0 {
      return Next::Counted;
   }

   let [attack, decay, _, release] = channel.envelope;
   let (frames, after) = match channel.status & channel_status::PHASE {
      0 => {
         channel.level = channel.level.wrapping_sub(1);
         (release, (channel.level as i8 <= 0).then_some(Next::Echo))
      }
      channel_status::DECAY => {
         channel.level = channel.level.wrapping_sub(1);
         let is_down = channel.level as i8 <= channel.sustain_goal as i8;
         (decay, is_down.then_some(Next::Sustain))
      }
      channel_status::ATTACK => {
         channel.level = channel.level.wrapping_add(1);
         (
            attack,
            (channel.level >= channel.level_right).then_some(Next::Decay),
         )
      }
      _ => return Next::Stay,
   };

   after.unwrap_or_else(|| {
      channel.level_left = frames;
      Next::Counted
   })
}

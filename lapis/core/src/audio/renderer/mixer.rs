//! The mixer: one frame of every channel for samples, in 8 bits that wrap, as the engine mixes them.

use super::driver::Driver;
use super::state::{Channel, channel_status};
use super::table::SampleData;
use crate::compilers::audio::voices::{FLAG_FIXED_RATE, FLAG_REVERSE};

/// Bits of a sample's part.
pub const FRACTION_BITS: u32 = 23;
/// What a step over whole samples clears of the fraction; the two bits above stay, as in the engine.
const WHOLE_SAMPLES: u32 = 0x3F80_0000;

/// Highest level of an envelope.
const LOUDEST: u32 = 255;

/// Where a channel is in its sample while it is mixed.
#[derive(Clone, Copy, Debug)]
pub struct Cursor {
   /// The part of a sample behind the position.
   pub fraction: u32,
   /// The sample.
   pub position: i32,
   /// Samples left.
   pub count: i32,
   loop_start: i32,
   loop_length: i32,
   direction: i32,
}

impl Cursor {
   /// Where a channel is.
   pub fn of(channel: &Channel, sample: &SampleData) -> Self {
      let is_reversed = is_reversed(channel);
      let is_loop = channel.status & channel_status::LOOP != 0 && !is_reversed;
      Self {
         fraction: channel.fraction,
         position: channel.position,
         count: channel.count,
         loop_start: sample.loop_start as i32,
         loop_length: if is_loop {
            (sample.length as i32).wrapping_sub(sample.loop_start as i32)
         } else {
            0
         },
         direction: if is_reversed { -1 } else { 1 },
      }
   }

   /// The sample it is at and the change to the next.
   pub fn levels(&self, sample: &SampleData) -> (i32, i32) {
      let here = sample.level(self.position);
      (
         here,
         sample.level(self.position.wrapping_add(self.direction)) - here,
      )
   }

   /// Goes on by whole samples. False when the sample ended.
   pub fn advance(&mut self, samples: u32) -> bool {
      self.count = self.count.wrapping_sub(samples as i32);

      if self.count > 0 {
         self.position = self.position.wrapping_add(self.direction * samples as i32);
         return true;
      }

      if self.loop_length <= 0 {
         return false;
      }

      // Behind the end it goes on behind the loop's start.
      let behind = -self.count % self.loop_length;
      self.count = self.loop_length - behind;
      self.position = self.loop_start.wrapping_add(behind);
      true
   }
}

fn is_reversed(channel: &Channel) -> bool {
   channel.kind & FLAG_REVERSE as u8 != 0
}

impl Driver<'_> {
   /// Steps of a channel's sample for one of the mixer's.
   fn step_of(&self, channel: &Channel) -> u32 {
      if channel.kind & FLAG_FIXED_RATE as u8 != 0 {
         1 << FRACTION_BITS
      } else {
         self.step_per_hertz.wrapping_mul(channel.frequency)
      }
   }

   /// Mixes a frame into the ring, behind the one that is read.
   pub(super) fn mix(&mut self) {
      let segment = match self.frames_left {
         0 | 1 => 0,
         left => usize::from(self.ring_frames - (left - 1)),
      };
      let next = if self.frames_left == 2 { 0 } else { segment + 1 };
      self.begin_segment(segment * self.frame_samples, next * self.frame_samples);

      if let Some(fine) = &mut self.fine {
         fine.begin(segment, next, self.reverb);
      }

      let table = self.table;

      for index in 0..self.channel_count {
         let mut channel = self.channels[index];
         let Some(sample) = table.samples.get(channel.sample()).filter(|_| channel.is_on()) else {
            continue;
         };

         if step_envelope(&mut channel, sample, self.master_volume) {
            if is_reversed(&channel) || sample.is_compressed {
               channel.status |= channel_status::DECODER;
            }

            let step = self.step_of(&channel);

            if let Some(fine) = &mut self.fine {
               fine.add(&channel, sample, step);
            }

            self.mix_channel(&mut channel, sample, step, segment * self.frame_samples);
         }

         self.channels[index] = channel;
      }

      if let Some(fine) = &mut self.fine {
         self.chip.play_fine(fine.finish(segment));
      }

      self.segment = segment;
   }

   /// Begins a frame with the reverb of older ones, or with silence.
   fn begin_segment(&mut self, start: usize, next: usize) {
      const SHIFT: i32 = 9;
      const ROUNDED: i32 = 0x80;

      for at in 0..self.frame_samples {
         let (here, later) = (start + at, next + at);
         let old = [
            self.right[here],
            self.left[here],
            self.right[later],
            self.left[later],
         ];
         let sum: i32 = old.into_iter().map(i32::from).sum();
         let mut level = (sum * i32::from(self.reverb)) >> SHIFT;

         if level & ROUNDED != 0 {
            level += 1;
         }

         self.right[here] = level as i8;
         self.left[here] = level as i8;
      }
   }

   fn mix_channel(&mut self, channel: &mut Channel, sample: &SampleData, step: u32, start: usize) {
      let (right, left) = (i32::from(channel.level_right), i32::from(channel.level_left));
      let is_silent = right == 0 && left == 0;
      let mut cursor = Cursor::of(channel, sample);
      let (mut here, mut change) = cursor.levels(sample);

      for at in start..start + self.frame_samples {
         if !is_silent {
            let between = cursor.fraction.wrapping_mul(change as u32) as i32 >> FRACTION_BITS;
            let level = here.wrapping_add(between);
            self.right[at] = self.right[at].wrapping_add((right.wrapping_mul(level) >> 8) as i8);
            self.left[at] = self.left[at].wrapping_add((left.wrapping_mul(level) >> 8) as i8);
         }

         cursor.fraction = cursor.fraction.wrapping_add(step);
         let samples = cursor.fraction >> FRACTION_BITS;

         if samples == 0 {
            continue;
         }

         cursor.fraction &= !WHOLE_SAMPLES;

         if !cursor.advance(samples) {
            // Its position stays where the frame began.
            channel.status = 0;
            return;
         }

         (here, change) = cursor.levels(sample);
      }

      channel.fraction = cursor.fraction;
      channel.position = cursor.position;
      channel.count = cursor.count;
   }
}

/// A frame of a sample's envelope; at its start the sample is set up. False when the channel is over.
fn step_envelope(channel: &mut Channel, sample: &SampleData, master_volume: u8) -> bool {
   let [attack, decay, sustain, release] = channel.envelope.map(u32::from);
   let mut level = u32::from(channel.level);
   let mut is_rising = false;
   let mut is_down = false;
   let status = channel.status;

   if status & channel_status::START != 0 {
      let offset = channel.count as u32;

      if status & channel_status::STOP != 0 || offset >= sample.length {
         channel.status = 0;
         return false;
      }

      let left = sample.length - offset;
      channel.position = if is_reversed(channel) { left - 1 } else { offset } as i32;
      channel.count = left as i32;
      channel.fraction = 0;
      channel.status = channel_status::ATTACK | if sample.is_loop { channel_status::LOOP } else { 0 };
      level = 0;
      is_rising = true;
   } else if status & channel_status::ECHO != 0 {
      let left = channel.echo_length;
      channel.echo_length = left.wrapping_sub(1);

      if left <= 1 {
         channel.status = 0;
         return false;
      }
   } else if status & channel_status::STOP != 0 {
      level = (level * release) >> 8;
      is_down = level <= u32::from(channel.echo_volume);
   } else if status & channel_status::PHASE == channel_status::DECAY {
      level = (level * decay) >> 8;

      if level <= sustain {
         level = sustain;
         is_down = level == 0;
         channel.status -= u8::from(!is_down);
      }
   } else if status & channel_status::PHASE == channel_status::ATTACK {
      is_rising = true;
   }

   if is_rising {
      level += attack;

      if level >= LOUDEST {
         level = LOUDEST;
         channel.status -= 1;
      }
   } else if is_down {
      level = channel.echo_volume.into();

      if level == 0 {
         channel.status = 0;
         return false;
      }

      channel.status |= channel_status::ECHO;
   }

   channel.level = level as u8;
   let volume = ((u32::from(master_volume) + 1) * level) >> 4;
   channel.level_right = ((u32::from(channel.right) * volume) >> 8) as u8;
   channel.level_left = ((u32::from(channel.left) * volume) >> 8) as u8;
   true
}

//! The finer sound for listening: four times the samples, in 16 bits that do not wrap. The driver's own samples and
//! its state stay as they are without it.

use super::driver::RING_SAMPLES;
use super::mixer::{Cursor, FRACTION_BITS};
use super::state::Channel;
use super::table::SampleData;

/// Fine samples for each of the mixer's.
pub const FINENESS: usize = 4;

/// Bits of a sample's part in the fine steps.
const FINE_BITS: u32 = FRACTION_BITS + 2;
/// Bits the levels have more than a sample.
const LEVEL_BITS: u32 = 8;

/// A side's samples.
type Side = Vec<i32>;

/// The fine samples of a frame, right and left.
#[derive(Clone, Debug, Default)]
pub struct FineFrame {
   /// The right side.
   pub right: Vec<i16>,
   /// The left side.
   pub left: Vec<i16>,
}

/// The mixer of the fine sound.
pub struct FineMixer {
   right: Side,
   left: Side,
   /// The frames the reverb is made of, one for each part of the ring.
   old: Vec<FineFrame>,
}

impl FineMixer {
   /// A mixer that heard nothing yet.
   pub fn new(frame_samples: usize) -> Self {
      let samples = frame_samples * FINENESS;
      let silence = FineFrame {
         right: vec![0; samples],
         left: vec![0; samples],
      };
      Self {
         right: vec![0; samples],
         left: vec![0; samples],
         old: vec![silence; RING_SAMPLES / frame_samples],
      }
   }

   /// Begins a frame with the reverb of older ones, or with silence.
   pub fn begin(&mut self, segment: usize, next: usize, reverb: u8) {
      const SHIFT: i32 = 9;
      let (here, later) = (&self.old[segment], &self.old[next]);

      for (at, (right, left)) in self.right.iter_mut().zip(&mut self.left).enumerate() {
         let old = [here.right[at], here.left[at], later.right[at], later.left[at]];
         let sum: i32 = old.into_iter().map(i32::from).sum();
         *right = (sum * i32::from(reverb)) >> SHIFT;
         *left = *right;
      }
   }

   /// Adds a channel as it is at the start of the frame.
   pub fn add(&mut self, channel: &Channel, sample: &SampleData, step: u32) {
      const FRACTION: u32 = (1 << FRACTION_BITS) - 1;
      const FINE_FRACTION: u32 = (1 << FINE_BITS) - 1;
      let (to_right, to_left) = (i32::from(channel.level_right), i32::from(channel.level_left));
      let mut cursor = Cursor::of(channel, sample);
      let mut fraction = (channel.fraction & FRACTION) << (FINE_BITS - FRACTION_BITS);
      let (mut here, mut change) = cursor.levels(sample);

      for (right, left) in self.right.iter_mut().zip(&mut self.left) {
         let between = (i64::from(fraction) * i64::from(change)) >> (FINE_BITS - LEVEL_BITS);
         let level = ((i64::from(here) << LEVEL_BITS) + between) as i32;
         *right += (to_right * level) >> LEVEL_BITS;
         *left += (to_left * level) >> LEVEL_BITS;
         fraction = fraction.wrapping_add(step);
         let samples = fraction >> FINE_BITS;

         if samples == 0 {
            continue;
         }

         fraction &= FINE_FRACTION;

         if !cursor.advance(samples) {
            return;
         }

         (here, change) = cursor.levels(sample);
      }
   }

   /// Ends a frame and gives it.
   pub fn finish(&mut self, segment: usize) -> FineFrame {
      let within = |side: &Side| {
         let samples = side.iter();
         let range = i32::from(i16::MIN)..=i32::from(i16::MAX);
         samples
            .map(|sample| (*sample).clamp(*range.start(), *range.end()) as i16)
            .collect()
      };
      let frame = FineFrame {
         right: within(&self.right),
         left: within(&self.left),
      };
      self.old[segment] = frame.clone();
      frame
   }
}

//! Compressed samples: 64 samples in 33 bytes. A block begins with its first sample; then each half byte, the high
//! one first, is a step from the sample before.

use crate::error::Outcome;
use crate::refuse;

/// The steps a half byte can mean.
const STEPS: [i32; 16] = [0, 1, 4, 9, 16, 25, 36, 49, -64, -49, -36, -25, -16, -9, -4, -1];

/// Samples of a block.
pub const BLOCK_SAMPLES: usize = 64;

/// Bytes of a block.
pub const BLOCK_BYTES: usize = 33;

/// Samples the search looks ahead at most.
const DEEPEST: usize = 8;

/// Samples the search looks ahead at when nothing is chosen.
pub const DEFAULT_LOOKAHEAD: usize = 3;

/// The samples' levels.
const LEVELS: std::ops::RangeInclusive<i32> = -128..=127;

/// Bits and mask of half a byte.
const HALF_BITS: u32 = 4;
const HALF_MASK: u8 = 0xF;

/// The level of a sample from -1 to 1.
pub fn level_of(value: f64) -> i8 {
   const SCALE: f64 = 128.0;
   (value * SCALE)
      .floor()
      .clamp(f64::from(i8::MIN), f64::from(i8::MAX)) as i8
}

/// The steps that follow the samples best: the smallest sum of squared errors, and its first step. Without a step in
/// range there is none.
fn search(window: &[i32], previous: i32) -> (i64, Option<usize>) {
   let Some((target, rest)) = window.split_first() else {
      return (0, Some(0));
   };
   /// Larger than the errors of any window.
   const NO_ERROR: i64 = 1 << 62;
   let (mut best, mut chosen) = (NO_ERROR, None);

   for (index, step) in STEPS.iter().enumerate() {
      let level = previous + step;
      let error = i64::from(target - level).pow(2);

      if error >= best {
         continue;
      }

      let total = error + search(rest, level).0;

      if total < best && LEVELS.contains(&level) {
         (best, chosen) = (total, Some(index));
      }
   }

   (best, chosen)
}

/// Compresses levels, looking ahead at a number of samples (1 to 8). Without padding the data ends with the last
/// sample; with it the last block is whole.
pub fn encode(levels: &[i8], lookahead: usize, is_padded: bool) -> Vec<u8> {
   let depth = lookahead.clamp(1, DEEPEST);
   let mut data = Vec::new();

   for samples in levels.chunks(BLOCK_SAMPLES) {
      let mut block = [0; BLOCK_SAMPLES];
      block
         .iter_mut()
         .zip(samples)
         .for_each(|(slot, sample)| *slot = i32::from(*sample));
      let end = if is_padded { BLOCK_SAMPLES } else { samples.len() };
      let mut level = block[0];
      let mut high = 0;
      data.push(level as u8);

      for position in 1..end {
         let window = &block[position..(position + depth).min(BLOCK_SAMPLES)];
         let step = search(window, level).1.unwrap_or_default();
         level += STEPS[step];

         // An odd sample is a byte's low half: it completes the byte.
         if position % 2 == 1 {
            data.push(high | step as u8);
         } else {
            high = (step as u8) << HALF_BITS;
         }
      }
   }

   data
}

/// The byte a sample is in, and whether it is the high half.
fn place_of(sample: usize) -> (usize, usize) {
   let (block, inside) = (sample / BLOCK_SAMPLES, sample % BLOCK_SAMPLES);
   let byte = if inside == 0 { 0 } else { 1 + inside / 2 };
   (block * BLOCK_BYTES + byte, inside)
}

/// The levels of a number of samples.
pub fn decode(data: &[u8], count: usize) -> Outcome<Vec<i8>> {
   let mut levels = Vec::with_capacity(count.min(data.len() * 2));
   let mut level: i8 = 0;

   for sample in 0..count {
      let (at, inside) = place_of(sample);
      let Some(byte) = data.get(at).copied() else {
         refuse!("DPCM data ends before sample {sample}");
      };
      level = match inside {
         0 => byte as i8,
         _ => {
            let half = if inside % 2 == 0 {
               byte >> HALF_BITS
            } else {
               byte & HALF_MASK
            };
            level.wrapping_add(STEPS[usize::from(half)] as i8)
         }
      };
      levels.push(level);
   }

   Ok(levels)
}

/// Bytes the playback of a sample can read: whole blocks up to the sample after the last.
pub fn bytes_needed(length: u64) -> u64 {
   (length / BLOCK_SAMPLES as u64 + 1) * BLOCK_BYTES as u64
}

/// Every level compressed data holds. What a cut block lacks counts as zeros.
pub fn unpacked(data: &[u8]) -> Vec<i8> {
   let blocks = data.len().div_ceil(BLOCK_BYTES);
   let mut whole = data.to_vec();
   whole.resize(blocks * BLOCK_BYTES, 0);
   decode(&whole, blocks * BLOCK_SAMPLES).unwrap_or_default()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn slow_waves_come_back_nearly_the_same() {
      let wave: Vec<i8> = (0..150)
         .map(|at| (f64::from(at) / 9.0).sin() * 90.0)
         .map(|v| v as i8)
         .collect();
      let data = encode(&wave, 3, true);
      assert_eq!(data.len(), 3 * BLOCK_BYTES);
      let back = decode(&data, wave.len()).unwrap();
      assert!(
         wave
            .iter()
            .zip(&back)
            .all(|(a, b)| (i32::from(*a) - i32::from(*b)).abs() < 12)
      );
      assert_eq!(encode(&wave[..4], 1, false).len(), 3);
      assert!(decode(&data[..40], 100).is_err());
   }
}

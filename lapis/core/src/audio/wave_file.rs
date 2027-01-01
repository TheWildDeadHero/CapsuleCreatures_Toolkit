//! WAV files of renders: 16 bits, stereo.

use std::path::Path;

use crate::error::{Outcome, StudioError, system_message};
use crate::refuse;

/// Left and right.
pub const SIDES: usize = 2;

/// Bytes of a header.
const HEADER_BYTES: usize = 44;
/// Bytes of a chunk's name and length.
const CHUNK_HEAD: usize = 8;
/// Bytes of a sample.
const SAMPLE_BYTES: usize = 2;
/// Where the chunks begin.
const FIRST_CHUNK: usize = 12;

/// Sound: samples of its sides in turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wave {
   /// Samples a second.
   pub rate: u32,
   /// Sides.
   pub sides: usize,
   /// The samples.
   pub samples: Vec<i16>,
}

impl Wave {
   /// Samples of one side.
   pub fn frames(&self) -> usize {
      self.samples.len() / self.sides.max(1)
   }

   /// How long it is.
   pub fn seconds(&self) -> f64 {
      if self.rate == 0 {
         return 0.0;
      }

      self.frames() as f64 / f64::from(self.rate)
   }

   /// The lowest and the highest sample of so many equal parts.
   pub fn peaks(&self, parts: usize) -> Vec<(i16, i16)> {
      let frames = self.frames();

      if frames == 0 {
         return Vec::new();
      }

      (0..parts)
         .map(|part| {
            let first = part * frames / parts;
            let end = ((part + 1) * frames / parts).max(first + 1);
            let samples = &self.samples[first * self.sides..(end * self.sides).min(self.samples.len())];
            let lowest = samples.iter().min().copied().unwrap_or_default();
            (lowest, samples.iter().max().copied().unwrap_or_default())
         })
         .collect()
   }
}

/// The head of a stereo file with so many bytes of samples.
pub fn header(rate: u32, sample_bytes: u32) -> [u8; HEADER_BYTES] {
   const FORMAT_BYTES: u32 = 16;
   const PCM: u16 = 1;
   let frame_bytes = (SIDES * SAMPLE_BYTES) as u16;
   let mut head = Vec::with_capacity(HEADER_BYTES);
   head.extend(b"RIFF");
   head.extend((sample_bytes + (HEADER_BYTES - CHUNK_HEAD) as u32).to_le_bytes());
   head.extend(b"WAVEfmt ");
   head.extend(FORMAT_BYTES.to_le_bytes());
   head.extend(PCM.to_le_bytes());
   head.extend((SIDES as u16).to_le_bytes());
   head.extend(rate.to_le_bytes());
   head.extend((rate * u32::from(frame_bytes)).to_le_bytes());
   head.extend(frame_bytes.to_le_bytes());
   head.extend((i16::BITS as u16).to_le_bytes());
   head.extend(b"data");
   head.extend(sample_bytes.to_le_bytes());
   let mut whole = [0; HEADER_BYTES];
   whole.copy_from_slice(&head);
   whole
}

/// Reads the WAV file of a render.
pub fn read(path: &Path) -> Outcome<Wave> {
   const SIDES_AT: usize = 22;
   const RATE_AT: usize = 24;
   const BITS_AT: usize = 34;
   let file = std::fs::read(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;

   if file.len() < HEADER_BYTES || !file.starts_with(b"RIFF") || &file[8..FIRST_CHUNK] != b"WAVE" {
      refuse!("{}: not a WAV file", path.display());
   }

   let short = |at: usize| u16::from_le_bytes([file[at], file[at + 1]]);
   let long = |at: usize| u32::from_le_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]);
   let bits = short(BITS_AT);

   if u32::from(bits) != i16::BITS {
      refuse!("{}: {bits}-bit samples (16 expected)", path.display());
   }

   let mut at = FIRST_CHUNK;
   let mut data: &[u8] = &[];

   while at + CHUNK_HEAD <= file.len() {
      let size = long(at + CHUNK_HEAD / 2) as usize;

      if &file[at..at + CHUNK_HEAD / 2] == b"data" {
         let start = at + CHUNK_HEAD;
         data = &file[start..start.saturating_add(size).min(file.len())];
         break;
      }

      at = at.saturating_add(CHUNK_HEAD + size + size % 2);
   }

   Ok(Wave {
      rate: long(RATE_AT),
      sides: short(SIDES_AT).into(),
      samples: data
         .as_chunks::<SAMPLE_BYTES>()
         .0
         .iter()
         .map(|sample| i16::from_le_bytes(*sample))
         .collect(),
   })
}

/// Writes stereo samples as a WAV file.
pub fn write(path: &Path, rate: u32, samples: &[i16]) -> Outcome<()> {
   let mut file = header(rate, (samples.len() * SAMPLE_BYTES) as u32).to_vec();
   file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
   std::fs::write(path, file).map_err(|problem| StudioError::new(system_message(&problem, path)))
}

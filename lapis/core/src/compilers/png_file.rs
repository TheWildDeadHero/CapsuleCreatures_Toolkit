//! Reads and writes the PNG files the tools use. Pixels are read exactly as stored (no color management), and palette
//! images can be read as their indices, which image libraries do not offer.

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use super::pixel_image::{IndexedImage, OPAQUE, PixelImage, RGBA_BYTES};
use crate::error::{Outcome, StudioError};
use crate::refuse;

/// Color type: gray.
const GRAY: u8 = 0;

/// Color type: red, green and blue.
const RGB: u8 = 2;

/// Color type: palette indices.
const PALETTE: u8 = 3;

/// Color type: gray and alpha.
const GRAY_ALPHA: u8 = 4;

/// Color type: red, green, blue and alpha.
const RGBA: u8 = 6;

/// Row filter: none.
const FILTER_NONE: u8 = 0;

/// Row filter: difference to the pixel on the left.
const FILTER_LEFT: u8 = 1;

/// Row filter: difference to the pixel above.
const FILTER_UP: u8 = 2;

/// Row filter: difference to the average of both.
const FILTER_AVERAGE: u8 = 3;

/// Row filter: difference to the closest neighbour.
const FILTER_PAETH: u8 = 4;

/// Bits of a full sample.
const BITS_PER_BYTE: usize = 8;

/// Sample depth that is not supported.
const WIDE_DEPTH: usize = 16;

/// Highest value of a full sample.
const CHANNEL_MAX: usize = 255;

/// Bytes of a palette entry.
const RGB_BYTES: usize = 3;

/// Bytes of a chunk's length, a chunk's type and a chunk's checksum, each.
const WORD: usize = 4;

/// Bytes of a chunk's length and type.
const CHUNK_HEADER: usize = WORD + WORD;

/// Bytes of the header chunk's body.
const HEADER_BYTES: usize = 13;

/// Bytes of a sample in the chunk naming the transparent color.
const KEY_SAMPLE_BYTES: usize = 2;

/// First bytes of every PNG file.
const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// A PNG file's parts, its pixel rows unfiltered.
struct Contents {
   w: usize,
   h: usize,
   depth: usize,
   color: u8,
   channels: usize,
   palette: Vec<u8>,
   transparency: Vec<u8>,
   rows: Vec<u8>,
   row_bytes: usize,
}

/// The chunks of a file that matter.
#[derive(Default)]
struct Chunks {
   header: Vec<u8>,
   palette: Option<Vec<u8>>,
   transparency: Vec<u8>,
   packed: Vec<u8>,
}

// -- reading ---------------------------------------------------------------------------------------------------------

/// Reads a PNG file as RGBA pixels.
pub fn read(path: &Path) -> Outcome<PixelImage> {
   let png = read_contents(path, false)?;
   let mut image = PixelImage::new(png.w, png.h);

   for (i, target) in image.rgba.as_chunks_mut::<RGBA_BYTES>().0.iter_mut().enumerate() {
      target.copy_from_slice(&png.pixel(i % png.w, i / png.w, path)?);
   }

   Ok(image)
}

/// Reads a palette PNG as its indices: no color is matched, so imported graphics stay exact.
pub fn read_indices(path: &Path) -> Outcome<IndexedImage> {
   let png = read_contents(path, true)?;
   let indices = (0..png.w * png.h)
      .map(|i| png.sample(i % png.w, i / png.w, 0) as u8)
      .collect();
   Ok(IndexedImage {
      w: png.w,
      h: png.h,
      indices,
   })
}

fn word_at(bytes: &[u8], at: usize) -> Option<usize> {
   let word = bytes.get(at..at + WORD)?.try_into().ok()?;
   Some(u32::from_be_bytes(word) as usize)
}

fn read_chunks(path: &Path) -> Outcome<Chunks> {
   let shown = path.display();
   let file = fs::read(path).map_err(|e| match e.kind() {
      ErrorKind::NotFound => StudioError::new(format!("{shown}: No such file or directory")),
      _ => StudioError::new(format!("{shown}: {e}")),
   })?;

   if !file.starts_with(&SIGNATURE) {
      refuse!("{shown}: not a PNG file");
   }

   let mut chunks = Chunks::default();
   let mut rest = &file[SIGNATURE.len()..];

   // Each chunk is a length, a type, a body and a checksum (which is not checked).
   while let Some(length) = word_at(rest, 0).filter(|_| rest.len() >= CHUNK_HEADER) {
      let kind = &rest[WORD..CHUNK_HEADER];
      let Some(body) = rest.get(CHUNK_HEADER..CHUNK_HEADER + length) else {
         refuse!("{shown}: image data is truncated");
      };

      match kind {
         b"IHDR" => chunks.header = body.to_vec(),
         b"PLTE" => chunks.palette = Some(body.to_vec()),
         b"tRNS" => chunks.transparency = body.to_vec(),
         b"IDAT" => chunks.packed.extend_from_slice(body),
         b"IEND" => break,
         _ => {}
      }

      rest = rest.get(CHUNK_HEADER + length + WORD..).unwrap_or_default();
   }

   Ok(chunks)
}

/// Reads a file's parts; for its indices, it must be a palette image.
fn read_contents(path: &Path, wants_indices: bool) -> Outcome<Contents> {
   let shown = path.display();
   let chunks = read_chunks(path)?;
   let header = &chunks.header;
   let (Some(w), Some(h), HEADER_BYTES) = (word_at(header, 0), word_at(header, WORD), header.len()) else {
      refuse!("{shown}: missing IHDR");
   };
   let [depth, color, _, _, interlace] = header[CHUNK_HEADER..] else {
      refuse!("{shown}: missing IHDR");
   };
   let depth = usize::from(depth);

   if wants_indices && (color != PALETTE || chunks.palette.is_none()) {
      refuse!("{shown}: an indexed sheet needs a palette PNG (color type {PALETTE})");
   }

   if interlace != 0 {
      refuse!("{shown}: interlaced PNGs are not supported; save without interlacing");
   }

   let channels = match color {
      GRAY | PALETTE => 1,
      GRAY_ALPHA => 2,
      RGB => 3,
      RGBA => 4,
      _ => refuse!("{shown}: unknown PNG color type {color}"),
   };

   if wants_indices && !matches!(depth, 1 | 2 | 4 | BITS_PER_BYTE) {
      refuse!("{shown}: unsupported bit depth {depth} for a palette PNG");
   }

   if depth == WIDE_DEPTH {
      refuse!("{shown}: 16-bit PNGs are not supported; save as 8-bit");
   }

   if depth != BITS_PER_BYTE && !(matches!(color, GRAY | PALETTE) && matches!(depth, 1 | 2 | 4)) {
      refuse!("{shown}: unsupported bit depth {depth} for color type {color}");
   }

   if color == PALETTE && chunks.palette.is_none() {
      refuse!("{shown}: palette image without a palette");
   }

   let row_bytes = (w * channels * depth).div_ceil(BITS_PER_BYTE);
   let rows = unfilter(
      &chunks.packed,
      row_bytes,
      h,
      (channels * depth / BITS_PER_BYTE).max(1),
      path,
   )?;
   let palette = chunks.palette.unwrap_or_default();
   Ok(Contents {
      w,
      h,
      depth,
      color,
      channels,
      palette,
      transparency: chunks.transparency,
      rows,
      row_bytes,
   })
}

/// Unpacks the rows and undoes the filter each was stored with.
fn unfilter(packed: &[u8], row_bytes: usize, h: usize, pixel_bytes: usize, path: &Path) -> Outcome<Vec<u8>> {
   let mut data = ZlibDecoder::new(packed);
   let mut rows: Vec<u8> = Vec::new();
   let mut above = vec![0; row_bytes];

   for _ in 0..h {
      let mut stored = vec![0; row_bytes + 1];
      data.read_exact(&mut stored).map_err(|e| match e.kind() {
         ErrorKind::UnexpectedEof => StudioError::new("image data is truncated"),
         _ => StudioError::new(format!("{}: damaged image data ({e})", path.display())),
      })?;
      let filter = stored.remove(0);

      for i in 0..row_bytes {
         let before = i.checked_sub(pixel_bytes);
         let left = before.map_or(0, |at| stored[at]);
         let up_left = before.map_or(0, |at| above[at]);
         let up = above[i];
         let guess = match filter {
            FILTER_NONE => 0,
            FILTER_LEFT => left,
            FILTER_UP => up,
            FILTER_AVERAGE => ((u16::from(left) + u16::from(up)) >> 1) as u8,
            FILTER_PAETH => paeth(left, up, up_left),
            _ => refuse!("unknown PNG filter {filter}"),
         };
         stored[i] = stored[i].wrapping_add(guess);
      }

      rows.extend_from_slice(&stored);
      above = stored;
   }

   Ok(rows)
}

/// The neighbour closest to left + up - up_left; ties go to the left one, then the upper one.
fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
   let guess = i16::from(left) + i16::from(up) - i16::from(up_left);
   let away = |neighbour: &u8| (guess - i16::from(*neighbour)).abs();
   [left, up, up_left].into_iter().min_by_key(away).unwrap_or(left)
}

impl Contents {
   /// One stored sample of a pixel; small depths are packed, high bits first.
   fn sample(&self, x: usize, y: usize, channel: usize) -> usize {
      let row = y * self.row_bytes;

      if self.depth == BITS_PER_BYTE {
         return self.rows[row + x * self.channels + channel].into();
      }

      let per_byte = BITS_PER_BYTE / self.depth;
      let shift = BITS_PER_BYTE - self.depth * (x % per_byte + 1);
      usize::from(self.rows[row + x / per_byte] >> shift) & self.highest_sample()
   }

   fn highest_sample(&self) -> usize {
      (1 << self.depth) - 1
   }

   fn pixel(&self, x: usize, y: usize, path: &Path) -> Outcome<[u8; RGBA_BYTES]> {
      let first = self.sample(x, y, 0);

      match self.color {
         PALETTE => {
            let Some(&[r, g, b]) = self
               .palette
               .get(first * RGB_BYTES..)
               .and_then(<[u8]>::first_chunk)
            else {
               refuse!("{}: palette index {first} out of range", path.display());
            };
            Ok([r, g, b, self.transparency.get(first).copied().unwrap_or(OPAQUE)])
         }
         GRAY => {
            let level = (first * CHANNEL_MAX / self.highest_sample()) as u8;
            Ok([level, level, level, self.key_alpha(&[first])])
         }
         GRAY_ALPHA => Ok([first as u8, first as u8, first as u8, self.sample(x, y, 1) as u8]),
         _ => {
            let samples: Vec<usize> = (0..self.channels)
               .map(|channel| self.sample(x, y, channel))
               .collect();
            let alpha = samples
               .get(RGB_BYTES)
               .map_or_else(|| self.key_alpha(&samples), |&alpha| alpha as u8);
            Ok([samples[0] as u8, samples[1] as u8, samples[2] as u8, alpha])
         }
      }
   }

   /// Gray and RGB images name one transparent color (16-bit samples).
   fn key_alpha(&self, samples: &[usize]) -> u8 {
      let key = self
         .transparency
         .as_chunks::<KEY_SAMPLE_BYTES>()
         .0
         .iter()
         .map(|k| usize::from(u16::from_be_bytes([k[0], k[1]])));
      let is_key = self.transparency.len() >= samples.len() * KEY_SAMPLE_BYTES
         && samples.iter().copied().eq(key.take(samples.len()));
      if is_key { 0 } else { OPAQUE }
   }
}

// -- writing ---------------------------------------------------------------------------------------------------------

/// Writes an RGBA image as a PNG file. The same pixels always give the same bytes.
pub fn write(path: &Path, image: &PixelImage) -> Outcome<()> {
   encode(image)
      .and_then(|bytes| fs::write(path, bytes))
      .map_err(|e| StudioError::new(format!("{}: {e}", path.display())))
}

/// An RGBA image as the bytes of a PNG file.
pub fn encode(image: &PixelImage) -> std::io::Result<Vec<u8>> {
   let mut header = Vec::with_capacity(HEADER_BYTES);
   header.extend_from_slice(&(image.w as u32).to_be_bytes());
   header.extend_from_slice(&(image.h as u32).to_be_bytes());
   // Depth, color type, then the only compression, filter method and interlacing used.
   header.extend_from_slice(&[BITS_PER_BYTE as u8, RGBA, 0, 0, 0]);

   let mut packed = ZlibEncoder::new(Vec::new(), Compression::best());

   for row in image.rgba.chunks_exact((image.w * RGBA_BYTES).max(1)) {
      packed.write_all(&[FILTER_NONE])?;
      packed.write_all(row)?;
   }

   let mut file = SIGNATURE.to_vec();
   write_chunk(&mut file, b"IHDR", &header);
   write_chunk(&mut file, b"IDAT", &packed.finish()?);
   write_chunk(&mut file, b"IEND", &[]);
   Ok(file)
}

fn write_chunk(file: &mut Vec<u8>, kind: &[u8; WORD], body: &[u8]) {
   let mut checksum = flate2::Crc::new();
   checksum.update(kind);
   checksum.update(body);
   file.extend_from_slice(&(body.len() as u32).to_be_bytes());
   file.extend_from_slice(kind);
   file.extend_from_slice(body);
   file.extend_from_slice(&checksum.sum().to_be_bytes());
}

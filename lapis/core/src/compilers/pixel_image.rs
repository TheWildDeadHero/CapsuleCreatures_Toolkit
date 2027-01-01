//! Images in memory.

use super::colors::{CHANNELS, Color5, Rgb};
use super::tile::{TILE_SIZE, Tile};

/// Bytes per pixel of a [`PixelImage`].
pub const RGBA_BYTES: usize = 4;

/// Alpha of a pixel that hides what is behind it.
pub const OPAQUE: u8 = 255;

/// Alpha from which a pixel counts as opaque.
const OPAQUE_FROM: u8 = 128;

/// Offset of alpha in a pixel.
const ALPHA: usize = CHANNELS;

/// An image of 8-bit RGBA pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PixelImage {
   /// Width, pixels.
   pub w: usize,
   /// Height, pixels.
   pub h: usize,
   /// Four bytes per pixel, rows first.
   pub rgba: Vec<u8>,
}

impl PixelImage {
   /// A see-through image.
   pub fn new(w: usize, h: usize) -> Self {
      Self {
         w,
         h,
         rgba: vec![0; w * h * RGBA_BYTES],
      }
   }

   /// The 5-bit color of every pixel, rows first; nothing where the image is transparent.
   pub fn colors(&self) -> impl Iterator<Item = Option<Color5>> + '_ {
      self
         .rgba
         .as_chunks::<RGBA_BYTES>()
         .0
         .iter()
         .map(|pixel| (pixel[ALPHA] >= OPAQUE_FROM).then(|| Color5::from_rgb([pixel[0], pixel[1], pixel[2]])))
   }

   /// A pixel's color, whatever its alpha; nothing outside the image.
   pub fn rgb_at(&self, x: usize, y: usize) -> Option<Rgb> {
      if x >= self.w || y >= self.h {
         return None;
      }

      let at = (y * self.w + x) * RGBA_BYTES;
      self.rgba.get(at..at + CHANNELS)?.try_into().ok()
   }

   /// Sets a pixel to an opaque color.
   pub fn set(&mut self, x: usize, y: usize, rgb: Rgb) {
      let at = (y * self.w + x) * RGBA_BYTES;
      self.rgba[at..at + CHANNELS].copy_from_slice(&rgb);
      self.rgba[at + ALPHA] = OPAQUE;
   }

   /// Fills the image with an opaque color.
   pub fn fill(&mut self, rgb: Rgb) {
      for pixel in self.rgba.as_chunks_mut::<RGBA_BYTES>().0 {
         pixel[..CHANNELS].copy_from_slice(&rgb);
         pixel[ALPHA] = OPAQUE;
      }
   }

   /// Mixes a color into a rectangle: alpha / 255 of the color, the rest of the pixel.
   pub fn blend(&mut self, x: usize, y: usize, w: usize, h: usize, rgb: Rgb, alpha: u8) {
      let (full, alpha) = (u32::from(OPAQUE), u32::from(alpha));

      for row in y..(y + h).min(self.h) {
         let start = (row * self.w + x) * RGBA_BYTES;
         let end = (row * self.w + (x + w).min(self.w)) * RGBA_BYTES;

         for pixel in self.rgba[start..end].as_chunks_mut::<RGBA_BYTES>().0 {
            for (channel, tint) in pixel.iter_mut().zip(rgb) {
               *channel = ((u32::from(*channel) * (full - alpha) + u32::from(tint) * alpha) / full) as u8;
            }
         }
      }
   }

   /// The picture with every pixel as a square of some pixels.
   pub fn enlarged(&self, factor: usize) -> Self {
      let mut image = Self::new(self.w * factor, self.h * factor);
      let size = image.w;

      for (at, pixel) in image.rgba.as_chunks_mut::<RGBA_BYTES>().0.iter_mut().enumerate() {
         let from = (at / size / factor * self.w + at % size / factor) * RGBA_BYTES;
         pixel.copy_from_slice(&self.rgba[from..from + RGBA_BYTES]);
      }

      image
   }

   /// Makes every pixel opaque.
   pub fn make_opaque(&mut self) {
      self
         .rgba
         .as_chunks_mut::<RGBA_BYTES>()
         .0
         .iter_mut()
         .for_each(|pixel| pixel[ALPHA] = OPAQUE);
   }

   /// Copies an image into this one; it must fit.
   pub fn place(&mut self, image: &Self, x: usize, y: usize) {
      let row_bytes = image.w * RGBA_BYTES;

      for (row, pixels) in image.rgba.chunks_exact(row_bytes.max(1)).enumerate() {
         let at = ((y + row) * self.w + x) * RGBA_BYTES;
         self.rgba[at..at + row_bytes].copy_from_slice(pixels);
      }
   }

   /// Makes every pixel of one color transparent.
   pub fn key_out(&mut self, key: Rgb) {
      for pixel in self
         .rgba
         .as_chunks_mut::<RGBA_BYTES>()
         .0
         .iter_mut()
         .filter(|pixel| pixel[..CHANNELS] == key)
      {
         pixel[ALPHA] = 0;
      }
   }
}

/// An image of palette indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedImage {
   /// Width, pixels.
   pub w: usize,
   /// Height, pixels.
   pub h: usize,
   /// One byte per pixel, rows first (0 is transparent).
   pub indices: Vec<u8>,
}

impl IndexedImage {
   /// An empty image.
   pub fn new(w: usize, h: usize) -> Self {
      Self {
         w,
         h,
         indices: vec![0; w * h],
      }
   }

   /// The tile at a column and a row of tiles.
   pub fn tile(&self, column: usize, row: usize) -> Tile {
      let corner = row * TILE_SIZE * self.w + column * TILE_SIZE;
      Tile(std::array::from_fn(|i| {
         self.indices[corner + i / TILE_SIZE * self.w + i % TILE_SIZE]
      }))
   }

   /// Its tiles in reading order.
   pub fn tiles(&self) -> Vec<Tile> {
      let rows = 0..self.h / TILE_SIZE;
      rows
         .flat_map(|row| (0..self.w / TILE_SIZE).map(move |column| self.tile(column, row)))
         .collect()
   }

   /// A part of the image, which must lie inside it.
   pub fn part(&self, x: usize, y: usize, w: usize, h: usize) -> Self {
      let indices = (y..y + h)
         .flat_map(|row| self.indices[row * self.w + x..][..w].iter().copied())
         .collect();
      Self { w, h, indices }
   }
}

//! Prepares pictures for sprites: transparent colors, scaling and centering.

use crate::compilers::PixelImage;
use crate::compilers::colors::Rgb;
use crate::compilers::pixel_image::RGBA_BYTES;

/// How a picture of another size is fitted into a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
   /// Centered, as it is.
   #[default]
   Center,
   /// Scaled without new colors.
   Nearest,
   /// Scaled with mixed colors.
   Smooth,
}

impl Fit {
   /// Every way, with the word that names it.
   pub const WORDS: [(&str, Self); 3] = [
      ("center", Self::Center),
      ("nearest", Self::Nearest),
      ("smooth", Self::Smooth),
   ];

   /// The way a word names.
   pub fn of(word: &str) -> Option<Self> {
      Self::WORDS
         .iter()
         .find(|(own, _)| *own == word)
         .map(|(_, fit)| *fit)
   }
}

/// What becomes transparent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transparency {
   /// What is transparent already.
   #[default]
   Alpha,
   /// The top-left pixel's color.
   Corner,
   /// A color.
   Color(Rgb),
}

type Pixel = [u8; RGBA_BYTES];

fn pixel(image: &PixelImage, x: usize, y: usize) -> Pixel {
   image.rgba.as_chunks::<RGBA_BYTES>().0[y * image.w + x]
}

fn pixels_of(w: usize, h: usize, pixel_at: impl Fn(usize, usize) -> Pixel) -> PixelImage {
   let rgba = (0..h)
      .flat_map(|y| (0..w).map(move |x| (x, y)))
      .flat_map(|(x, y)| pixel_at(x, y))
      .collect();
   PixelImage { w, h, rgba }
}

/// A picture turned over across, down, or both.
pub fn turned(image: &PixelImage, across: bool, down: bool) -> PixelImage {
   let turn = |at: usize, size: usize, is_turned: bool| if is_turned { size - 1 - at } else { at };
   pixels_of(image.w, image.h, |x, y| {
      pixel(image, turn(x, image.w, across), turn(y, image.h, down))
   })
}

/// The picture with left and right swapped.
pub fn mirror(image: &PixelImage) -> PixelImage {
   turned(image, true, false)
}

/// The picture in the middle of another size; what does not fit is cut.
pub fn center(image: &PixelImage, w: usize, h: usize) -> PixelImage {
   let margin = |outer: usize, inner: usize| (outer as i64 - inner as i64).div_euclid(2);
   let (left, top) = (margin(w, image.w), margin(h, image.h));
   pixels_of(w, h, |x, y| {
      let from = |at: usize, margin: i64, size: usize| {
         usize::try_from(at as i64 - margin).ok().filter(|&at| at < size)
      };

      match (from(x, left, image.w), from(y, top, image.h)) {
         (Some(x), Some(y)) => pixel(image, x, y),
         _ => Pixel::default(),
      }
   })
}

/// The largest size with the picture's proportions that fits.
fn fitting_size(image: &PixelImage, w: usize, h: usize) -> (usize, usize) {
   if image.w * h > image.h * w {
      (w, ((image.h * w + image.w / 2) / image.w).max(1))
   } else {
      (((image.w * h + image.h / 2) / image.h.max(1)).max(1), h)
   }
}

fn scale_nearest(image: &PixelImage, w: usize, h: usize) -> PixelImage {
   pixels_of(w, h, |x, y| pixel(image, x * image.w / w, y * image.h / h))
}

/// The picture with every pixel as a square of some pixels.
pub fn enlarge(image: &PixelImage, times: usize) -> PixelImage {
   scale_nearest(image, image.w * times, image.h * times)
}

fn scale_smooth(image: &PixelImage, w: usize, h: usize) -> PixelImage {
   if w >= image.w && h >= image.h {
      return scale_nearest(image, w, h);
   }

   // Each new pixel is the mean of the ones it covers, weighted by their opacity.
   let covered = |at: usize, from: usize, to: usize| {
      let first = at * from / to;
      first..((at + 1) * from / to).max(first + 1)
   };
   pixels_of(w, h, |x, y| {
      let (mut sums, mut opacity, mut count) = ([0usize; 3], 0, 0);

      for from_y in covered(y, image.h, h) {
         for from_x in covered(x, image.w, w) {
            let [colors @ .., alpha] = pixel(image, from_x, from_y).map(usize::from);
            opacity += alpha;
            count += 1;
            sums
               .iter_mut()
               .zip(colors)
               .for_each(|(sum, channel)| *sum += channel * alpha);
         }
      }

      if opacity == 0 {
         return Pixel::default();
      }

      let [r, g, b] = sums.map(|sum| ((sum + opacity / 2) / opacity) as u8);
      [r, g, b, ((opacity + count / 2) / count) as u8]
   })
}

/// The picture in another size.
pub fn fit(image: &PixelImage, w: usize, h: usize, way: Fit) -> PixelImage {
   if (image.w, image.h) == (w, h) {
      return image.clone();
   }

   if way == Fit::Center || image.w == 0 || image.h == 0 {
      return center(image, w, h);
   }

   let (new_w, new_h) = fitting_size(image, w, h);
   let scaled = match way {
      Fit::Nearest => scale_nearest(image, new_w, new_h),
      _ => scale_smooth(image, new_w, new_h),
   };
   center(&scaled, w, h)
}

/// The top-left pixel's color.
pub fn corner_color(image: &PixelImage) -> Option<Rgb> {
   image.rgba.first_chunk().copied()
}

/// A picture ready for a frame: its transparent color taken out, then fitted.
pub fn prepare(image: &PixelImage, w: usize, h: usize, way: Fit, transparency: Transparency) -> PixelImage {
   let key = match transparency {
      Transparency::Alpha => None,
      Transparency::Corner => corner_color(image),
      Transparency::Color(color) => Some(color),
   };
   let mut keyed = image.clone();

   if let Some(color) = key {
      keyed.key_out(color);
   }

   fit(&keyed, w, h, way)
}

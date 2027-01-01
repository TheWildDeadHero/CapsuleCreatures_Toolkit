//! Chooses palettes for images and maps images onto them, as the engine's compiler does.

use std::collections::HashMap;

use indexmap::IndexMap;

use super::colors::{CHANNELS, Color5};
use super::pixel_image::{IndexedImage, PixelImage};

/// Colors of a 4bpp palette besides the transparent entry 0.
pub const MAX_COLORS: usize = 15;

/// A color with the number of pixels that have it.
type Weighted = (Color5, i64);

/// A palette for some images: their exact colors in order of first use when few enough, otherwise a median-cut
/// reduction weighted by pixel count.
pub fn make_palette<'a>(images: impl IntoIterator<Item = &'a PixelImage>) -> Vec<Color5> {
   let mut counts: IndexMap<Color5, i64> = IndexMap::new();

   for color in images.into_iter().flat_map(PixelImage::colors).flatten() {
      *counts.entry(color).or_default() += 1;
   }

   if counts.is_empty() {
      return vec![Color5::default()];
   }

   if counts.len() <= MAX_COLORS {
      counts.into_keys().collect()
   } else {
      median_cut(counts.into_iter().collect())
   }
}

/// Maps an image onto a palette: index 0 where it is transparent, else the closest entry.
pub fn index_image(image: &PixelImage, palette: &[Color5]) -> IndexedImage {
   let mut known = HashMap::new();
   let mut index_of = |color: Color5| *known.entry(color).or_insert_with(|| nearest(color, palette));
   let indices = image
      .colors()
      .map(|color| color.map_or(0, &mut index_of))
      .collect();
   IndexedImage {
      w: image.w,
      h: image.h,
      indices,
   }
}

/// The palette entry (from 1) closest to a color; ties go to the lower entry.
fn nearest(color: Color5, palette: &[Color5]) -> u8 {
   let best = (0..palette.len()).min_by_key(|&i| color.distance(palette[i]));
   best.map_or(0, |i| i as u8 + 1)
}

fn pixels_in(colors: &[Weighted]) -> i64 {
   colors.iter().map(|(_, count)| count).sum()
}

fn median_cut(colors: Vec<Weighted>) -> Vec<Color5> {
   let mut boxes = vec![colors];

   while boxes.len() < MAX_COLORS {
      // The box whose widest channel, weighted by pixel count, is largest is split.
      let mut best = None;
      let mut best_score = 0;

      for (i, colors) in boxes.iter().enumerate().filter(|(_, colors)| colors.len() > 1) {
         for axis in 0..CHANNELS {
            let channel = colors.iter().map(|(color, _)| i64::from(color.0[axis]));
            let width = channel.clone().max().unwrap_or(0) - channel.min().unwrap_or(0);
            let score = width * pixels_in(colors);

            if score > best_score {
               best_score = score;
               best = Some((i, axis));
            }
         }
      }

      let Some((i, axis)) = best else {
         break;
      };
      let rest = split(&mut boxes[i], axis);
      boxes.insert(i + 1, rest);
   }

   boxes.iter().map(|colors| average(colors)).collect()
}

/// Cuts a box along a channel where half its pixels have been passed, and gives the part cut off.
fn split(colors: &mut Vec<Weighted>, axis: usize) -> Vec<Weighted> {
   colors.sort_by_key(|(color, _)| (color.0[axis], *color));
   let total = pixels_in(colors);
   let mut passed = 0;
   let mut cut = 1;

   for (i, (_, count)) in colors[..colors.len() - 1].iter().enumerate() {
      passed += count;
      cut = i + 1;

      if passed + passed >= total {
         break;
      }
   }

   colors.split_off(cut)
}

/// The weighted average color of a box, rounded to the nearest.
fn average(colors: &[Weighted]) -> Color5 {
   let total = pixels_in(colors);

   Color5(std::array::from_fn(|axis| {
      let sum: i64 = colors
         .iter()
         .map(|(color, count)| i64::from(color.0[axis]) * count)
         .sum();
      ((sum + (total >> 1)) / total) as u8
   }))
}

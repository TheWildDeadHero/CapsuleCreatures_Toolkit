//! Every target of an animation beside each other, playing at the console's speed.

use crate::compilers::PixelImage;
use crate::compilers::tileset::{Palette, TileAnimation};
use crate::studio::canvas::{Draw, Rect};
use crate::worlds::tile_animations;

/// Screen pixels per pixel.
const ZOOM: f64 = 2.0;

/// Pixels between targets.
const GAP: usize = 4;

/// Targets per row.
const PER_ROW: usize = 8;

/// Behind a target.
const BACKGROUND: [u8; 3] = [40, 40, 48];

/// Processor cycles per second, and per display frame.
const CLOCK: u64 = 16_777_216;
const FRAME_CYCLES: u64 = 280_896;

/// Milliseconds per second.
const MILLISECONDS: u64 = 1000;

/// The view's state.
#[derive(Default)]
pub struct TargetView {
   picture: PixelImage,
   /// Grows with every picture drawn again.
   revision: u64,
   is_playing: bool,
   /// The time the playback started at.
   start: Option<u64>,
   /// The display frame shown.
   time: i64,
   text: String,
}

impl TargetView {
   /// Whether the frames run.
   pub fn is_playing(&self) -> bool {
      self.is_playing
   }

   /// Starts or stops the frames.
   pub fn play(&mut self, is_playing: bool) {
      self.is_playing = is_playing;
      self.start = None;
   }

   /// Shows the first display frame again.
   pub fn rewind(&mut self) {
      self.time = 0;
      self.start = None;
   }

   /// Follows the time. Tells whether another display frame shows.
   pub fn tick(&mut self, now: u64) -> bool {
      if !self.is_playing {
         return false;
      }

      let elapsed = now.saturating_sub(*self.start.get_or_insert(now));
      let time = (elapsed * CLOCK / (FRAME_CYCLES * MILLISECONDS)) as i64;
      let is_new = time != self.time;
      self.time = time;
      is_new
   }

   /// Draws the display frame of an animation; nothing without one.
   pub fn show(&mut self, animation: Option<(&TileAnimation, Palette)>) {
      self.revision += 1;
      let Some((animation, colors)) = animation else {
         self.picture = PixelImage::default();
         self.text.clear();
         return;
      };
      let frames = tile_animations::frames_at(animation, self.time);
      let pictures: Vec<PixelImage> = frames
         .iter()
         .map(|&frame| tile_animations::frame_picture(animation, frame, &colors))
         .collect();
      let shown: Vec<String> = frames.iter().map(usize::to_string).collect();
      self.text = format!("display frame {}: frames {}", self.time, shown.join(" "));
      let (w, h) = pictures.first().map_or((0, 0), |picture| (picture.w, picture.h));
      let columns = pictures.len().clamp(1, PER_ROW);
      let rows = pictures.len().div_ceil(columns);
      self.picture = PixelImage::new(columns * (w + GAP) + GAP, rows * (h + GAP) + GAP);

      for (at, picture) in pictures.iter().enumerate() {
         let (x, y) = (GAP + at % columns * (w + GAP), GAP + at / columns * (h + GAP));
         let mut target = PixelImage::new(w, h);
         target.fill(BACKGROUND);

         for (px, py) in (0..h).flat_map(|py| (0..w).map(move |px| (px, py))) {
            if let Some(color) = picture.rgb_at(px, py) {
               target.set(px, py, color);
            }
         }

         self.picture.place(&target, x, y);
      }
   }

   /// The display frame, and what each target shows on it.
   pub fn text(&self) -> &str {
      &self.text
   }

   /// Its size.
   pub fn size(&self) -> (f64, f64) {
      (self.picture.w as f64 * ZOOM, self.picture.h as f64 * ZOOM)
   }

   /// Gives its picture.
   pub fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&self.picture, self.revision);
   }

   /// What it shows.
   pub fn draw(&self) -> Vec<Draw> {
      let (w, h) = self.size();
      let source = Rect::new(0.0, 0.0, self.picture.w as f64, self.picture.h as f64);
      vec![Draw::picture(Rect::new(0.0, 0.0, w, h), source, 1.0)]
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn runs_at_the_console_speed() {
      const SECOND: u64 = 1000;
      let mut view = TargetView::default();
      assert!(!view.tick(SECOND));
      view.play(true);
      assert!(!view.tick(SECOND));
      assert!(view.tick(SECOND + SECOND));
      assert_eq!(view.time, 59);
   }
}

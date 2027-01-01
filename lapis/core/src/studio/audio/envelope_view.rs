//! How loud a voice is in each frame of a note.

use super::drawing::{
   BACKGROUND, Damage, INK, LOOP, OPAQUE, TEXT_INSET, THICK, dashed, middle_text, track_paint,
};
use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};

/// Height of the picture, pixels.
const HEIGHT: f64 = 120.0;

/// Space above and below the curve, pixels.
const SPACE: f64 = 2.0;

/// The text's distance from the bottom, pixels.
const TEXT_HEIGHT: f64 = 16.0;

/// The picture.
#[derive(Default)]
pub struct EnvelopeView {
   levels: Vec<i64>,
   full: i64,
   /// The frames the note is held.
   held: i64,
   width: f64,
   damage: Damage,
}

impl EnvelopeView {
   /// Shows a curve; an empty one for a voice without an envelope.
   pub fn show(&mut self, levels: Vec<i64>, full: i64, held: i64) {
      if (&levels, full, held) != (&self.levels, self.full, self.held) {
         self.levels = levels;
         self.full = full;
         self.held = held;
         self.damage.add(Rect::new(0.0, 0.0, self.width, HEIGHT));
      }
   }

   /// The curve's place from the top at a part of a frame.
   fn y_at(&self, frame: f64) -> f64 {
      let last = self.levels.len() - 1;
      let before = (frame.max(0.0) as usize).min(last);
      let after = (before + 1).min(last);
      let share = (frame - before as f64).clamp(0.0, 1.0);
      let level = self.levels[before] as f64 * (1.0 - share) + self.levels[after] as f64 * share;
      (HEIGHT - SPACE) - level * (HEIGHT - SPACE - SPACE) / self.full.max(1) as f64
   }
}

impl Canvas for EnvelopeView {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.width = view_width.max(1.0);
      (self.width, HEIGHT)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let mut out = vec![Draw::fill(region, BACKGROUND)];

      if self.levels.is_empty() {
         out.push(middle_text(self.width, HEIGHT, "This voice has no envelope"));
         return out;
      }

      let count = self.levels.len() as i64;
      let frame_width = (self.width - 1.0) / count.max(self.held + 1) as f64;
      out.extend(dashed(self.held as f64 * frame_width, HEIGHT, 1.0, LOOP));
      let paint = track_paint(0, OPAQUE);
      let end = ((count - 1) as f64 * frame_width).ceil() as usize;

      // Lines go along the axes only: the curve is an upright piece for each pixel.
      for x in 0..=end {
         let (left, right) = (
            self.y_at(x as f64 / frame_width),
            self.y_at((x + 1) as f64 / frame_width),
         );
         let (top, bottom) = (left.min(right), left.max(right));
         let piece = Rect::new(x as f64, top - THICK / 2.0, 1.0, bottom - top + THICK);
         out.push(Draw::fill(piece, paint));
      }

      let text = format!("{count} frames, note held {}, full {}", self.held, self.full);
      out.push(Draw::text(TEXT_INSET, HEIGHT - TEXT_HEIGHT, text, INK));
      out
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}

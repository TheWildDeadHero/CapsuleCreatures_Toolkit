//! A wave form, with where it loops and where the playing is.

use super::drawing::{
   BACKGROUND, Damage, GRID, LOOP, OPAQUE, dashed, middle_text, playhead, playhead_place, track_paint,
};
use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};

/// Height of the picture, pixels.
const HEIGHT: f64 = 150.0;

/// The highest level of 8 bits.
pub const PEAK_8: i32 = 127;

/// The highest level of 16 bits.
pub const PEAK_16: i32 = 32_767;

/// The picture.
pub struct WaveView {
   levels: Vec<i32>,
   peak: i32,
   loop_start: Option<usize>,
   /// The playhead's part of the whole, from 0 to 1.
   playhead: Option<f64>,
   empty_text: String,
   width: f64,
   damage: Damage,
}

impl WaveView {
   /// A picture that says something while it is empty.
   pub fn new(empty_text: &str) -> Self {
      Self {
         levels: Vec::new(),
         peak: PEAK_8,
         loop_start: None,
         playhead: None,
         empty_text: empty_text.to_string(),
         width: 0.0,
         damage: Damage::default(),
      }
   }

   fn redraw(&mut self) {
      self.damage.add(Rect::new(0.0, 0.0, self.width, HEIGHT));
   }

   /// Shows levels.
   pub fn show(&mut self, levels: Vec<i32>, peak: i32, loop_start: Option<usize>) {
      self.levels = levels;
      self.peak = peak;
      self.loop_start = loop_start;
      self.playhead = None;
      self.redraw();
   }

   /// Shows a text instead of levels.
   pub fn tell(&mut self, text: &str) {
      self.levels.clear();
      self.empty_text = text.to_string();
      self.redraw();
   }

   /// Shows where the playing is: a part of the whole.
   pub fn play_at(&mut self, part: Option<f64>) {
      for part in [self.playhead, part].into_iter().flatten() {
         self.damage.add(playhead_place(part * self.width, HEIGHT));
      }

      self.playhead = part;
   }

   /// The level's place from the top.
   fn y_of(&self, level: i32) -> f64 {
      let middle = (HEIGHT / 2.0).floor();
      middle - (f64::from(level) * (middle - 1.0) / f64::from(self.peak)).floor()
   }
}

impl Canvas for WaveView {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.width = view_width.max(1.0).floor();
      (self.width, HEIGHT)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let middle = Rect::new(0.0, self.y_of(0), self.width, 0.0);
      let mut out = vec![Draw::fill(region, BACKGROUND), Draw::line(middle, GRID)];

      if self.levels.is_empty() {
         out.push(middle_text(self.width, HEIGHT, &self.empty_text));
         return out;
      }

      let (count, width) = (self.levels.len(), self.width as usize);
      let paint = track_paint(0, OPAQUE);
      let first = region.x.max(0.0) as usize;
      let last = (region.right().ceil().max(0.0) as usize).min(width);

      for x in first..last {
         let start = x * count / width;
         let end = ((x + 1) * count / width).max(start + 1).min(count);
         let part = &self.levels[start..end];

         if let (Some(highest), Some(lowest)) = (part.iter().max(), part.iter().min()) {
            let (top, bottom) = (self.y_of(*highest), self.y_of(*lowest));
            out.push(Draw::line(Rect::new(x as f64, top, 0.0, bottom - top), paint));
         }
      }

      if let Some(start) = self.loop_start {
         let x = start as f64 * self.width / count as f64;
         out.extend(dashed(x, HEIGHT, 1.0, LOOP));
      }

      out.extend(self.playhead.map(|part| playhead(part * self.width, HEIGHT)));
      out
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}

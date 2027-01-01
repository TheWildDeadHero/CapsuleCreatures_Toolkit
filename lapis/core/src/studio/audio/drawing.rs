//! What the pictures of the Audio page share: their colors, lines, zoom, and what has to be drawn again.

use crate::studio::canvas::{Draw, Paint, Rect};
use crate::studio::form::{Element, Input, Kind};

/// Behind every picture.
pub const BACKGROUND: Paint = Paint::of(28, 30, 36, OPAQUE);

/// Lines that only divide.
pub const GRID: Paint = Paint::of(58, 62, 72, OPAQUE);

/// Texts and the lines that count.
pub const INK: Paint = Paint::of(200, 204, 212, OPAQUE);

/// Where the playing is.
pub const PLAYHEAD: Paint = Paint::of(255, 255, 255, OPAQUE);

/// Where something loops, and where a note ends.
pub const LOOP: Paint = Paint::of(255, 180, 60, OPAQUE);

/// Nothing behind a color shows.
pub const OPAQUE: u8 = u8::MAX;

/// The opacity of what is silent.
pub const SILENT: u8 = 60;

/// Width of a playhead and of other thick lines, in pixels.
pub const THICK: f64 = 2.0;

/// Space between an edge and a text, in pixels.
pub const TEXT_INSET: f64 = 2.0;

/// Pixels of a dash, and from one to the next.
const DASH: f64 = 4.0;
const DASH_STEP: f64 = 7.0;

/// Half the width of a small letter, about, in pixels: texts in the middle are placed with it.
const HALF_LETTER: f64 = 3.0;

/// Half the height of a small text, in pixels.
const HALF_LINE: f64 = 7.0;

/// The colors of tracks, by their numbers.
const TRACKS: [[u8; 3]; 16] = [
   [90, 170, 255],
   [255, 150, 70],
   [120, 210, 120],
   [230, 110, 200],
   [240, 220, 90],
   [120, 220, 220],
   [200, 140, 255],
   [255, 110, 110],
   [170, 190, 120],
   [150, 150, 255],
   [255, 190, 160],
   [140, 255, 180],
   [210, 170, 120],
   [180, 120, 160],
   [120, 160, 200],
   [220, 220, 220],
];

/// The parts of a track's color.
pub fn track_rgb(track: usize) -> [u8; 3] {
   TRACKS[track % TRACKS.len()]
}

/// A track's color.
pub fn track_paint(track: usize, opacity: u8) -> Paint {
   let [r, g, b] = track_rgb(track);
   Paint::of(r, g, b, opacity)
}

/// A color so many percent as dark as another: 200 is half as bright.
pub fn darker([r, g, b]: [u8; 3], percent: u32) -> Paint {
   const SAME: u32 = 100;
   let dark = |part: u8| u8::try_from(u32::from(part) * SAME / percent.max(SAME)).unwrap_or(part);
   Paint::of(dark(r), dark(g), dark(b), OPAQUE)
}

/// A line from the top to the bottom.
pub fn upright(x: f64, height: f64, paint: Paint) -> Draw {
   Draw::line(Rect::new(x.floor(), 0.0, 0.0, height), paint)
}

/// A thick line from the top to the bottom.
pub fn playhead(x: f64, height: f64) -> Draw {
   Draw::fill(playhead_place(x, height), PLAYHEAD)
}

/// Where a playhead is drawn.
pub fn playhead_place(x: f64, height: f64) -> Rect {
   Rect::new(x.floor() - 1.0, 0.0, THICK, height)
}

/// A line in dashes from the top to the bottom.
pub fn dashed(x: f64, height: f64, width: f64, paint: Paint) -> Vec<Draw> {
   let count = (height / DASH_STEP).ceil().max(0.0) as usize;
   let dash = |at: usize| {
      let y = at as f64 * DASH_STEP;
      Draw::fill(
         Rect::new(x.floor(), y, width, DASH.min(height - y).max(0.0)),
         paint,
      )
   };
   (0..count).map(dash).collect()
}

/// A text about in the middle of a picture.
pub fn middle_text(width: f64, height: f64, text: &str) -> Draw {
   let x = width / 2.0 - text.chars().count() as f64 * HALF_LETTER;
   Draw::text(x.max(TEXT_INSET), height / 2.0 - HALF_LINE, text, INK)
}

/// The part of a picture to draw again.
#[derive(Clone, Copy, Debug, Default)]
pub struct Damage(Option<Rect>);

impl Damage {
   /// Adds a part.
   pub fn add(&mut self, part: Rect) {
      self.0 = Some(self.0.map_or(part, |known| known.joined(part)));
   }

   /// Takes what came together.
   pub fn take(&mut self) -> Option<Rect> {
      self.0.take()
   }
}

/// How large the time is drawn: 1 as usual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
   step: i64,
   factor: f64,
}

/// The zoom doubles every so many steps.
const STEPS_PER_DOUBLE: f64 = 4.0;

/// The steps of the slider.
const STEPS: (i64, i64) = (-12, 16);

impl Default for Zoom {
   fn default() -> Self {
      Self { step: 0, factor: 1.0 }
   }
}

impl Zoom {
   fn factor_of(step: i64) -> f64 {
      (step as f64 / STEPS_PER_DOUBLE).exp2()
   }

   /// The factor.
   pub fn factor(self) -> f64 {
      self.factor
   }

   /// Uses a factor, as near to it as the slider goes.
   pub fn fit(&mut self, factor: f64) {
      self.factor = factor.clamp(Self::factor_of(STEPS.0), Self::factor_of(STEPS.1));
      self.step = (self.factor.log2() * STEPS_PER_DOUBLE).round() as i64;
   }

   /// Goes some steps in (above 0) or out.
   pub fn go(&mut self, steps: i64) {
      self.fit(self.factor * Self::factor_of(steps));
   }

   /// The slider.
   pub fn form(self, id: &str) -> Element {
      let mut slider = Element::number(id, "Zoom", self.step, STEPS.0, STEPS.1);
      slider.kind = Kind::Slider;
      slider
   }

   /// Takes the slider's new place. Tells whether it is another one.
   pub fn set(&mut self, input: &Input) -> bool {
      let Some(step) = input.number().filter(|step| *step != self.step) else {
         return false;
      };
      self.fit(Self::factor_of(step));
      true
   }
}

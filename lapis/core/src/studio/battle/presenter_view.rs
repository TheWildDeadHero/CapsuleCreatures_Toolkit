//! A presenter's motion on the battle's screen, as the engine plays it.

use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};

/// Canvas pixels per pixel of the screen.
const ZOOM: f64 = 2.0;

/// Edge of the box that stands for a battler, screen pixels.
const BATTLER_BOX: i64 = 64;

/// Half the length of the lines that mark a stand.
const STAND_MARK: i64 = 4;

/// Where a battler's number stands in its box.
const LABEL_AT: (i64, i64) = (2, 2);

/// Where the caption stands, from the lower left corner, and its height.
const CAPTION_AT: (i64, i64) = (4, 14);
const TEXT_HEIGHT: f64 = 10.0;

/// Milliseconds one frame shows.
const FRAME_TIME: u64 = 17;

const SCREEN: Paint = Paint(0xFF30_384A);
const BATTLER: Paint = Paint(0xFF80_90B0);
const STAND: Paint = Paint(0xFFF0_D060);
const TEXT: Paint = Paint(0xFFE0_E8F0);
/// The presenter: red, green, blue.
const PRESENTER: [u8; 3] = [0xE0, 0x70, 0x50];

/// A frame of the motion.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
   /// The sprite's left and top edge, its width and its height.
   pub at: (i64, i64, i64, i64),
   /// How much of the sprite shows.
   pub weight: i64,
   /// What the picture says below.
   pub caption: String,
}

/// The places on the screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
   /// The screen's width and height.
   pub screen: (i64, i64),
   /// The middle of each battler.
   pub battlers: Vec<(i64, i64)>,
   /// Where each side's presenters stand.
   pub stands: Vec<(i64, i64)>,
   /// The weight of a sprite that shows whole.
   pub most_weight: i64,
}

/// The screen with the motion.
#[derive(Default)]
pub struct PresenterView {
   stage: Stage,
   frames: Vec<Frame>,
   current: usize,
   /// The time the playback started at, once it is known.
   start: Option<u64>,
   is_playing: bool,
   damaged: bool,
}

impl PresenterView {
   /// Shows a stage and the first frame of a motion.
   pub fn show(&mut self, stage: Stage, frames: Vec<Frame>) {
      if stage == self.stage && frames == self.frames {
         return;
      }

      self.stage = stage;
      self.frames = frames;
      self.stop();
      self.current = 0;
      self.damaged = true;
   }

   /// Plays the motion from its start.
   pub fn play(&mut self) {
      self.current = 0;
      self.start = None;
      self.is_playing = !self.frames.is_empty();
      self.damaged = true;
   }

   /// Stops at the frame shown.
   pub fn stop(&mut self) {
      self.is_playing = false;
   }

   /// Whether it plays.
   pub fn is_playing(&self) -> bool {
      self.is_playing
   }

   /// The frame shown.
   pub fn frame(&self) -> Option<&Frame> {
      self.frames.get(self.current)
   }

   /// Follows the time.
   pub fn tick(&mut self, now: u64) {
      if !self.is_playing {
         return;
      }

      let start = *self.start.get_or_insert(now);
      let frame = (now.saturating_sub(start) / FRAME_TIME) as usize;
      let last = self.frames.len().saturating_sub(1);
      self.damaged |= frame.min(last) != self.current;
      self.current = frame.min(last);
      self.is_playing = frame <= last;
   }
}

fn scaled(x: i64, y: i64, w: i64, h: i64) -> Rect {
   Rect::new(x as f64 * ZOOM, y as f64 * ZOOM, w as f64 * ZOOM, h as f64 * ZOOM)
}

fn text(x: i64, y: i64, text: &str) -> Draw {
   let at = scaled(x, y, 0, 0);
   Draw::sized_text(at.x, at.y, TEXT_HEIGHT * ZOOM, text, TEXT)
}

impl Canvas for PresenterView {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      let (width, height) = self.stage.screen;
      (width as f64 * ZOOM, height as f64 * ZOOM)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, _region: Rect) -> Vec<Draw> {
      let (width, height) = self.stage.screen;
      let mut out = vec![Draw::fill(scaled(0, 0, width, height), SCREEN)];

      for (at, (x, y)) in self.stage.battlers.iter().enumerate() {
         let (left, top) = (x - BATTLER_BOX / 2, y - BATTLER_BOX / 2);
         out.push(Draw::dashes(scaled(left, top, BATTLER_BOX, BATTLER_BOX), BATTLER));
         out.push(text(left + LABEL_AT.0, top + LABEL_AT.1, &at.to_string()));
      }

      for (x, y) in &self.stage.stands {
         let length = STAND_MARK + STAND_MARK;
         out.push(Draw::line(scaled(x - STAND_MARK, *y, length, 0), STAND));
         out.push(Draw::line(scaled(*x, y - STAND_MARK, 0, length), STAND));
      }

      if let Some(frame) = self.frame() {
         let (x, y, w, h) = frame.at;
         let most = self.stage.most_weight.max(1);
         let opacity = i64::from(u8::MAX) * frame.weight.clamp(0, most) / most;
         let [red, green, blue] = PRESENTER;
         let paint = Paint::of(red, green, blue, opacity as u8);
         out.push(Draw::fill(scaled(x, y, w, h), paint));
         out.push(text(CAPTION_AT.0, height - CAPTION_AT.1, &frame.caption));
      }

      out
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn take_damage(&mut self) -> Option<Rect> {
      let (width, height) = self.stage.screen;
      std::mem::take(&mut self.damaged).then(|| scaled(0, 0, width, height))
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn plays_each_frame_once_and_stops_at_the_last() {
      let mut view = PresenterView::default();
      let frame = |x: i64| Frame {
         at: (x, 0, 8, 8),
         ..Frame::default()
      };
      view.show(Stage::default(), vec![frame(0), frame(1), frame(2)]);
      view.play();
      view.tick(100);
      assert_eq!(view.frame(), Some(&frame(0)));
      view.tick(100 + FRAME_TIME);
      assert_eq!(view.frame(), Some(&frame(1)));
      view.tick(100 + 10 * FRAME_TIME);
      assert_eq!(view.frame(), Some(&frame(2)));
      assert!(!view.is_playing());
   }
}

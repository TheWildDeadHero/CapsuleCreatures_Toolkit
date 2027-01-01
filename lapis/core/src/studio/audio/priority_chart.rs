//! Which of two sounds has each channel over time: a color for each sound, darker for its later tracks, with the
//! second one's start and the channels that were taken.

use super::channel_lanes::{LANE_HEIGHT, LANE_NAMES, frames_in, lane};
use super::drawing::{BACKGROUND, Damage, INK, OPAQUE, THICK, Zoom, darker, dashed, middle_text, track_rgb};
use crate::audio::priority::{Holder, Priority, Steal};
use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};

/// Pixels of a frame without zoom.
const FRAME_WIDTH: f64 = 3.0;

/// How much darker each track is than the one before, in percent, and how dark the first is.
const SHADE_STEP: u32 = 18;
const SHADE_START: u32 = 100;

/// Height of the picture before there is something to see, pixels.
const EMPTY_HEIGHT: f64 = 60.0;

/// The mark of a channel that was taken, and its width in pixels.
const TAKEN: Paint = Paint::of(255, 60, 60, OPAQUE);
const TAKEN_WIDTH: f64 = 4.0;

/// The picture.
#[derive(Default)]
pub struct PriorityChart {
   channels: Vec<i64>,
   owners: Vec<Vec<Option<Holder>>>,
   steals: Vec<Steal>,
   delay: i64,
   zoom: Zoom,
   fits_view: bool,
   width: f64,
   damage: Damage,
}

impl PriorityChart {
   /// Shows what came of two sounds, as wide as the view.
   pub fn show(&mut self, outcome: &Priority) {
      self.channels.clone_from(&outcome.channels);
      self.owners.clone_from(&outcome.owners);
      self.steals.clone_from(&outcome.steals);
      self.delay = outcome.delay;
      self.fits_view = true;
      self.redraw();
   }

   /// Its zoom.
   pub fn zoom(&self) -> Zoom {
      self.zoom
   }

   /// Its zoom, to change; call [`Self::redraw`] then.
   pub fn zoom_mut(&mut self) -> &mut Zoom {
      &mut self.zoom
   }

   /// Draws everything again.
   pub fn redraw(&mut self) {
      self.damage.add(Rect::new(0.0, 0.0, self.width, self.height()));
   }

   fn frame_width(&self) -> f64 {
      FRAME_WIDTH * self.zoom.factor()
   }

   fn x_of(&self, frame: i64) -> f64 {
      LANE_NAMES + frame as f64 * self.frame_width()
   }

   fn height(&self) -> f64 {
      if self.channels.is_empty() {
         EMPTY_HEIGHT
      } else {
         self.channels.len() as f64 * LANE_HEIGHT
      }
   }
}

impl Canvas for PriorityChart {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      let count = self.owners.len();

      if std::mem::take(&mut self.fits_view) && count > 0 {
         self
            .zoom
            .fit((view_width - LANE_NAMES) / (count as f64 * FRAME_WIDTH));
      }

      self.width = (self.x_of(count as i64).floor() + 1.0).max(view_width);
      (self.width, self.height())
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let mut out = vec![Draw::fill(region, BACKGROUND)];

      if self.owners.is_empty() {
         out.push(middle_text(self.width, self.height(), "Preview two sounds"));
         return out;
      }

      for (at, channel) in self.channels.iter().enumerate() {
         out.extend(lane(at, *channel, self.width));
      }

      let width = self.frame_width().max(1.0);

      for at in frames_in(region, self.frame_width(), self.owners.len()) {
         for (row, owner) in self.owners[at].iter().enumerate() {
            let Some((sound, track)) = owner else {
               continue;
            };
            let shade = SHADE_START + SHADE_STEP * u32::try_from(*track).unwrap_or_default();
            let y = row as f64 * LANE_HEIGHT + 1.0;
            out.push(Draw::fill(
               Rect::new(self.x_of(at as i64), y, width, LANE_HEIGHT - 2.0),
               darker(track_rgb(*sound), shade),
            ));
         }
      }

      out.extend(dashed(self.x_of(self.delay), self.height(), THICK, INK));

      for steal in &self.steals {
         let row = self.channels.iter().position(|channel| *channel == steal.channel);
         let y = row.unwrap_or_default() as f64 * LANE_HEIGHT;
         let x = self.x_of(steal.frame as i64).floor() - TAKEN_WIDTH / 2.0;
         let place = Rect::new(x, y, TAKEN_WIDTH, LANE_HEIGHT - 1.0);
         out.push(Draw::frame(place, TAKEN));
         out.push(Draw::frame(place.grown(1.0), TAKEN));
      }

      out
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn zoom(&mut self, step: i32) {
      self.zoom.go(step.into());
      self.redraw();
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}

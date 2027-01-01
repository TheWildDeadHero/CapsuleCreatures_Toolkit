//! The channels of a render over time: a lane each, in the color of the track that has it and as high as it is loud.

use std::rc::Rc;

use super::drawing::{
   BACKGROUND, Damage, GRID, INK, OPAQUE, TEXT_INSET, Zoom, middle_text, playhead, playhead_place,
   track_paint,
};
use crate::audio::envelopes::{SAMPLE_FULL, TONE_FULL};
use crate::audio::renderer::state::SAMPLE_CHANNELS;
use crate::audio::state_timeline::StateTimeline;
use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};

/// Height of a lane, pixels.
pub const LANE_HEIGHT: f64 = 16.0;

/// Width of the lanes' names, pixels.
pub const LANE_NAMES: f64 = 52.0;

/// Pixels of a frame without zoom.
const FRAME_WIDTH: f64 = 2.0;

/// Height of the picture without lanes, pixels.
const EMPTY_HEIGHT: f64 = 60.0;

/// The tracks of other players.
const OTHERS: Paint = Paint::of(150, 150, 150, OPAQUE);

/// A lane's name and the line below it.
pub fn lane(at: usize, channel: i64, width: f64) -> [Draw; 2] {
   let y = at as f64 * LANE_HEIGHT;
   let line = Rect::new(LANE_NAMES, y + LANE_HEIGHT - 1.0, width - LANE_NAMES, 0.0);
   [
      Draw::text(TEXT_INSET, y + 1.0, format!("ch {channel}"), INK),
      Draw::line(line, GRID),
   ]
}

/// The frames to draw in a part of a picture, as far apart as its pixels.
pub fn frames_in(region: Rect, frame_width: f64, count: usize) -> impl Iterator<Item = usize> {
   let first = ((region.x - LANE_NAMES) / frame_width).floor().max(0.0) as usize;
   let last = ((region.right() - LANE_NAMES) / frame_width).ceil().max(0.0) as usize;
   let step = (1.0 / frame_width).floor().max(1.0) as usize;
   (first - first % step..count.min(last.saturating_add(1))).step_by(step)
}

/// The picture.
#[derive(Default)]
pub struct ChannelLanes {
   timeline: Option<Rc<StateTimeline>>,
   /// The player whose tracks have their colors.
   player: usize,
   marked: Option<usize>,
   zoom: Zoom,
   width: f64,
   picked: Option<usize>,
   damage: Damage,
}

impl ChannelLanes {
   /// Shows the state of a render.
   pub fn show(&mut self, timeline: Option<Rc<StateTimeline>>, player: usize) {
      self.timeline = timeline;
      self.player = player;
      self.marked = None;
      self.redraw();
   }

   /// Marks a frame by its place.
   pub fn mark(&mut self, frame: Option<usize>) {
      if frame == self.marked {
         return;
      }

      for frame in [self.marked, frame].into_iter().flatten() {
         self.damage.add(playhead_place(self.x_of(frame), self.height()));
      }

      self.marked = frame;
   }

   /// The place of the frame that was clicked, once.
   pub fn take_picked(&mut self) -> Option<usize> {
      self.picked.take()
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

   fn x_of(&self, frame: usize) -> f64 {
      LANE_NAMES + frame as f64 * self.frame_width()
   }

   fn frame_count(&self) -> usize {
      self.timeline.as_ref().map_or(0, |timeline| timeline.frames.len())
   }

   fn height(&self) -> f64 {
      let first = self
         .timeline
         .as_ref()
         .and_then(|timeline| timeline.frames.first());
      first.map_or(EMPTY_HEIGHT, |frame| {
         frame.channels.len().max(1) as f64 * LANE_HEIGHT
      })
   }
}

impl Canvas for ChannelLanes {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.width = (self.x_of(self.frame_count()).floor() + 1.0).max(view_width);
      (self.width, self.height())
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let mut out = vec![Draw::fill(region, BACKGROUND)];
      let timeline = self.timeline.as_ref();
      let Some((timeline, first)) = timeline.and_then(|timeline| Some((timeline, timeline.frames.first()?)))
      else {
         let text = "Render to see the player state over time";
         out.push(middle_text(self.width, self.height(), text));
         return out;
      };

      for (at, channel) in first.channels.iter().enumerate() {
         out.extend(lane(at, channel.index, self.width));
      }

      let width = self.frame_width().max(1.0);

      for at in frames_in(region, self.frame_width(), timeline.frames.len()) {
         for (row, channel) in timeline.frames[at].channels.iter().enumerate() {
            if !channel.is_sounding() {
               continue;
            }

            let is_sample = usize::try_from(channel.index).is_ok_and(|index| index < SAMPLE_CHANNELS);
            let full = if is_sample { SAMPLE_FULL } else { TONE_FULL };
            let share = channel.level.clamp(0, full) as f64 / full as f64;
            let height = ((LANE_HEIGHT - 2.0) * share).floor().max(1.0);
            let paint = match timeline.owner(channel) {
               Some((player, track)) if player == self.player => track_paint(track, OPAQUE),
               _ => OTHERS,
            };
            let bottom = (row + 1) as f64 * LANE_HEIGHT - 1.0;
            out.push(Draw::fill(
               Rect::new(self.x_of(at), bottom - height, width, height),
               paint,
            ));
         }
      }

      out.extend(self.marked.map(|frame| playhead(self.x_of(frame), self.height())));
      out
   }

   fn pointer(&mut self, event: Pointer) {
      if let Pointer::Press(_, x, _) = event
         && x >= LANE_NAMES
      {
         let frame = ((x - LANE_NAMES) / self.frame_width()) as usize;
         self.picked = Some(frame).filter(|frame| *frame < self.frame_count());
      }
   }

   fn zoom(&mut self, step: i32) {
      self.zoom.go(step.into());
      self.redraw();
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}

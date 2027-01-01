//! The picture of a run of an animation script: a lane per kind of command, frames from left to right.

use super::desk::Desk;
use super::picture_view::Over;
use crate::animation::script_player::{LANES, ScriptRun, TimelineEvent, Visual};
use crate::compilers::colors::Rgb;
use crate::studio::canvas::Paint;

/// Its canvas.
pub const TIMELINE: &str = "timeline";

/// Sizes, in pixels.
const LABEL_WIDTH: i64 = 72;
const FRAME_WIDTH: i64 = 6;
const ROW_HEIGHT: i64 = 14;
const RULER_HEIGHT: i64 = 16;

/// Frames between two numbers of the ruler.
const RULER_STEP: usize = 10;

const PAPER: Rgb = [250; 3];
const INK: Paint = Paint(0xFF20_2020);
const LINE: Paint = Paint(0xFFC0_C0C0);
const CURSOR: Paint = Paint(0xFFDC_0000);
const ERROR: Paint = Paint(0xFFC0_3030);

/// How much a bar is mixed with white.
const BAR_LIGHT: u32 = 2;

/// Lanes whose commands are bars, not marks.
const BAR_LANES: [&str; 2] = ["sprites", "tasks"];

fn lane_color(lane: &str) -> Paint {
   Paint(match lane {
      "sprites" => 0xFF40_80E0,
      "tasks" => 0xFF30_A860,
      "sound" => 0xFFC8_7820,
      "bg" => 0xFF90_50C0,
      "game" => 0xFFC8_3838,
      _ => 0xFF6E_6E6E,
   })
}

/// A color mixed with white, for a bar text is on.
fn lighter(paint: Paint) -> Paint {
   let mixed = |shift: u32| {
      let channel = paint.0 >> shift & 0xFF;
      (channel + (0xFF - channel) / BAR_LIGHT) << shift
   };
   Paint(0xFF00_0000 | mixed(16) | mixed(8) | mixed(0))
}

fn frame_x(frame: i64) -> i64 {
   LABEL_WIDTH + frame * FRAME_WIDTH
}

/// The run's rows and what stands in them.
#[derive(Default)]
pub struct Timeline {
   frames: usize,
   rows: usize,
   over: Vec<Over>,
}

impl Timeline {
   /// Lays a run out: visuals that live at the same time get rows of their own.
   pub fn new(run: &ScriptRun) -> Self {
      let frames = run.states.len();
      let mut timeline = Self {
         frames,
         ..Self::default()
      };
      timeline.add_ruler(run);

      for lane in LANES {
         timeline.add_lane(lane, run);
      }

      timeline
   }

   fn add_ruler(&mut self, run: &ScriptRun) {
      let numbers = (0..self.frames).step_by(RULER_STEP);
      self
         .over
         .extend(numbers.map(|frame| Over::Text(frame_x(frame as i64), 0, frame.to_string(), INK)));
      let failed = run.states.iter().filter(|state| !state.error.is_empty());
      self.over.extend(failed.map(|state| {
         let area = (frame_x(state.frame), 0, FRAME_WIDTH, RULER_HEIGHT);
         Over::Fill(area, ERROR)
      }));
   }

   fn add_lane(&mut self, lane: &str, run: &ScriptRun) {
      let first = self.rows;
      let y = |row: usize| RULER_HEIGHT + row as i64 * ROW_HEIGHT;
      let end_of = |visual: &Visual| visual.finished.unwrap_or(self.frames as i64);
      let mut ends: Vec<i64> = Vec::new();
      let mut bars = Vec::new();

      for visual in run.visuals.iter().filter(|visual| visual.lane == lane) {
         let end = end_of(visual);
         let row = match ends.iter().position(|&end| end <= visual.made) {
            Some(row) => {
               ends[row] = end;
               row
            }
            None => {
               ends.push(end);
               ends.len() - 1
            }
         };
         let area = (
            frame_x(visual.made),
            y(first + row) + 1,
            (end - visual.made + 1) * FRAME_WIDTH,
            ROW_HEIGHT - 1,
         );
         let color = lane_color(lane);
         bars.push(Over::Fill(area, lighter(color)));
         bars.push(Over::Frame(area, color));
         bars.push(Over::Text(area.0 + 2, area.1, visual.name.clone(), INK));
      }

      let rows = ends.len().max(1);
      let width = self.width();
      self
         .over
         .extend((0..rows).map(|row| Over::Line((0, y(first + row), width, 0), LINE)));
      self.over.push(Over::Text(0, y(first), lane.to_string(), INK));
      self.over.extend(bars);
      self.rows += rows;

      if BAR_LANES.contains(&lane) {
         return;
      }

      let is_mark = |event: &&TimelineEvent| event.lane == lane && event.name != "wait_visual";
      self.over.extend(run.events.iter().filter(is_mark).map(|event| {
         let area = (
            frame_x(event.frame) + 1,
            y(first) + 2,
            FRAME_WIDTH - 2,
            ROW_HEIGHT - 2,
         );
         Over::Fill(area, lane_color(lane))
      }));
   }

   fn width(&self) -> i64 {
      frame_x(self.frames as i64) + FRAME_WIDTH
   }

   /// Shows it with a line at a frame.
   pub fn show(&self, desk: &mut Desk, frame: i64) {
      let height = RULER_HEIGHT + self.rows as i64 * ROW_HEIGHT + 1;
      desk.show_area(TIMELINE, (self.width() as usize, height as usize), PAPER);
      let mut over = self.over.clone();
      over.push(Over::Line(
         (frame_x(frame) + FRAME_WIDTH / 2, 0, 0, height),
         CURSOR,
      ));
      desk.show_over(TIMELINE, over);
   }

   /// The frame at a pixel column.
   pub fn frame_at(&self, x: i64) -> Option<i64> {
      let frame = (x >= LABEL_WIDTH).then(|| (x - LABEL_WIDTH) / FRAME_WIDTH)?;
      Some(frame.min(self.frames as i64 - 1))
   }
}

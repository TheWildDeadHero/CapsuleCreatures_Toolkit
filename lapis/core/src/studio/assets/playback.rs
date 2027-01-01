//! Playing pictures at the console's pace: a clock, and a bar of buttons to go through frames.

use crate::studio::form::{Element, Input, Kind};

/// Cycles of the console's clock in a second.
const CLOCK: u64 = 16_777_216;

/// Cycles of one display frame.
const FRAME_CYCLES: u64 = 280_896;

/// Milliseconds in a second.
const SECOND: u64 = 1000;

/// Counts display frames since it was started.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameClock {
   is_running: bool,
   start: Option<u64>,
}

impl FrameClock {
   /// Starts from the first frame.
   pub fn start(&mut self) {
      *self = Self {
         is_running: true,
         start: None,
      };
   }

   /// Stops.
   pub fn stop(&mut self) {
      self.is_running = false;
   }

   /// Whether it runs.
   pub fn is_running(self) -> bool {
      self.is_running
   }

   /// The display frame at a time; the first call after the start is at frame 0.
   pub fn frame(&mut self, now: u64) -> usize {
      let start = *self.start.get_or_insert(now);
      let frames = now.saturating_sub(start) * CLOCK / (FRAME_CYCLES * SECOND);
      usize::try_from(frames).unwrap_or(usize::MAX)
   }
}

/// A row of frames one goes through by hand or by playing them.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameBar {
   first: i64,
   last: i64,
   frame: i64,
   clock: FrameClock,
   /// The frame it was started at.
   from: i64,
}

/// The bar's elements, behind the name it was given.
const FIRST: &str = "first";
const PREVIOUS: &str = "previous";
const NEXT: &str = "next";
const PLAY: &str = "play";
const SLIDER: &str = "slider";
const NUMBER: &str = "number";

impl FrameBar {
   /// Sets the frames there are; the one shown stays if it can.
   pub fn set_range(&mut self, first: i64, last: i64) {
      self.first = first;
      self.last = last.max(first);
      self.frame = self.frame.clamp(self.first, self.last);
   }

   /// The frame shown.
   pub fn frame(&self) -> i64 {
      self.frame
   }

   /// Shows a frame.
   pub fn set_frame(&mut self, frame: i64) {
      self.frame = frame.clamp(self.first, self.last);
   }

   /// Shows a frame; playing goes on from there.
   fn go_to(&mut self, frame: i64) {
      self.set_frame(frame);

      if self.is_playing() {
         self.from = self.frame;
         self.clock.start();
      }
   }

   /// Whether it plays.
   pub fn is_playing(&self) -> bool {
      self.clock.is_running()
   }

   /// Pauses.
   pub fn stop(&mut self) {
      self.clock.stop();
   }

   fn play(&mut self) {
      if self.frame >= self.last {
         self.frame = self.first;
      }

      self.from = self.frame;
      self.clock.start();
   }

   /// Shows the frame of a time. Tells whether another one is shown, or the playing ended.
   pub fn tick(&mut self, now: u64) -> bool {
      if !self.is_playing() {
         return false;
      }

      let before = self.frame;
      let passed = i64::try_from(self.clock.frame(now)).unwrap_or(i64::MAX);
      self.set_frame(self.from.saturating_add(passed));

      if self.frame >= self.last {
         self.stop();
      }

      self.frame != before || !self.is_playing()
   }

   /// The bar; its elements' names begin with a name of its own.
   pub fn form(&self, name: &str) -> Element {
      let id = |part: &str| format!("{name}.{part}");
      let play = if self.is_playing() { "Pause" } else { "Play" };
      let mut slider = Element::number(id(SLIDER), "", self.frame, self.first, self.last).growing();
      slider.kind = Kind::Slider;
      Element::group(
         Kind::Row,
         id("bar"),
         vec![
            Element::button(id(FIRST), "|<", "First frame"),
            Element::button(id(PREVIOUS), "<", "Previous frame"),
            Element::button(id(NEXT), ">", "Next frame"),
            Element::button(id(PLAY), play, "Play the frames in turn (again to pause)"),
            slider,
            Element::number(id(NUMBER), "frame", self.frame, self.first, self.last),
         ],
      )
   }

   /// The bar's elements, which change by themselves while it plays.
   pub fn moving(&self, name: &str) -> Vec<Element> {
      self.form(name).children
   }

   /// Takes what the user did with the bar of a name. Tells whether it was for the bar.
   pub fn input(&mut self, name: &str, id: &str, input: &Input) -> bool {
      let Some(part) = id.strip_prefix(name).and_then(|rest| rest.strip_prefix('.')) else {
         return false;
      };

      match part {
         FIRST => self.go_to(self.first),
         PREVIOUS => self.go_to(self.frame - 1),
         NEXT => self.go_to(self.frame + 1),
         PLAY if self.is_playing() => self.stop(),
         PLAY => self.play(),
         SLIDER | NUMBER => {
            if let Some(frame) = input.number() {
               self.go_to(frame);
            }
         }
         _ => return false,
      }

      true
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn plays_to_the_last_frame() {
      let mut bar = FrameBar::default();
      bar.set_range(1, 10);
      assert!(bar.input("bar", "bar.play", &Input::Press));
      assert!(!bar.tick(1000));
      assert!(bar.tick(1100));
      assert_eq!(bar.frame(), 6);
      assert!(bar.tick(2000));
      assert_eq!((bar.frame(), bar.is_playing()), (10, false));
      assert!(!bar.input("other", "bar.play", &Input::Press));
   }
}

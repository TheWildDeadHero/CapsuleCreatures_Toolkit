//! A text typed in a window from its first frame to its last, with the button presses of a preview.

use super::*;

/// How a preview uses the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyPolicy {
   /// It presses nothing, and stops at the first wait.
   None,
   /// It presses once at each wait.
   #[default]
   Advance,
   /// It holds the button.
   Hold,
}

impl KeyPolicy {
   /// Every policy, with the word that names it.
   pub const WORDS: [(&str, Self); 3] = [
      ("none", Self::None),
      ("advance", Self::Advance),
      ("hold", Self::Hold),
   ];

   /// The word that names it.
   pub fn word(self) -> &'static str {
      Self::WORDS
         .iter()
         .find(|(_, own)| *own == self)
         .map_or("", |(word, _)| word)
   }

   /// The policy a word names.
   pub fn of(word: &str) -> Option<Self> {
      Self::WORDS
         .iter()
         .find(|(own, _)| *own == word)
         .map(|(_, own)| *own)
   }

   /// The buttons of a frame: whether one goes down, and whether one is held.
   fn buttons(self, window: &Window, waited: usize, has_sped_up: &mut bool) -> (bool, bool) {
      let presses_wait = window.is_waiting() && waited >= PRESS_AFTER;

      match self {
         Self::None => (false, false),
         Self::Advance => (presses_wait, presses_wait),
         Self::Hold if window.is_waiting() => (
            presses_wait,
            waited < PRESS_AFTER - RELEASE_FRAMES || presses_wait,
         ),
         Self::Hold => {
            let counts = window.timer != 0 || window.settings.typing != Typing::Counter;
            let presses = !*has_sped_up && window.is_reading() && window.lead == 0 && counts;
            *has_sped_up |= presses;
            (presses, true)
         }
      }
   }
}

/// A text typed from its first frame to its last.
#[derive(Clone, Debug, Default)]
pub struct Run {
   /// The window's size, pixels.
   pub size: (usize, usize),
   /// The window's palette entries after each frame, the empty window first.
   pub frames: Vec<Rc<[u8]>>,
   /// The frames that begin to wait for a button.
   pub waits: Vec<usize>,
   /// The frames a button was pressed in.
   pub presses: Vec<usize>,
   /// The frame the text ended in.
   pub done: Option<usize>,
   /// Frames that changed the window.
   pub typed: usize,
   /// The sounds the text asked for.
   pub sounds: Vec<SoundCall>,
}

impl Run {
   /// The window in a frame, or in the last one.
   pub fn frame_at(&self, frame: usize) -> &[u8] {
      self
         .frames
         .get(frame)
         .or(self.frames.last())
         .map_or(&[], |frame| frame)
   }

   /// The frames worth showing: where it waits, and the last one.
   pub fn stops(&self) -> Vec<usize> {
      let last = self.done.unwrap_or_else(|| self.frames.len().saturating_sub(1));
      let mut stops = self.waits.clone();

      if stops.last() != Some(&last) {
         stops.push(last);
      }

      stops
   }

   /// How long it took, for the user.
   pub fn describe(&self) -> String {
      let end = match self.done {
         Some(frame) => format!("done at frame {frame}"),
         None => format!("not done after {} frames", self.frames.len().saturating_sub(1)),
      };
      let waits: Vec<String> = self.waits.iter().map(ToString::to_string).collect();
      let waits = if waits.is_empty() {
         "none".to_string()
      } else {
         waits.join(", ")
      };
      format!("{end}; waits begin at {waits}; {} frames drew", self.typed)
   }
}

/// Types a text in a window until it ends.
pub fn run(mut window: Window, codes: &[u8], keys: KeyPolicy) -> Run {
   let mut run = Run {
      size: window.size(),
      ..Run::default()
   };

   if !window.is_open() {
      run.frames.push(window.pixels());
      run.done = Some(0);
      return run;
   }

   window.print(codes);
   run.frames.push(window.pixels());
   let mut waited = 0;
   let mut has_sped_up = false;
   let mut frame = 0;

   while window.is_busy() && frame < MAX_FRAMES {
      let was_waiting = window.is_waiting();
      waited = if was_waiting { waited + 1 } else { 0 };
      let (is_pressed, is_held) = keys.buttons(&window, waited, &mut has_sped_up);
      frame += 1;

      if is_pressed {
         run.presses.push(frame);
      }

      window.update(is_pressed, is_held);

      if window.is_waiting() && !was_waiting {
         run.waits.push(frame);
      }

      let last = run.frames.last().cloned().unwrap_or_default();
      let shown = window.pixels();

      if last == shown {
         // Equal frames share their pixels, so long texts stay small.
         run.frames.push(last);
      } else {
         run.typed += 1;
         run.frames.push(shown);
      }

      if keys == KeyPolicy::None && window.is_waiting() {
         break;
      }
   }

   run.done = (!window.is_busy()).then_some(frame);
   run.sounds = window.sounds;
   run
}

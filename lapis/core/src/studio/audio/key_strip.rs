//! The keys of a keymap beside each other, in the color of their entries. A click chooses a key, a click with Shift
//! the keys up to another one.

use super::drawing::{BACKGROUND, Damage, GRID, INK, PLAYHEAD, darker, track_rgb};
use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};

/// Keys there are.
const KEYS: usize = 128;

/// Width and height of a key, pixels.
const KEY: (f64, f64) = (7.0, 34.0);

/// Height of the octaves' numbers, pixels.
const NUMBER_HEIGHT: f64 = 12.0;

/// Keys of an octave, and the black ones.
const OCTAVE: usize = 12;
const BLACK: [usize; 5] = [1, 3, 6, 8, 10];

/// How dark black and white keys are, in percent.
const BLACK_SHADE: u32 = 200;
const WHITE_SHADE: u32 = 100;

/// A key without an entry.
const NO_ENTRY: [u8; 3] = [58, 62, 72];

/// The picture.
#[derive(Default)]
pub struct KeyStrip {
   entries: Vec<usize>,
   chosen: Option<(usize, usize)>,
   with_shift: bool,
   is_picked: bool,
   damage: Damage,
}

impl KeyStrip {
   fn redraw(&mut self) {
      self
         .damage
         .add(Rect::new(0.0, 0.0, KEY.0 * KEYS as f64 + 1.0, KEY.1));
   }

   /// Shows the entries of the keys; none for no keymap.
   pub fn show(&mut self, entries: Vec<usize>) {
      if entries != self.entries {
         self.entries = entries;
         self.redraw();
      }
   }

   /// The chosen keys: the first and the last.
   pub fn chosen(&self) -> Option<(usize, usize)> {
      self.chosen
   }

   /// Chooses keys.
   pub fn choose(&mut self, first: usize, last: usize) {
      self.chosen = Some((first, last));
      self.redraw();
   }

   /// Whether the mouse chose keys since the last call.
   pub fn take_picked(&mut self) -> bool {
      std::mem::take(&mut self.is_picked)
   }
}

impl Canvas for KeyStrip {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      (KEY.0 * KEYS as f64 + 1.0, KEY.1)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let mut out = vec![Draw::fill(region, BACKGROUND)];

      for key in 0..KEYS {
         let x = key as f64 * KEY.0;
         let color = self.entries.get(key).map_or(NO_ENTRY, |entry| track_rgb(*entry));
         let shade = if BLACK.contains(&(key % OCTAVE)) {
            BLACK_SHADE
         } else {
            WHITE_SHADE
         };
         out.push(Draw::fill(
            Rect::new(x, 0.0, KEY.0 - 1.0, KEY.1),
            darker(color, shade),
         ));
      }

      for octave in 0..=(KEYS - 1) / OCTAVE {
         let x = (octave * OCTAVE) as f64 * KEY.0;
         let y = KEY.1 - NUMBER_HEIGHT;
         out.push(Draw::fill(
            Rect::new(x, y, KEY.0 + KEY.0, NUMBER_HEIGHT),
            BACKGROUND,
         ));
         let number = octave as i64 - 1;
         out.push(Draw::sized_text(
            x + 1.0,
            y,
            NUMBER_HEIGHT,
            number.to_string(),
            INK,
         ));
      }

      if let Some((first, last)) = self.chosen {
         let width = (last - first + 1) as f64 * KEY.0 - 1.0;
         let place = Rect::new(first as f64 * KEY.0, 0.0, width, KEY.1 - 1.0);
         out.push(Draw::frame(place, PLAYHEAD));
         out.push(Draw::frame(place.grown(-1.0), PLAYHEAD));
      }

      out.push(Draw::line(
         Rect::new(0.0, KEY.1 - 1.0, KEY.0 * KEYS as f64, 0.0),
         GRID,
      ));
      out
   }

   fn hold_shift(&mut self, held: bool) {
      self.with_shift = held;
   }

   fn pointer(&mut self, event: Pointer) {
      let Pointer::Press(_, x, _) = event else {
         return;
      };
      let key = (x / KEY.0).floor();

      if !(0.0..KEYS as f64).contains(&key) {
         return;
      }

      let key = key as usize;
      let first = self
         .chosen
         .filter(|_| self.with_shift)
         .map_or(key, |(first, _)| first);
      self.choose(first.min(key), first.max(key));
      self.is_picked = true;
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}

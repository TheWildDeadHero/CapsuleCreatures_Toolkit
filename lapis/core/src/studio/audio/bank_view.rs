//! The voice banks, and below each the sets that read it: where two have the same voices, their bars overlap.

use super::drawing::{BACKGROUND, Damage, GRID, INK, OPAQUE, SILENT, TEXT_INSET, track_paint};
use crate::audio::voices::BankUse;
use crate::compilers::PixelImage;
use crate::compilers::audio::checks::SET_VOICES;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};

/// Height of a row, pixels.
const ROW: f64 = 18.0;

/// Width of a voice at most, pixels.
const VOICE_WIDTH: f64 = 4.0;

/// The names' part of the width.
const NAMES_SHARE: f64 = 0.25;

/// Space above and below a bar, pixels.
const SPACE: f64 = 2.0;

/// The picture.
#[derive(Default)]
pub struct BankView {
   banks: Vec<BankUse>,
   /// The set that stands out.
   current: String,
   width: f64,
   damage: Damage,
}

impl BankView {
   /// Shows banks.
   pub fn show(&mut self, banks: Vec<BankUse>, current: &str) {
      if banks != self.banks || current != self.current {
         let height = self.height();
         self.banks = banks;
         self.current = current.to_string();
         let height = height.max(self.height());
         self.damage.add(Rect::new(0.0, 0.0, self.width, height));
      }
   }

   fn height(&self) -> f64 {
      let rows: usize = self.banks.iter().map(|bank| bank.windows.len() + 1).sum();
      (rows.max(1) + 1) as f64 * ROW
   }
}

impl Canvas for BankView {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.width = view_width.max(1.0);
      (self.width, self.height())
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let mut out = vec![Draw::fill(region, BACKGROUND)];
      let left = (self.width * NAMES_SHARE).floor();
      let mut y = 0.0;

      for bank in &self.banks {
         let ends = bank.windows.iter().map(|(_, first)| first + SET_VOICES);
         let span = ends.chain([bank.length, 1]).max().unwrap_or(1);
         let scale = VOICE_WIDTH.min((self.width - left - SPACE) / span as f64);
         let bar = |y: f64, first: usize, count: usize| {
            Rect::new(
               left + first as f64 * scale,
               y + SPACE,
               count as f64 * scale,
               ROW - SPACE - SPACE,
            )
         };
         let name = format!("{} ({})", bank.key, bank.length);
         out.push(Draw::text(TEXT_INSET, y + SPACE, name, INK));
         out.push(Draw::fill(bar(y, 0, bank.length), GRID));
         y += ROW;

         for (at, (set, first)) in bank.windows.iter().enumerate() {
            let opacity = if *set == self.current { OPAQUE } else { SILENT * 2 };
            out.push(Draw::text(TEXT_INSET, y + SPACE, set, INK));
            out.push(Draw::fill(bar(y, *first, SET_VOICES), track_paint(at, opacity)));
            y += ROW;
         }
      }

      out
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }
}

//! A fixed tileset's palette banks as swatches.

use crate::compilers::colors::parse_rgb;
use crate::compilers::tileset_compiler::BANK_COLORS;
use crate::json::Json;
use crate::studio::canvas::{Button, Draw, Paint, Pointer, Rect};
use crate::worlds::tileset_place;

/// Side of a swatch, pixels.
const SWATCH: f64 = 18.0;

/// Width of the banks' numbers, pixels.
const NUMBERS: f64 = 24.0;

/// Where a number stands in its row.
const NUMBER_INSET: f64 = 3.0;

const LINE: Paint = Paint(0xFF80_8080);
const NUMBER: Paint = Paint(0xFF80_8080);
const OPAQUE: u32 = 0xFF00_0000;

/// A bank's color: the row and the entry.
pub type Swatch = (usize, usize);

/// The view's state.
#[derive(Default)]
pub struct BankView {
   first: i64,
   colors: Vec<Vec<String>>,
   rows: usize,
   hover: Option<Swatch>,
}

impl BankView {
   /// Shows a tileset's banks: one row per bank it owns, blank ones for those it does not list yet.
   pub fn read(&mut self, tileset: Option<&Json>) {
      let place = tileset.and_then(tileset_place::of);
      let banks = tileset.map(tileset_place::bank_colors).unwrap_or_default();
      let texts = |bank: &Json| {
         let colors = bank.as_array().into_iter().flatten();
         colors
            .map(|color| color.as_text().unwrap_or_default().to_string())
            .collect()
      };
      self.colors = banks.iter().map(texts).collect();
      self.first = place
         .and_then(|place| place.integer("palette"))
         .unwrap_or_default();
      let owned = place
         .and_then(|place| place.integer("palettes"))
         .unwrap_or_default();
      self.rows = self.colors.len().max(usize::try_from(owned).unwrap_or_default());
   }

   /// Its size.
   pub fn size(&self) -> (f64, f64) {
      (
         NUMBERS + BANK_COLORS as f64 * SWATCH + 1.0,
         self.rows.max(1) as f64 * SWATCH + 1.0,
      )
   }

   /// A bank's color as "#rrggbb"; none for a bank that is not listed.
   pub fn color(&self, (row, entry): Swatch) -> Option<&str> {
      self.colors.get(row)?.get(entry).map(String::as_str)
   }

   /// What the color under the mouse is.
   pub fn hovered(&self) -> Option<String> {
      let (row, entry) = self.hover?;
      let color = self.color((row, entry))?;
      Some(format!("bank {} entry {entry}: {color}", self.first + row as i64))
   }

   /// What it shows.
   pub fn draw(&self) -> Vec<Draw> {
      let mut out = Vec::new();

      for row in 0..self.rows {
         let y = row as f64 * SWATCH;
         let number = (self.first + row as i64).to_string();
         out.push(Draw::text(NUMBER_INSET, y + NUMBER_INSET, number, NUMBER));

         for entry in 0..BANK_COLORS {
            let at = Rect::new(NUMBERS + entry as f64 * SWATCH, y, SWATCH, SWATCH);

            if let Some([r, g, b]) = self.color((row, entry)).and_then(parse_rgb) {
               let paint = Paint(OPAQUE | u32::from_be_bytes([0, r, g, b]));
               out.push(Draw::fill(at, paint));
            }

            out.push(Draw::frame(at, LINE));
         }
      }

      out
   }

   fn swatch_at(&self, x: f64, y: f64) -> Option<Swatch> {
      if x < NUMBERS || y < 0.0 {
         return None;
      }

      let swatch = ((y / SWATCH) as usize, ((x - NUMBERS) / SWATCH) as usize);
      (swatch.0 < self.rows && swatch.1 < BANK_COLORS).then_some(swatch)
   }

   /// Takes a mouse event; gives the color clicked.
   pub fn pointer(&mut self, event: Pointer) -> Option<Swatch> {
      match event {
         Pointer::Press(Button::Left, x, y) => return self.swatch_at(x, y),
         Pointer::Move(x, y) => self.hover = self.swatch_at(x, y),
         Pointer::Leave => self.hover = None,
         _ => {}
      }

      None
   }
}

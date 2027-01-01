//! The metatiles of the tileset as pictures to choose from.

use super::pictures::Pictures;
use super::sheet_view::PICKED;
use crate::drawing::{COLUMNS, METATILE};
use crate::editing::{PICTURE, PaletteLayout, PaletteSection};
use crate::studio::canvas::{Button, Draw, Paint, Pointer, Rect};

const BACKGROUND: Paint = Paint(0xFF1E_1E24);
const PICTURE_BACK: Paint = Paint(0xFF00_0000);
const CHOSEN: Paint = Paint(0x3CFF_FFFF);

/// The view's state.
#[derive(Default)]
pub struct ListView {
   section: PaletteSection,
   layout: PaletteLayout,
   width: f64,
   hover: Option<String>,
   /// The chosen metatile that was brought into view.
   seen: Option<String>,
}

impl ListView {
   /// Where the chosen metatile is, once after another one was chosen.
   pub fn take_wanted(&mut self, chosen: Option<&str>) -> Option<Rect> {
      if chosen == self.seen.as_deref() {
         return None;
      }

      self.seen = chosen.map(str::to_string);
      let (x, y) = self.layout.corner_of(chosen?)?;
      Some(Rect::new(x, y, f64::from(PICTURE), f64::from(PICTURE)))
   }

   /// Shows a tileset's metatiles.
   pub fn set_names(&mut self, tileset: &str, names: &[String]) {
      self.section = PaletteSection {
         tileset: tileset.to_string(),
         names: names.to_vec(),
      };
      self.lay_out(self.width);
   }

   /// Its size in the view it is in.
   pub fn size(&self) -> (f64, f64) {
      (self.width, f64::from(self.layout.height()))
   }

   /// Lays it out for a view of a width; gives its size.
   pub fn lay_out(&mut self, width: f64) -> (f64, f64) {
      self.width = width;
      self.layout = PaletteLayout::new(std::slice::from_ref(&self.section), width as i32);
      self.size()
   }

   /// What it shows.
   pub fn draw(&self, pictures: &Pictures, chosen: Option<&str>, region: Rect) -> Vec<Draw> {
      let side = f64::from(PICTURE);
      let source_side = METATILE as f64;
      let mut out = vec![Draw::fill(region, BACKGROUND)];

      for (name, x, y) in self.layout.pictures() {
         let at = Rect::new(f64::from(x), f64::from(y), side, side);

         if !at.touches(region) {
            continue;
         }

         let slot = pictures
            .atlas
            .slot_of(&format!("{}/{name}", self.section.tileset));
         let (column, row) = (slot % COLUMNS, slot / COLUMNS);
         let source = Rect::new(
            column as f64 * source_side,
            row as f64 * source_side,
            source_side,
            source_side,
         );
         out.push(Draw::fill(at, PICTURE_BACK));

         // Without a picture the place stays black.
         if slot != 0 {
            out.push(Draw::picture(at, source, 1.0));
         }

         if chosen == Some(name) {
            out.push(Draw::fill(at, CHOSEN));
            out.push(Draw::frame(at.grown(-1.0), PICKED));
         }
      }

      out
   }

   /// The metatile under the mouse.
   pub fn hover(&self) -> Option<&str> {
      self.hover.as_deref()
   }

   fn name_at(&self, x: f64, y: f64) -> Option<String> {
      let place = self.layout.place_at(x as i32, y as i32)?;
      self.layout.name_at(place).map(str::to_string)
   }

   /// The metatile an arrow key goes to from the chosen one.
   pub fn step(&self, key: &str, chosen: Option<&str>) -> Option<String> {
      let step = self.layout.step_of(key)?;
      let names = &self.section.names;
      let at = chosen
         .and_then(|chosen| names.iter().position(|name| name == chosen))
         .unwrap_or(0);
      let wanted = at.saturating_add_signed(step).min(names.len().checked_sub(1)?);
      names.get(wanted).cloned()
   }

   /// Takes a mouse event; gives the metatile it chose.
   pub fn pointer(&mut self, event: Pointer) -> Option<String> {
      match event {
         Pointer::Press(Button::Left, x, y) => return self.name_at(x, y),
         Pointer::Move(x, y) => self.hover = self.name_at(x, y),
         Pointer::Leave => self.hover = None,
         _ => {}
      }

      None
   }
}

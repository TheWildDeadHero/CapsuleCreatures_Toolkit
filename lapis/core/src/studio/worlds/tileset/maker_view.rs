//! The metatile maker: the metatile as 2 x 2 tiles to stamp picked tiles on, clear and mirror.

use super::pictures::Pictures;
use super::sheet_view::{PICKED, Picked};
use crate::compilers::tile::TILE_SIZE;
use crate::studio::canvas::{Button, Draw, Paint, Pointer, Rect};
use crate::worlds::format::METATILE_TILES;
use crate::worlds::tilesets::METATILE_SIDE;

/// Screen pixels per pixel.
const ZOOM: usize = 8;

/// Screen pixels per tile.
const SLOT: usize = TILE_SIZE * ZOOM;

/// Screen pixels from a tile to the next: a line is between them.
const STEP: usize = SLOT + 1;

/// Screen pixels per side of the view: a line on each side of every tile.
const SIDE: f64 = (METATILE_SIDE * STEP + 1) as f64;

/// Screen pixels per square of the pattern behind transparent pixels.
const CHECKER: usize = 2 * ZOOM;

/// Lines of the hint, their left edge and the first one's top.
const HINT: [&str; 3] = ["Drop tiles", "for a new", "metatile"];
const HINT_PLACE: (f64, f64) = (36.0, 44.0);
const HINT_STEP: f64 = 16.0;

const BACKGROUND: Paint = Paint(0xFF1E_1E24);
const CHECKER_LIGHT: Paint = Paint(0xFFC8_C8CD);
const CHECKER_DARK: Paint = Paint(0xFFA0_A0A8);
const CLEARING: Paint = Paint(0xAA1E_1E24);
const HINT_COLOR: Paint = Paint(0xFFE6_E6E6);

/// Slots drawn over with one button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stroke {
   /// The slots, in order.
   pub slots: Vec<usize>,
   /// Whether tiles are put there (or taken away).
   pub is_stamp: bool,
}

/// The view's state.
#[derive(Default)]
pub struct MakerView {
   hover: Option<usize>,
   stroke: Option<Stroke>,
   /// The slot carried tiles would land on.
   drop: Option<usize>,
}

/// The slot at a place.
fn slot_at(x: f64, y: f64) -> Option<usize> {
   let line = |at: f64| {
      let place = (at.floor() - 1.0) as i64;
      let place = usize::try_from(place).ok()? / STEP;
      (place < METATILE_SIDE).then_some(place)
   };
   Some(line(y)? * METATILE_SIDE + line(x)?)
}

fn slot_rect(slot: usize) -> Rect {
   let edge = |place: usize| (1 + place * STEP) as f64;
   let side = SLOT as f64;
   Rect::new(edge(slot % METATILE_SIDE), edge(slot / METATILE_SIDE), side, side)
}

/// The slots picked tiles cover with the first on a slot; what hangs over the edge is left out.
fn footprint(slot: usize, picked: Option<&Picked>) -> Vec<usize> {
   let (w, h) = picked.map_or((1, 1), |picked| (picked.w, picked.h));
   let columns = slot % METATILE_SIDE..METATILE_SIDE.min(slot % METATILE_SIDE + w);
   let rows = slot / METATILE_SIDE..METATILE_SIDE.min(slot / METATILE_SIDE + h);
   rows
      .flat_map(|y| columns.clone().map(move |x| y * METATILE_SIDE + x))
      .collect()
}

fn draw_checkers(at: Rect, out: &mut Vec<Draw>) {
   let count = SLOT / CHECKER;

   for (x, y) in (0..count).flat_map(|y| (0..count).map(move |x| (x, y))) {
      let place = |square: usize| (square * CHECKER) as f64;
      let square = Rect::new(at.x + place(x), at.y + place(y), place(1), place(1));
      let is_light = (x + y).is_multiple_of(2);
      out.push(Draw::fill(
         square,
         if is_light { CHECKER_LIGHT } else { CHECKER_DARK },
      ));
   }
}

impl MakerView {
   /// Its size.
   pub fn size() -> (f64, f64) {
      (SIDE, SIDE)
   }

   /// What it shows.
   pub fn draw(&self, has_metatile: bool, picked: Option<&Picked>) -> Vec<Draw> {
      let mut out = vec![Draw::fill(Rect::new(0.0, 0.0, SIDE, SIDE), BACKGROUND)];
      let clearing = self.stroke.as_ref().filter(|stroke| !stroke.is_stamp);

      for slot in 0..METATILE_TILES {
         let at = slot_rect(slot);
         draw_checkers(at, &mut out);

         if has_metatile {
            let side = TILE_SIZE as f64;
            let (x, y) = (slot % METATILE_SIDE, slot / METATILE_SIDE);
            let source = Rect::new(x as f64 * side, y as f64 * side, side, side);
            out.push(Draw::picture(at, source, 1.0));
         }

         if clearing.is_some_and(|stroke| stroke.slots.contains(&slot)) {
            out.push(Draw::fill(at, CLEARING));
         }
      }

      for slot in self.marked(picked) {
         let at = slot_rect(slot);
         out.push(Draw::frame(at, PICKED));
         out.push(Draw::frame(at.grown(-1.0), PICKED));
      }

      if !has_metatile {
         out.extend(HINT.iter().enumerate().map(|(line, text)| {
            let y = HINT_PLACE.1 + line as f64 * HINT_STEP;
            Draw::text(HINT_PLACE.0, y, *text, HINT_COLOR)
         }));
      }

      out
   }

   /// The slots with a frame: the stroke's, or the ones tiles would land on.
   fn marked(&self, picked: Option<&Picked>) -> Vec<usize> {
      let mut marked = self
         .stroke
         .as_ref()
         .map(|stroke| stroke.slots.clone())
         .unwrap_or_default();

      if let Some(slot) = self.drop {
         marked.extend(footprint(slot, picked));
      } else if let Some(slot) = self.hover.filter(|_| self.stroke.is_none()) {
         marked.extend(footprint(slot, picked));
      }

      marked
   }

   /// The slot under the mouse.
   pub fn hover(&self) -> Option<usize> {
      self.hover
   }

   /// Takes a mouse event; gives the stroke that ended with it.
   pub fn pointer(&mut self, event: Pointer) -> Option<Stroke> {
      match event {
         Pointer::Press(button, x, y) => {
            self.stroke = slot_at(x, y).map(|slot| Stroke {
               slots: vec![slot],
               is_stamp: button == Button::Left,
            });
            None
         }
         Pointer::Move(x, y) => {
            self.hover = slot_at(x, y);

            if let (Some(stroke), Some(slot)) = (&mut self.stroke, self.hover)
               && !stroke.slots.contains(&slot)
            {
               stroke.slots.push(slot);
            }

            None
         }
         Pointer::Release => {
            let mut stroke = self.stroke.take()?;
            stroke.slots.sort_unstable();
            Some(stroke)
         }
         Pointer::Leave => {
            self.hover = None;
            None
         }
         Pointer::Cancel => {
            self.stroke = None;
            None
         }
         Pointer::Double(..) => None,
      }
   }

   /// Shows where carried tiles would land. Tells whether they can.
   pub fn carry_over(&mut self, x: f64, y: f64) -> bool {
      self.drop = slot_at(x, y);
      self.drop.is_some()
   }

   /// The carried tiles are gone.
   pub fn carry_away(&mut self) {
      self.drop = None;
   }

   /// The slot carried tiles are dropped on.
   pub fn drop_at(&mut self, x: f64, y: f64) -> Option<usize> {
      self.drop = None;
      slot_at(x, y)
   }

   /// The metatile at twice its size.
   pub fn draw_preview(pictures: &Pictures, zoom: f64) -> Vec<Draw> {
      let (w, h) = (pictures.metatile.w as f64, pictures.metatile.h as f64);
      let at = Rect::new(0.0, 0.0, w * zoom, h * zoom);
      vec![
         Draw::fill(at, BACKGROUND),
         Draw::picture(at, Rect::new(0.0, 0.0, w, h), 1.0),
      ]
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn finds_slots_between_the_lines() {
      assert_eq!(slot_at(0.0, 5.0), None);
      assert_eq!(slot_at(1.0, 1.0), Some(0));
      assert_eq!(slot_at(70.0, 5.0), Some(1));
      assert_eq!(slot_at(5.0, 129.0), Some(2));
      assert_eq!(slot_at(131.0, 5.0), None);
   }

   #[test]
   fn covers_the_slots_inside_the_metatile() {
      let picked = Picked {
         sheet: String::new(),
         index: 0,
         w: 2,
         h: 2,
      };
      assert_eq!(footprint(0, Some(&picked)), [0, 1, 2, 3]);
      assert_eq!(footprint(1, Some(&picked)), [1, 3]);
      assert_eq!(footprint(3, None), [3]);
   }
}

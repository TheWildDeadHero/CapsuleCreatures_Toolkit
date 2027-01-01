//! A tile sheet with a grid. A click picks a tile, a drag a block of up to 2 x 2.

use super::pictures::Pictures;
use crate::compilers::tile::TILE_SIZE;
use crate::studio::canvas::{Button, Draw, Paint, Pointer, Rect};
use crate::worlds::tilesets::METATILE_SIDE;

/// Screen pixels per sheet pixel.
const ZOOM: usize = 3;

/// Size of the view without a sheet, pixels.
const EMPTY_SIZE: f64 = 64.0;

/// Screen pixels per tile.
const STEP: usize = TILE_SIZE * ZOOM;

const BACKGROUND: Paint = Paint(0xFF3C_3C46);
const TILE_LINE: Paint = Paint(0x4600_0000);
const BLOCK_LINE: Paint = Paint(0xA0FF_DC00);

/// The frame of picked tiles, and of the slots they would land on.
pub const PICKED: Paint = Paint(0xFFFF_FFFF);

/// A column and row of tiles.
type TilePlace = (usize, usize);

/// Tiles picked on a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
   /// The sheet.
   pub sheet: String,
   /// The block's first tile.
   pub index: usize,
   /// Its columns.
   pub w: usize,
   /// Its rows.
   pub h: usize,
}

/// What the mouse did on the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetDeed {
   /// Picked tiles: the first, and the block's columns and rows.
   Pick(usize, usize, usize),
   /// Pointed out a pixel's color.
   Color(i32, i32),
}

/// The view's state.
#[derive(Default)]
pub struct SheetView {
   /// Where the drag started.
   anchor: Option<TilePlace>,
   /// Whether the next click points out a color.
   pub picks_color: bool,
}

/// The block between two tiles, growing from the first by one tile at most.
fn block(from: TilePlace, to: TilePlace) -> (TilePlace, (usize, usize)) {
   let first = |a: usize, b: usize| if b >= a { a } else { a.saturating_sub(1).max(b) };
   let length = |a: usize, b: usize| (a.abs_diff(b) + 1).min(METATILE_SIDE);
   (
      (first(from.0, to.0), first(from.1, to.1)),
      (length(from.0, to.0), length(from.1, to.1)),
   )
}

impl SheetView {
   /// Its size.
   pub fn size(pictures: &Pictures) -> (f64, f64) {
      match pictures.sheet.w {
         0 => (EMPTY_SIZE, EMPTY_SIZE),
         w => ((w * ZOOM) as f64, (pictures.sheet.h * ZOOM) as f64),
      }
   }

   /// What it shows.
   pub fn draw(&self, pictures: &Pictures, picked: Option<&Picked>) -> Vec<Draw> {
      let (w, h) = Self::size(pictures);
      let mut out = vec![Draw::fill(Rect::new(0.0, 0.0, w, h), BACKGROUND)];

      if pictures.sheet.w == 0 {
         return out;
      }

      let source = Rect::new(0.0, 0.0, pictures.sheet.w as f64, pictures.sheet.h as f64);
      out.push(Draw::picture(Rect::new(0.0, 0.0, w, h), source, 1.0));

      for (step, paint) in [(STEP, TILE_LINE), (STEP * METATILE_SIDE, BLOCK_LINE)] {
         let columns = (0..=w as usize).step_by(step);
         let rows = (0..=h as usize).step_by(step);
         out.extend(columns.map(|x| Draw::line(Rect::new(x as f64, 0.0, 0.0, h), paint)));
         out.extend(rows.map(|y| Draw::line(Rect::new(0.0, y as f64, w, 0.0), paint)));
      }

      if let Some(picked) = picked {
         let columns = (pictures.sheet.w / TILE_SIZE).max(1);
         let place = |tiles: usize| (tiles * STEP) as f64;
         let at = Rect::new(
            place(picked.index % columns),
            place(picked.index / columns),
            place(picked.w),
            place(picked.h),
         );
         out.push(Draw::frame(at, PICKED));
         out.push(Draw::frame(at.grown(-1.0), PICKED));
      }

      out
   }

   /// Takes a mouse event.
   pub fn pointer(&mut self, pictures: &Pictures, event: Pointer) -> Option<SheetDeed> {
      let (columns, rows) = (pictures.sheet.w / TILE_SIZE, pictures.sheet.h / TILE_SIZE);

      if columns == 0 || rows == 0 {
         return None;
      }

      let tile_at = |x: f64, y: f64| {
         let place = |at: f64, count: usize| (at.max(0.0) as usize / STEP).min(count - 1);
         (place(x, columns), place(y, rows))
      };
      let pick = |from, to| {
         let ((x, y), (w, h)) = block(from, to);
         Some(SheetDeed::Pick(y * columns + x, w, h))
      };

      match event {
         Pointer::Press(Button::Left, x, y) if self.picks_color => {
            let zoom = ZOOM as i32;
            Some(SheetDeed::Color(x as i32 / zoom, y as i32 / zoom))
         }
         Pointer::Press(Button::Left, x, y) => {
            let place = tile_at(x, y);
            self.anchor = Some(place);
            pick(place, place)
         }
         Pointer::Move(x, y) => pick(self.anchor?, tile_at(x, y)),
         Pointer::Release | Pointer::Cancel => {
            self.anchor = None;
            None
         }
         _ => None,
      }
   }

   /// Ends the drag here when it goes on over other canvases. Tells whether there is one.
   pub fn let_go(&mut self) -> bool {
      self.anchor.take().is_some()
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn picks_blocks_of_at_most_two_tiles_a_side() {
      assert_eq!(block((3, 3), (3, 3)), ((3, 3), (1, 1)));
      assert_eq!(block((3, 3), (7, 4)), ((3, 3), (2, 2)));
      assert_eq!(block((3, 3), (0, 3)), ((2, 3), (2, 1)));
   }
}

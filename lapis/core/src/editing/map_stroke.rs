//! The cells of one mouse drag.

use std::collections::HashSet;

use crate::worlds::format::{Cell, CellArea};

/// The cells of one mouse drag. Rectangles grow from where the drag began; every other tool collects the cells the
/// pointer crossed, with none skipped on a fast drag.
pub struct MapStroke {
   is_rectangle: bool,
   start: Cell,
   last: Cell,
   path: Vec<Cell>,
   seen: HashSet<Cell>,
}

impl MapStroke {
   /// Begins a drag.
   pub fn new(start: Cell, is_rectangle: bool) -> Self {
      Self {
         is_rectangle,
         start,
         last: start,
         path: vec![start],
         seen: HashSet::from([start]),
      }
   }

   /// The rectangle between the drag's ends.
   pub fn area(&self) -> CellArea {
      CellArea::between(self.start, self.last)
   }

   /// The cells, in the order a tool applies them.
   pub fn cells(&self) -> Vec<Cell> {
      if self.is_rectangle {
         self.area().cells().collect()
      } else {
         self.path.clone()
      }
   }

   /// Continues the drag to a cell.
   pub fn extend(&mut self, cell: Cell) {
      for crossed in line(self.last, cell) {
         if self.seen.insert(crossed) {
            self.path.push(crossed);
         }
      }

      self.last = cell;
   }
}

/// The cells on a line between two cells, both ends included (Bresenham).
fn line(from: Cell, to: Cell) -> Vec<Cell> {
   let dx = (to.x - from.x).abs();
   let dy = -(to.y - from.y).abs();
   let step_x = (to.x - from.x).signum();
   let step_y = (to.y - from.y).signum();
   let mut error = dx + dy;
   let mut at = from;
   let mut cells = vec![at];

   while at != to {
      // Twice the error decides, so halves need no fractions.
      let doubled = error + error;

      if doubled >= dy {
         error += dy;
         at.x += step_x;
      }

      if doubled <= dx {
         error += dx;
         at.y += step_y;
      }

      cells.push(at);
   }

   cells
}

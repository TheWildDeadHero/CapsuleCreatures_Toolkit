//! Metatiles painted together.

use super::format::{Cell, CellArea};
use crate::error::Outcome;
use crate::refuse;

/// Rows of "tileset/metatile" names, all rows the same length. An empty entry leaves its cell alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
   rows: Vec<Vec<Option<String>>>,
}

impl Stamp {
   /// A stamp of several metatiles.
   pub fn new(rows: Vec<Vec<Option<String>>>) -> Outcome<Self> {
      let width = rows.first().map_or(0, Vec::len);

      if width == 0 || rows.iter().any(|row| row.len() != width) {
         refuse!("a stamp needs rows of the same length");
      }

      Ok(Self { rows })
   }

   /// A stamp of one metatile.
   pub fn single(name: &str) -> Self {
      Self {
         rows: vec![vec![Some(name.to_string())]],
      }
   }

   /// Columns.
   pub fn w(&self) -> i32 {
      self.rows[0].len() as i32
   }

   /// Rows.
   pub fn h(&self) -> i32 {
      self.rows.len() as i32
   }

   /// Whether it is one cell large.
   pub fn is_single(&self) -> bool {
      self.w() == 1 && self.h() == 1
   }

   /// The names in it, row by row.
   pub fn names(&self) -> impl Iterator<Item = &str> {
      self.rows.iter().flatten().filter_map(|name| name.as_deref())
   }

   /// The entry that lands on a cell when the stamp repeats from an anchor, so repeats line up.
   pub fn at(&self, anchor: Cell, cell: Cell) -> Option<&str> {
      let row = (cell.y - anchor.y).rem_euclid(self.h()) as usize;
      let column = (cell.x - anchor.x).rem_euclid(self.w()) as usize;
      self.rows[row][column].as_deref()
   }

   /// The cells one stamp covers with its top-left entry on a cell (empty entries left out).
   pub fn cells_at(&self, corner: Cell) -> impl Iterator<Item = Cell> {
      let area = CellArea::new(corner.x, corner.y, self.w(), self.h());
      area.cells().filter(move |&cell| self.at(corner, cell).is_some())
   }
}

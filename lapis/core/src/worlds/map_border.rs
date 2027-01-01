//! A map's border: one repeating pattern per tile layer, shown wherever the map is unpainted.

use super::format::{Cell, CellArea, MAX_BORDER_SIZE};
use super::stamp::Stamp;
use super::{map_cells, map_dictionary, map_layers};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// A copy of a map's border to work on; [`MapBorder::store`] writes it back.
pub struct MapBorder {
   /// Pattern width, metatiles.
   pub w: i32,
   /// Pattern height, metatiles.
   pub h: i32,
   /// Columns the pattern is shifted by.
   pub phase_x: i32,
   /// Rows the pattern is shifted by.
   pub phase_y: i32,
   /// Per tile layer, w * h dictionary indices, rows first (none: the layer shows nothing there).
   pub patterns: Vec<Vec<Option<usize>>>,
}

fn pair(values: Option<&Json>, missing: i32) -> (i32, i32) {
   match values.and_then(Json::as_array).map(Vec::as_slice) {
      Some([Json::Integer(first), Json::Integer(second), ..]) => (*first as i32, *second as i32),
      _ => (missing, missing),
   }
}

impl MapBorder {
   /// Reads a map's border.
   pub fn of(map: &Json) -> Self {
      let border = map.get("border");
      let (w, h) = pair(border.and_then(|b| b.get("size")), 1);
      let (phase_x, phase_y) = pair(border.and_then(|b| b.get("phase")), 0);
      let (w, h) = (w.max(1), h.max(1));
      let stored = border.map_or(&[][..], |b| b.entries("layers"));

      let patterns = (0..map_layers::count(map))
         .map(|layer| {
            let cells = stored.get(layer).and_then(Json::as_array);
            (0..(w * h) as usize)
               .map(|i| map_cells::index(cells?.get(i)?))
               .collect()
         })
         .collect();

      Self {
         w,
         h,
         phase_x,
         phase_y,
         patterns,
      }
   }

   /// The border's cells.
   pub fn area(&self) -> CellArea {
      CellArea::new(0, 0, self.w, self.h)
   }

   /// The position in a pattern that a map cell shows.
   pub fn position_at(&self, cell: Cell) -> usize {
      let row = (cell.y + self.phase_y).rem_euclid(self.h);
      let column = (cell.x + self.phase_x).rem_euclid(self.w);
      (row * self.w + column) as usize
   }

   /// Writes the border into a map.
   pub fn store(&self, map: &mut Json) {
      let layers = self
         .patterns
         .iter()
         .map(|pattern| Json::array(pattern.iter().copied()));
      let mut border = Json::object([
         ("size", Json::array([self.w, self.h])),
         ("layers", Json::array(layers)),
      ]);

      if (self.phase_x, self.phase_y) != (0, 0) {
         border.set(
            "phase",
            Json::array([self.phase_x.rem_euclid(self.w), self.phase_y.rem_euclid(self.h)]),
         );
      }

      map.set("border", border);
   }
}

/// Changes the border's size, keeping the cells that still fit; new cells are empty.
pub fn resize(map: &mut Json, new_w: i64, new_h: i64) -> Outcome<()> {
   let allowed = 1..=MAX_BORDER_SIZE;

   if !allowed.contains(&new_w) || !allowed.contains(&new_h) {
      refuse!("the border is 1-{MAX_BORDER_SIZE} x 1-{MAX_BORDER_SIZE} metatiles");
   }

   let old = MapBorder::of(map);
   let area = CellArea::new(0, 0, new_w as i32, new_h as i32);
   let kept = |pattern: &Vec<Option<usize>>| {
      area
         .cells()
         .map(|c| {
            if old.area().contains(c) {
               pattern[(c.y * old.w + c.x) as usize]
            } else {
               None
            }
         })
         .collect()
   };

   let patterns = old.patterns.iter().map(kept).collect();
   MapBorder {
      w: area.w,
      h: area.h,
      phase_x: old.phase_x,
      phase_y: old.phase_y,
      patterns,
   }
   .store(map);
   map_dictionary::compact(map)
}

/// Paints border cells of a layer from a stamp repeated from an anchor (its empty entries paint nothing). Cells
/// outside the pattern are left out.
pub fn paint(
   map: &mut Json,
   layer: usize,
   cells: &[Cell],
   stamp: &Stamp,
   anchor: Cell,
   metatiles: map_dictionary::MetatileNames,
) -> Outcome<()> {
   change(map, layer, cells, |map, cell, old| match stamp.at(anchor, cell) {
      Some(name) => map_dictionary::index_of(map, name, metatiles).map(Some),
      None => Ok(old),
   })
}

/// Clears border cells of a layer.
pub fn clear(map: &mut Json, layer: usize, cells: &[Cell]) -> Outcome<()> {
   change(map, layer, cells, |_, _, _| Ok(None))
}

fn change(
   map: &mut Json,
   layer: usize,
   cells: &[Cell],
   mut entry: impl FnMut(&mut Json, Cell, Option<usize>) -> Outcome<Option<usize>>,
) -> Outcome<()> {
   map_layers::check_layer(map, layer)?;
   let mut border = MapBorder::of(map);

   for &cell in cells
      .iter()
      .filter(|&&cell| border.area().contains(cell))
      .collect::<Vec<_>>()
   {
      let position = (cell.y * border.w + cell.x) as usize;
      border.patterns[layer][position] = entry(map, cell, border.patterns[layer][position])?;
   }

   border.store(map);
   map_dictionary::compact(map)
}

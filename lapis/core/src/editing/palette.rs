//! Where the palette's pictures go.

use crate::drawing::METATILE;
use crate::worlds::format::{Cell, CellArea};
use crate::worlds::stamp::Stamp;

/// A tileset's metatiles in the palette.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteSection {
   /// The tileset.
   pub tileset: String,
   /// Its metatiles as "tileset/metatile", in order.
   pub names: Vec<String>,
}

/// A place in the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PalettePlace {
   /// Section index.
   pub section: usize,
   /// Column and row inside it.
   pub cell: Cell,
}

/// Pixels per picture.
pub const PICTURE: i32 = (METATILE + METATILE) as i32;

/// Pixels between pictures.
const GAP: i32 = 1;

/// Pixels between tilesets.
const SECTION_GAP: i32 = 6;

/// Pixels from one picture to the next.
const STEP: i32 = PICTURE + GAP;

/// Where the palette's pictures go at a width: a grid one pixel apart, each tileset starting a new row.
#[derive(Default)]
pub struct PaletteLayout {
   sections: Vec<PaletteSection>,
   tops: Vec<i32>,
   columns: i32,
   height: i32,
}

impl PaletteLayout {
   /// Lays the palette out.
   pub fn new(sections: &[PaletteSection], width: i32) -> Self {
      let columns = ((width - GAP) / STEP).max(1);
      let mut tops = Vec::new();
      let mut y = GAP;

      for section in sections {
         let rows = (section.names.len() as i32 + columns - 1) / columns;
         tops.push(y);
         y += if rows == 0 { 0 } else { rows * STEP + SECTION_GAP };
      }

      Self {
         sections: sections.to_vec(),
         tops,
         columns,
         height: y.max(STEP + GAP),
      }
   }

   /// Pixels the whole palette is high.
   pub fn height(&self) -> i32 {
      self.height
   }

   /// How many pictures an arrow key goes on by; nothing for other keys.
   pub fn step_of(&self, key: &str) -> Option<isize> {
      let columns = self.columns as isize;

      match key {
         "Left" => Some(-1),
         "Right" => Some(1),
         "Up" => Some(-columns),
         "Down" => Some(columns),
         _ => None,
      }
   }

   /// Where a metatile is.
   pub fn place_of(&self, name: &str) -> Option<PalettePlace> {
      self.sections.iter().enumerate().find_map(|(section, shown)| {
         let index = shown.names.iter().position(|own| own == name)? as i32;
         Some(PalettePlace {
            section,
            cell: Cell::new(index % self.columns, index / self.columns),
         })
      })
   }

   /// Every picture's metatile with its top-left pixel.
   pub fn pictures(&self) -> impl Iterator<Item = (&str, i32, i32)> {
      self
         .sections
         .iter()
         .zip(&self.tops)
         .flat_map(move |(section, top)| {
            section.names.iter().enumerate().map(move |(i, name)| {
               let (column, row) = (i as i32 % self.columns, i as i32 / self.columns);
               (name.as_str(), GAP + column * STEP, top + row * STEP)
            })
         })
   }

   /// The corner of a metatile's picture, in pixels.
   pub fn corner_of(&self, name: &str) -> Option<(f64, f64)> {
      let (_, x, y) = self.pictures().find(|(own, ..)| *own == name)?;
      Some((f64::from(x), f64::from(y)))
   }

   /// The place under a pixel; nothing between and beside pictures.
   pub fn place_at(&self, x: i32, y: i32) -> Option<PalettePlace> {
      let section = self.tops.iter().rposition(|&top| y >= top)?;
      let column = (x - GAP).div_euclid(STEP);

      if !(0..self.columns).contains(&column) {
         return None;
      }

      let place = PalettePlace {
         section,
         cell: Cell::new(column, (y - self.tops[section]) / STEP),
      };
      self.name_at(place).map(|_| place)
   }

   /// The metatile at a place; nothing past the tileset's end.
   pub fn name_at(&self, place: PalettePlace) -> Option<&str> {
      let index = usize::try_from(place.cell.y * self.columns + place.cell.x).ok()?;
      self
         .sections
         .get(place.section)?
         .names
         .get(index)
         .map(String::as_str)
   }

   /// The metatiles between two places of one tileset as a stamp; nothing across tilesets.
   pub fn stamp_between(&self, a: PalettePlace, b: PalettePlace) -> Option<Stamp> {
      if a.section != b.section {
         return None;
      }

      let area = CellArea::between(a.cell, b.cell);
      let name = |x, y| {
         self
            .name_at(PalettePlace {
               section: a.section,
               cell: Cell::new(x, y),
            })
            .map(str::to_string)
      };
      let rows = (area.y..area.y + area.h).map(|y| (area.x..area.x + area.w).map(|x| name(x, y)).collect());
      Stamp::new(rows.collect()).ok()
   }
}

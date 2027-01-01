//! The type chart as a picture: rows attack, columns defend; a cell shows its tier.

use crate::battle::BattleProject;
use crate::battle::Kind;
use crate::battle::chart::{TierEffect, TierLook};
use crate::compilers::PixelImage;
use crate::json::{Json, plain};
use crate::studio::canvas::{Button, Canvas, Draw, Paint, Pointer, Rect};

/// Size of a cell, pixels.
const CELL: (f64, f64) = (44.0, 24.0);

/// Width of the names on the left, pixels.
const NAMES_WIDTH: f64 = 110.0;

/// Where a text starts in its cell.
const TEXT_AT: (f64, f64) = (4.0, 6.0);

/// The most letters of a column's title and of a cell.
const HEADER_LETTERS: usize = 5;
const CELL_LETTERS: usize = 4;

const PAPER: Paint = Paint(0xFFFF_FFFF);
const HEADER: Paint = Paint(0xFFE4_E4E8);
const LINE: Paint = Paint(0xFFC0_C0C8);
const INK: Paint = Paint(0xFF20_2020);
const HOVERED: Paint = Paint(0xFF30_60D0);

/// The shades of tiers without one of their own.
const ZERO_SHADE: &str = "#c0c0c0";
const KNOCKOUT_SHADE: &str = "#f0a0f0";
const ABOVE_SHADES: [&str; 3] = ["#bfe8bf", "#8fd88f", "#60c060"];
const BELOW_SHADES: [&str; 3] = ["#f0d0c0", "#e8b0a0", "#d89080"];

/// What a cell says of a tier: its first letters, and nothing for the usual one.
pub fn tier_text(tier: &str, usual: Option<&str>) -> String {
   if Some(tier) == usual {
      String::new()
   } else {
      tier.chars().take(CELL_LETTERS).collect()
   }
}

/// The shade behind a tier, as "#rrggbb"; nothing for one that changes nothing.
pub fn tier_shade(tier: &TierLook) -> Option<String> {
   if tier.shade.is_some() {
      return tier.shade.clone();
   }

   let step = |shades: [&'static str; 3], steps: usize| shades[steps.clamp(1, shades.len()) - 1];
   let shade = match tier.effect {
      TierEffect::Neutral => return None,
      TierEffect::Zero => ZERO_SHADE,
      TierEffect::Knockout => KNOCKOUT_SHADE,
      TierEffect::Above(steps) => step(ABOVE_SHADES, steps),
      TierEffect::Below(steps) => step(BELOW_SHADES, steps),
   };
   Some(shade.to_string())
}

/// A cell of the chart.
#[derive(Clone, Debug, PartialEq)]
struct Cell {
   text: String,
   tier: String,
   shade: Option<Paint>,
}

/// The attacker's place, the defender's, and the steps to go along the tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
   /// The attacking type's place in the list.
   pub attacker: usize,
   /// The defending type's place in the list.
   pub defender: usize,
   /// 1 for the next tier, -1 for the one before.
   pub distance: isize,
}

impl Step {
   /// Whether the main mouse button asked for it.
   pub fn is_main_button(self) -> bool {
      self.distance > 0
   }
}

/// The chart.
#[derive(Default)]
pub struct ChartView {
   names: Vec<String>,
   /// A row per attacker.
   cells: Vec<Vec<Cell>>,
   hovered: Option<(usize, usize)>,
   step: Option<Step>,
   damaged: bool,
}

impl ChartView {
   /// Reads the chart of a battle.
   pub fn read(&mut self, project: &BattleProject) {
      let names = project.names(Kind::Types);
      let looks = project.tier_looks();
      let usual = project.default_tier();
      let cell = |attacker: &str, defender: &str| {
         let tier = plain(&project.matchup(attacker, defender));
         let look = looks.iter().find(|look| look.name == tier);
         let shade = look.and_then(tier_shade).map(Json::from);
         Cell {
            text: tier_text(&tier, usual.as_deref()),
            shade: shade.map(|shade| Paint::of_manifest(Some(&shade))),
            tier,
         }
      };
      let row = |attacker: &String| names.iter().map(|defender| cell(attacker, defender)).collect();
      let cells: Vec<Vec<Cell>> = names.iter().map(row).collect();

      if cells != self.cells || names != self.names {
         self.cells = cells;
         self.names = names;
         self.damaged = true;
      }
   }

   /// What the pointer is over, in words.
   pub fn hovered_text(&self) -> String {
      let Some((attacker, defender)) = self.hovered else {
         return String::new();
      };
      let tier = self.cells.get(attacker).and_then(|row| row.get(defender));
      tier.map_or(String::new(), |cell| {
         format!(
            "{} attacking {}: {}",
            self.names[attacker], self.names[defender], cell.tier
         )
      })
   }

   /// The step a click asked for, once.
   pub fn take_step(&mut self) -> Option<Step> {
      self.step.take()
   }

   fn cell_at(&self, x: f64, y: f64) -> Option<(usize, usize)> {
      let (column, row) = ((x - NAMES_WIDTH) / CELL.0, (y - CELL.1) / CELL.1);
      let count = self.names.len() as f64;
      let is_inside = |place: f64| (0.0..count).contains(&place);
      (is_inside(column) && is_inside(row)).then_some((row as usize, column as usize))
   }

   fn place(row: usize, column: usize) -> Rect {
      Rect::new(
         NAMES_WIDTH + column as f64 * CELL.0,
         (row + 1) as f64 * CELL.1,
         CELL.0,
         CELL.1,
      )
   }

   fn whole(&self) -> Rect {
      let count = self.names.len() as f64;
      Rect::new(
         0.0,
         0.0,
         NAMES_WIDTH + count * CELL.0 + 1.0,
         (count + 1.0) * CELL.1 + 1.0,
      )
   }
}

/// A text in its cell.
fn text_in(at: Rect, text: &str) -> Draw {
   Draw::text(at.x + TEXT_AT.0, at.y + TEXT_AT.1, text, INK)
}

impl Canvas for ChartView {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      let whole = self.whole();
      (whole.w, whole.h)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let whole = self.whole();
      let mut out = vec![
         Draw::fill(whole, PAPER),
         Draw::fill(Rect::new(0.0, 0.0, whole.w, CELL.1), HEADER),
         Draw::fill(Rect::new(0.0, 0.0, NAMES_WIDTH, whole.h), HEADER),
      ];

      for (at, name) in self.names.iter().enumerate() {
         let above = Rect {
            y: 0.0,
            ..Self::place(0, at)
         };
         let title: String = name.chars().take(HEADER_LETTERS).collect();
         out.push(text_in(above, &title));
         let left = Rect {
            x: 0.0,
            ..Self::place(at, 0)
         };
         out.push(text_in(left, name));
      }

      for (row, cells) in self.cells.iter().enumerate() {
         for (column, cell) in cells.iter().enumerate() {
            let at = Self::place(row, column);

            if !at.touches(region) {
               continue;
            }

            out.extend(cell.shade.map(|shade| Draw::fill(at, shade)));
            out.push(Draw::frame(at, LINE));
            out.push(text_in(at, &cell.text));
         }
      }

      out.extend(
         self
            .hovered
            .map(|(row, column)| Draw::frame(Self::place(row, column), HOVERED)),
      );
      out
   }

   fn pointer(&mut self, event: Pointer) {
      let hovered = match event {
         Pointer::Press(button, x, y) => {
            let cell = self.cell_at(x, y);
            self.step = cell.map(|(attacker, defender)| Step {
               attacker,
               defender,
               distance: if button == Button::Left { 1 } else { -1 },
            });
            cell
         }
         Pointer::Double(x, y) | Pointer::Move(x, y) => self.cell_at(x, y),
         Pointer::Leave | Pointer::Cancel => None,
         Pointer::Release => return,
      };

      if hovered != self.hovered {
         self.hovered = hovered;
         self.damaged = true;
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      std::mem::take(&mut self.damaged).then(|| self.whole())
   }
}

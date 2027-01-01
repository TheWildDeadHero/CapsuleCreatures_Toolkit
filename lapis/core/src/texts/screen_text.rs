//! The screen as the engine's fixed-width text layer shows it, for previews of texts and credits.

use super::code_pages::{Glyphs, cells};
use super::drawing::Canvas;
use super::text_assets::CreditsPage;
use crate::compilers::colors::{Color5, Rgb};
use crate::compilers::text_encoder::CodePage;

/// Pixels across the screen.
pub const SCREEN_WIDTH: usize = 240;

/// Pixels down the screen.
pub const SCREEN_HEIGHT: usize = 160;

/// Pixels per side of a cell.
const CELL: i64 = 8;

/// Cells across a text layer.
const LAYER_COLUMNS: i64 = 32;

/// The ink of each text style.
const STYLE_INK: [Color5; 4] = [
   Color5([31, 31, 31]),
   Color5([31, 28, 8]),
   Color5([12, 28, 31]),
   Color5([31, 16, 24]),
];

/// The glyphs' shadow.
const SHADOW: Color5 = Color5([2, 3, 8]);

/// The inside of the text box.
const BOX_FILL: Color5 = Color5([3, 5, 12]);

/// The text box's frame.
const BOX_FRAME: Color5 = Color5([26, 28, 31]);

/// What is behind everything.
pub const BACKDROP: Rgb = [0; 3];

/// Row of a credits page's heading.
const CREDITS_HEAD_ROW: i64 = 14;

/// First row of a credits page's names.
const CREDITS_NAMES_ROW: i64 = 16;

/// Column the credits are centered on.
const CREDITS_CENTER: i64 = 15;

/// The text box: left, top, width and height in cells.
const BOX: [i64; 4] = [0, 14, 30, 6];

/// Columns between the box's edge and its text.
const BOX_TEXT_COLUMN: i64 = 2;

/// Shown for a character the page lacks.
const FALLBACK: &str = "?";

/// A glyph's pixel value for ink.
const INK: u8 = 1;

/// A glyph's pixel value for shadow.
const GLYPH_SHADOW: u8 = 2;

/// Where a text begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
   /// Column.
   pub column: i64,
   /// Row.
   pub row: i64,
   /// Whether lines are centered on the column.
   pub is_centered: bool,
}

/// How a text is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct TextLook {
   style: usize,
   /// Whether glyphs hide what is behind them.
   is_opaque: bool,
}

/// A game's fixed-width font with the page that names its glyphs.
#[derive(Clone, Copy)]
pub struct ScreenFont<'a> {
   /// The code page.
   pub page: &'a CodePage,
   /// Glyphs by code.
   pub glyphs: &'a Glyphs,
}

impl ScreenFont<'_> {
   /// The codes of a line's cells; "?" for what the page lacks.
   fn codes(self, line: &str) -> Vec<Option<u8>> {
      let fallback = self
         .page
         .codes_of(FALLBACK)
         .and_then(|codes| codes.first().copied());
      cells(self.page, line)
         .into_iter()
         .map(|code| code.or(fallback))
         .collect()
   }

   fn draw(self, screen: &mut Canvas, column: i64, row: i64, code: u8, look: TextLook) {
      let Some(glyph) = self.glyphs.get(&code) else {
         return;
      };
      let pixels = (0..)
         .zip(glyph)
         .flat_map(|(y, row)| (0..).zip(row).map(move |(x, value)| (x, y, *value)));

      for (x, y, value) in pixels {
         let color = match value {
            INK => STYLE_INK[look.style],
            GLYPH_SHADOW => SHADOW,
            0 if !look.is_opaque => continue,
            _ => BOX_FILL,
         };
         screen.put(column * CELL + x, row * CELL + y, color.expanded());
      }
   }

   fn write(self, screen: &mut Canvas, at: Anchor, text: &str, look: TextLook, end_column: i64) {
      for (row, line) in (at.row..).zip(text.split('\n')) {
         let codes = self.codes(line);
         let shift = if at.is_centered { codes.len() as i64 / 2 } else { 0 };
         let start = (at.column - shift).max(0);

         for (column, code) in (start..end_column).zip(codes) {
            if let Some(code) = code {
               self.draw(screen, column, row, code, look);
            }
         }
      }
   }
}

fn screen() -> Canvas {
   Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT, BACKDROP)
}

/// Where a layer's text begins when nothing else is said.
pub const LAYER_CORNER: Anchor = Anchor {
   column: 1,
   row: 1,
   is_centered: false,
};

/// The middle of the screen.
pub const LAYER_CENTER: Anchor = Anchor {
   column: 15,
   row: 8,
   is_centered: true,
};

/// A text as a layer of the screen shows it.
pub fn text_layer(font: ScreenFont, text: &str, at: Anchor) -> Canvas {
   let mut screen = screen();
   font.write(&mut screen, at, text, TextLook::default(), LAYER_COLUMNS);
   screen
}

/// A text in the engine's own text box.
pub fn text_box(font: ScreenFont, text: &str) -> Canvas {
   let mut screen = screen();
   let [left, top, width, _] = BOX;
   let [x, y, w, h] = BOX.map(|cells| cells * CELL);
   let frame = BOX_FRAME.expanded();
   screen.fill(x, y, w, h, frame);
   screen.fill(x + 1, y + 1, w - 2, h - 2, BOX_FILL.expanded());
   let at = Anchor {
      column: left + BOX_TEXT_COLUMN,
      row: top + 1,
      is_centered: false,
   };
   let look = TextLook {
      style: 0,
      is_opaque: true,
   };
   font.write(&mut screen, at, text, look, left + width - 1);
   screen
}

/// A page of the credits.
pub fn credits_page(font: ScreenFont, page: &CreditsPage) -> Canvas {
   let mut screen = screen();
   let on_row = |row: i64| Anchor {
      column: CREDITS_CENTER,
      row,
      is_centered: true,
   };
   let heading = TextLook {
      style: 1,
      is_opaque: false,
   };
   font.write(
      &mut screen,
      on_row(CREDITS_HEAD_ROW),
      &page.heading,
      heading,
      LAYER_COLUMNS,
   );
   font.write(
      &mut screen,
      on_row(CREDITS_NAMES_ROW),
      &page.names,
      TextLook::default(),
      LAYER_COLUMNS,
   );
   screen
}

//! Two objects on a screen, the one the draw order rule puts in front over the other.

use crate::compilers::PixelImage;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::studio::canvas::{Canvas, Draw, Paint, Pointer, Rect};
use crate::worlds::draw_order::{self, Sprite};

/// Screen pixels per pixel of the picture.
const ZOOM: f64 = 2.0;

/// The console's screen, pixels.
const SCREEN: (f64, f64) = (240.0, 160.0);

/// Pixels per cell.
const CELL: i64 = 16;

/// The rows of cells an object may stand on.
pub const SCREEN_ROWS: i64 = 10;

/// Size of an object, pixels.
const SPRITE: (f64, f64) = (16.0, 32.0);

/// Left edges of the two objects: they overlap.
const LEFT_EDGES: [f64; 2] = [104.0, 112.0];

/// Where the letter stands in an object.
const LETTER: (f64, f64) = (4.0, 10.0);

/// Height of the letter.
const LETTER_HEIGHT: f64 = 10.0;

const GROUND: Paint = Paint(0xFF58_A838);
const ROW_LINE: Paint = Paint(0xFF30_3030);
const OUTLINE: Paint = Paint(0xFF20_2020);
const COLORS: [Paint; 2] = [Paint(0xFF40_68E0), Paint(0xFFE8_9030)];
const NAMES: [&str; 2] = ["A", "B"];

/// Where an object stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stand {
   /// The row of cells its feet are on.
   pub row: i64,
   /// Its elevation.
   pub elevation: i64,
}

/// The picture of the two objects.
pub struct OrderView {
   /// Where they stand.
   pub stands: [Stand; 2],
   /// The objects, front first, or why the rule does not say.
   order: Outcome<Vec<Sprite>>,
   damaged: bool,
}

impl Default for OrderView {
   fn default() -> Self {
      Self {
         stands: [Stand { row: 6, elevation: 3 }, Stand { row: 5, elevation: 3 }],
         order: Err(StudioError::new("")),
         damaged: true,
      }
   }
}

impl OrderView {
   /// Sorts the objects by the world's rule.
   pub fn read(&mut self, world: &Json) {
      self.damaged = true;
      self.order = draw_order::compiled(&draw_order::rule(world)).map(|rule| {
         let sprite = |(stand, name): (&Stand, &str)| {
            Sprite::new(world, &rule, name, (stand.row + 1) * CELL, stand.elevation)
         };
         let mut sprites: Vec<Sprite> = self.stands.iter().zip(NAMES).map(sprite).collect();
         draw_order::sort(&mut sprites);
         sprites
      });
   }

   /// Says which is in front, and why.
   pub fn verdict(&self) -> Outcome<String> {
      let order = self.order.as_ref().map_err(Clone::clone)?;
      let [front, back] = order.as_slice() else {
         return Ok(String::new());
      };
      Ok(format!(
         "{} is in front: sort key {} (priority {}, sub-priority {}) against {} of {} (priority {}, sub-priority \
          {}); lower draws in front, a tie goes to the lower edge.",
         front.name,
         front.key(),
         front.priority,
         front.place,
         back.key(),
         back.name,
         back.priority,
         back.place
      ))
   }

   fn draw_sprite(&self, sprite: &Sprite, out: &mut Vec<Draw>) {
      let which = usize::from(sprite.name == NAMES[1]);
      let top = sprite.bottom as f64 - SPRITE.1;
      let scaled = |x: f64, y: f64, w: f64, h: f64| Rect::new(x * ZOOM, y * ZOOM, w * ZOOM, h * ZOOM);
      let at = scaled(LEFT_EDGES[which], top, SPRITE.0, SPRITE.1);
      out.push(Draw::fill(at, COLORS[which]));
      out.push(Draw::frame(at, OUTLINE));
      out.push(Draw::sized_text(
         (LEFT_EDGES[which] + LETTER.0) * ZOOM,
         (top + LETTER.1) * ZOOM,
         LETTER_HEIGHT * ZOOM,
         &sprite.name,
         OUTLINE,
      ));
   }
}

impl Canvas for OrderView {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      (SCREEN.0 * ZOOM, SCREEN.1 * ZOOM)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&PixelImage::default(), 0);
   }

   fn draw(&self, _region: Rect) -> Vec<Draw> {
      let (w, h) = (SCREEN.0 * ZOOM, SCREEN.1 * ZOOM);
      let mut out = vec![Draw::fill(Rect::new(0.0, 0.0, w, h), GROUND)];
      out.extend((0..SCREEN_ROWS).map(|row| {
         let y = (row * CELL) as f64 * ZOOM;
         Draw::line(Rect::new(0.0, y, w, 0.0), ROW_LINE)
      }));

      for sprite in self.order.iter().flatten().rev() {
         self.draw_sprite(sprite, &mut out);
      }

      out
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn take_damage(&mut self) -> Option<Rect> {
      let whole = Rect::new(0.0, 0.0, SCREEN.0 * ZOOM, SCREEN.1 * ZOOM);
      std::mem::take(&mut self.damaged).then_some(whole)
   }
}

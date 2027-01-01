//! Pictures that take the mouse, as data: a canvas says what to draw where, and each application draws it with its
//! toolkit's painter.

use crate::compilers::PixelImage;
use crate::compilers::colors::parse_rgb;
use crate::json::Json;

/// A place or size on a canvas, in pixels at 100 percent screen scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
   /// Left edge.
   pub x: f64,
   /// Top edge.
   pub y: f64,
   /// Width.
   pub w: f64,
   /// Height.
   pub h: f64,
}

impl Rect {
   /// A rectangle by its corner and size.
   pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
      Self { x, y, w, h }
   }

   /// Right edge.
   pub fn right(self) -> f64 {
      self.x + self.w
   }

   /// Bottom edge.
   pub fn bottom(self) -> f64 {
      self.y + self.h
   }

   /// The rectangle with a margin added on every side.
   pub fn grown(self, margin: f64) -> Self {
      Self::new(
         self.x - margin,
         self.y - margin,
         self.w + margin + margin,
         self.h + margin + margin,
      )
   }

   /// The smallest rectangle holding both.
   pub fn joined(self, other: Self) -> Self {
      let (x, y) = (self.x.min(other.x), self.y.min(other.y));
      Self::new(
         x,
         y,
         self.right().max(other.right()) - x,
         self.bottom().max(other.bottom()) - y,
      )
   }

   /// Whether the rectangles share a point.
   pub fn touches(self, other: Self) -> bool {
      self.x <= other.right()
         && other.x <= self.right()
         && self.y <= other.bottom()
         && other.y <= self.bottom()
   }
}

/// A color with opacity, as 0xAARRGGBB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paint(pub u32);

impl Paint {
   /// A color of its parts and its opacity.
   pub const fn of(red: u8, green: u8, blue: u8, opacity: u8) -> Self {
      Self(u32::from_be_bytes([opacity, red, green, blue]))
   }

   /// The color of a manifest ("#rrggbb"); black when it is broken.
   pub fn of_manifest(text: Option<&Json>) -> Self {
      const OPAQUE_BLACK: u32 = 0xFF00_0000;
      let [r, g, b] = text
         .and_then(Json::as_text)
         .and_then(parse_rgb)
         .unwrap_or_default();
      Self(OPAQUE_BLACK | u32::from_be_bytes([0, r, g, b]))
   }
}

/// What a [`Draw`] puts on the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawKind {
   /// A filled rectangle.
   Fill,
   /// A part of the canvas's sheet, scaled without smoothing.
   Picture,
   /// A line one pixel wide from the corner to the opposite one.
   Line,
   /// A rectangle's outline.
   Frame,
   /// A rectangle's outline in dashes.
   Dashes,
   /// Text from the corner on; small, or as high as its place.
   Text,
}

/// One thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
   /// What it is.
   pub kind: DrawKind,
   /// Where it goes.
   pub at: Rect,
   /// The part of the sheet to show, for a picture.
   pub source: Rect,
   /// Its color, for everything but a picture.
   pub paint: Paint,
   /// A picture's opacity (1: hides what is behind it).
   pub opacity: f64,
   /// The text.
   pub text: String,
}

impl Draw {
   fn shape(kind: DrawKind, at: Rect, paint: Paint) -> Self {
      Self {
         kind,
         at,
         source: Rect::default(),
         paint,
         opacity: 1.0,
         text: String::new(),
      }
   }

   /// A filled rectangle.
   pub fn fill(at: Rect, paint: Paint) -> Self {
      Self::shape(DrawKind::Fill, at, paint)
   }

   /// A rectangle's outline.
   pub fn frame(at: Rect, paint: Paint) -> Self {
      Self::shape(DrawKind::Frame, at, paint)
   }

   /// A rectangle's outline in dashes.
   pub fn dashes(at: Rect, paint: Paint) -> Self {
      Self::shape(DrawKind::Dashes, at, paint)
   }

   /// A line from the corner to the opposite one.
   pub fn line(at: Rect, paint: Paint) -> Self {
      Self::shape(DrawKind::Line, at, paint)
   }

   /// Text of a height in pixels.
   pub fn sized_text(x: f64, y: f64, height: f64, text: impl Into<String>, paint: Paint) -> Self {
      Self {
         at: Rect::new(x, y, 0.0, height),
         ..Self::text(x, y, text, paint)
      }
   }

   /// Small text.
   pub fn text(x: f64, y: f64, text: impl Into<String>, paint: Paint) -> Self {
      Self {
         text: text.into(),
         ..Self::shape(DrawKind::Text, Rect::new(x, y, 0.0, 0.0), paint)
      }
   }

   /// A part of the sheet.
   pub fn picture(at: Rect, source: Rect, opacity: f64) -> Self {
      Self {
         source,
         opacity,
         ..Self::shape(DrawKind::Picture, at, Paint::default())
      }
   }
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
   /// The left one.
   Left,
   /// The right one.
   Right,
}

/// What the mouse did on a canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pointer {
   /// A button went down at a place.
   Press(Button, f64, f64),
   /// The left button was double-clicked at a place (the press before it came too).
   Double(f64, f64),
   /// The pointer moved to a place.
   Move(f64, f64),
   /// The button went up.
   Release,
   /// The pointer left the canvas.
   Leave,
   /// The desktop took the mouse away: the drag is dropped.
   Cancel,
}

/// How a view has to scroll after its canvas changed, so that what the user looks at stays in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scroll {
   /// By a number of pixels.
   By(f64, f64),
   /// Everything grew by a factor: the middle of the view stays in place.
   Scale(f64),
}

/// A picture that takes the mouse.
pub trait Canvas {
   /// Its size in a view of a width.
   fn size(&mut self, view_width: f64) -> (f64, f64);

   /// The picture other pictures are cut from, and a number that changes with it.
   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64));

   /// What to draw in a part of it, back to front.
   fn draw(&self, region: Rect) -> Vec<Draw>;

   /// Tells whether Shift is held; it comes before the press it counts for.
   fn hold_shift(&mut self, _held: bool) {}

   /// Takes a mouse event.
   fn pointer(&mut self, event: Pointer);

   /// Takes a key pressed while the canvas has the focus, as "Left", "Delete" or "Ctrl+C". Tells whether it used it.
   fn key(&mut self, _key: &str) -> bool {
      false
   }

   /// What a drag that leaves the canvas carries to the page's other canvases, as the picture beside the pointer.
   /// Nothing: the drag stays here. Once it gave a picture, the canvas hears nothing more of the drag.
   fn carried(&mut self) -> Option<PixelImage> {
      None
   }

   /// What another canvas of the page carries is over a place here. Tells whether it can be dropped.
   fn carry_over(&mut self, _x: f64, _y: f64) -> bool {
      false
   }

   /// What was over a place here went on, or was dropped elsewhere.
   fn carry_away(&mut self) {}

   /// Takes what another canvas of the page carried, at a place.
   fn drop_carried(&mut self, _x: f64, _y: f64) {}

   /// Zooms in (above 0) or out by a step.
   fn zoom(&mut self, _step: i32) {}

   /// The part to draw again since the last call, if any.
   fn take_damage(&mut self) -> Option<Rect>;

   /// The part that has to be in view since the last call, such as what a key went to.
   fn take_wanted(&mut self) -> Option<Rect> {
      None
   }

   /// How to scroll since the last call.
   fn take_scroll(&mut self) -> Option<Scroll> {
      None
   }
}

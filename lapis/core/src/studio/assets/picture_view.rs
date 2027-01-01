//! A picture enlarged on a canvas, with frames and texts over it, that tells which of its pixels the mouse is on.

use crate::compilers::PixelImage;
use crate::compilers::colors::Rgb;
use crate::compilers::pixel_image::{OPAQUE, RGBA_BYTES};
use crate::studio::canvas::{Button, Draw, Paint, Pointer, Rect};

/// Size of the view without a picture, screen pixels.
const EMPTY_SIZE: f64 = 0.0;

/// Side of the squares behind what is see-through, screen pixels.
const SQUARE: usize = 8;

/// The colors of the squares.
const SQUARE_COLORS: [Rgb; 2] = [[110; 3], [160; 3]];

/// Most screen pixels per pixel.
const MAX_ZOOM: usize = 24;

/// A part of the picture, in its pixels: left, top, width and height.
pub type Area = (i64, i64, i64, i64);

/// Something over the picture.
#[derive(Clone, Debug, PartialEq)]
pub enum Over {
   /// A frame around an area.
   Frame(Area, Paint),
   /// An area with a color over it.
   Fill(Area, Paint),
   /// A line from a pixel's corner, so far right and down.
   Line(Area, Paint),
   /// A text from a pixel's corner on.
   Text(i64, i64, String, Paint),
}

/// What the mouse did, at a pixel of the picture. Pixels beside it count too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
   /// A button went down.
   Press(Button, i64, i64),
   /// The mouse moved with the button down.
   Drag(Button, i64, i64),
   /// The button went up.
   Release,
   /// The desktop took the mouse away.
   Cancel,
   /// The left button was double-clicked.
   Double(i64, i64),
   /// The mouse moved without a button.
   Hover(i64, i64),
   /// The mouse left.
   Leave,
}

/// The view's state.
#[derive(Default)]
pub struct PictureView {
   /// The picture without see-through pixels.
   image: PixelImage,
   /// Changes with the picture.
   number: u64,
   /// Screen pixels per pixel.
   zoom: usize,
   /// Columns and rows of an area of one color, which has no picture of its size.
   area: Option<(usize, usize)>,
   over: Vec<Over>,
   held: Option<Button>,
   is_damaged: bool,
}

/// Puts gray squares behind the pixels one can see through.
fn on_squares(mut image: PixelImage, zoom: usize) -> PixelImage {
   let square = (SQUARE / zoom).max(1);

   for y in 0..image.h {
      for x in 0..image.w {
         let at = (y * image.w + x) * RGBA_BYTES;
         let pixel = &mut image.rgba[at..at + RGBA_BYTES];
         let alpha = u16::from(pixel[RGBA_BYTES - 1]);

         if alpha == u16::from(OPAQUE) {
            continue;
         }

         let back = SQUARE_COLORS[(x / square + y / square) % SQUARE_COLORS.len()];

         for (channel, back) in pixel.iter_mut().zip(back) {
            let mixed = u16::from(*channel) * alpha + u16::from(back) * (u16::from(OPAQUE) - alpha);
            *channel = (mixed / u16::from(OPAQUE)) as u8;
         }

         pixel[RGBA_BYTES - 1] = OPAQUE;
      }
   }

   image
}

impl PictureView {
   /// Shows a picture.
   pub fn show(&mut self, image: Option<PixelImage>, zoom: usize) {
      let zoom = zoom.clamp(1, MAX_ZOOM);
      let image = image.map(|image| on_squares(image, zoom)).unwrap_or_default();

      if zoom != self.zoom || image != self.image || self.area.is_some() {
         self.image = image;
         self.zoom = zoom;
         self.area = None;
         self.number += 1;
         self.is_damaged = true;
      }
   }

   /// Shows an area of one color, to draw things on; it can be far wider than a picture.
   pub fn show_area(&mut self, size: (usize, usize), color: Rgb) {
      let mut image = PixelImage::new(1, 1);
      image.fill(color);

      if self.area != Some(size) || image != self.image {
         self.image = image;
         self.zoom = 1;
         self.area = Some(size);
         self.number += 1;
         self.is_damaged = true;
      }
   }

   /// Shows other things over the picture.
   pub fn show_over(&mut self, over: Vec<Over>) {
      if over != self.over {
         self.over = over;
         self.is_damaged = true;
      }
   }

   /// Whether there is a picture.
   pub fn is_empty(&self) -> bool {
      self.image.w == 0
   }

   /// The picture's columns and rows of pixels.
   pub fn pixels(&self) -> (usize, usize) {
      self.area.unwrap_or((self.image.w, self.image.h))
   }

   /// Its size on the screen.
   pub fn size(&self) -> (f64, f64) {
      if self.is_empty() {
         return (EMPTY_SIZE, EMPTY_SIZE);
      }

      let (w, h) = self.pixels();
      ((w * self.zoom) as f64, (h * self.zoom) as f64)
   }

   /// Its sheet.
   pub fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&self.image, self.number);
   }

   /// What it draws.
   pub fn draw(&self) -> Vec<Draw> {
      if self.is_empty() {
         return Vec::new();
      }

      let (w, h) = self.size();
      let source = Rect::new(0.0, 0.0, self.image.w as f64, self.image.h as f64);
      let mut out = vec![Draw::picture(Rect::new(0.0, 0.0, w, h), source, 1.0)];
      let scaled = |value: i64| value as f64 * self.zoom as f64;
      let place = |(x, y, w, h): Area| Rect::new(scaled(x), scaled(y), scaled(w), scaled(h));
      out.extend(self.over.iter().map(|over| match over {
         Over::Frame(area, paint) => Draw::frame(place(*area), *paint),
         Over::Fill(area, paint) => Draw::fill(place(*area), *paint),
         Over::Line(area, paint) => Draw::line(place(*area), *paint),
         Over::Text(x, y, text, paint) => Draw::text(scaled(*x), scaled(*y), text, *paint),
      }));
      out
   }

   /// Takes a mouse event.
   pub fn pointer(&mut self, event: Pointer) -> Option<Hit> {
      let zoom = self.zoom.max(1) as f64;
      let pixel = |at: f64| (at / zoom).floor() as i64;

      match event {
         Pointer::Press(button, x, y) => {
            self.held = Some(button);
            Some(Hit::Press(button, pixel(x), pixel(y)))
         }
         Pointer::Double(x, y) => Some(Hit::Double(pixel(x), pixel(y))),
         Pointer::Move(x, y) => Some(match self.held {
            Some(button) => Hit::Drag(button, pixel(x), pixel(y)),
            None => Hit::Hover(pixel(x), pixel(y)),
         }),
         Pointer::Release => self.held.take().map(|_| Hit::Release),
         Pointer::Cancel => self.held.take().map(|_| Hit::Cancel),
         Pointer::Leave => Some(Hit::Leave),
      }
   }

   /// Tells whether it has to be drawn again.
   pub fn take_damage(&mut self) -> Option<Rect> {
      let (w, h) = self.size();
      std::mem::take(&mut self.is_damaged).then_some(Rect::new(0.0, 0.0, w, h))
   }
}

/// Swatch side in a strip of colors, pixels.
pub const SWATCH: usize = 14;

/// Space between swatches.
const SWATCH_GAP: usize = 2;

/// Around a swatch.
const SWATCH_EDGE: Rgb = [60; 3];

/// A picture of colors in rows, a frame around each; none is see-through. A click at a pixel is on the swatch of
/// [`swatch_at`].
pub fn swatches(colors: &[Option<Rgb>], columns: usize) -> PixelImage {
   let rows = colors.len().div_ceil(columns);
   let mut image = PixelImage::new(columns * SWATCH, rows * SWATCH);

   for (i, color) in colors.iter().enumerate() {
      let (left, top) = (i % columns * SWATCH, i / columns * SWATCH);
      let side = SWATCH - SWATCH_GAP;

      for y in 0..side {
         for x in 0..side {
            let is_edge = x == 0 || y == 0 || x == side - 1 || y == side - 1;

            if is_edge || (color.is_none() && x == y) {
               image.set(left + x, top + y, SWATCH_EDGE);
            } else if let Some(color) = color {
               image.set(left + x, top + y, *color);
            }
         }
      }
   }

   image
}

/// The swatch at a pixel of a strip.
pub fn swatch_at(x: i64, y: i64, columns: usize, count: usize) -> Option<usize> {
   let place = |at: i64| usize::try_from(at).ok().map(|at| at / SWATCH);
   let (column, row) = (place(x)?, place(y)?);
   let at = row * columns + column;
   (column < columns && at < count).then_some(at)
}

/// The area of a swatch in a strip.
pub fn swatch_area(at: usize, columns: usize) -> Area {
   let side = (SWATCH - SWATCH_GAP) as i64;
   let place = |at: usize| (at * SWATCH) as i64;
   (place(at % columns), place(at / columns), side, side)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn tells_the_pixel_under_the_mouse() {
      let mut view = PictureView::default();
      view.show(Some(PixelImage::new(4, 2)), 4);
      assert_eq!(view.size(), (16.0, 8.0));
      assert!(view.take_damage().is_some());
      assert_eq!(view.pointer(Pointer::Move(5.0, 1.0)), Some(Hit::Hover(1, 0)));
      let press = Pointer::Press(Button::Left, 15.9, 7.0);
      assert_eq!(view.pointer(press), Some(Hit::Press(Button::Left, 3, 1)));
      assert_eq!(
         view.pointer(Pointer::Move(-1.0, 0.0)),
         Some(Hit::Drag(Button::Left, -1, 0))
      );
      assert_eq!(view.pointer(Pointer::Release), Some(Hit::Release));
   }

   #[test]
   fn finds_swatches() {
      assert_eq!(swatches(&[None; 17], 16).h, 2 * SWATCH);
      assert_eq!(swatch_at(15, 15, 16, 32), Some(17));
      assert_eq!(swatch_at(15, 15, 16, 17), None);
   }
}

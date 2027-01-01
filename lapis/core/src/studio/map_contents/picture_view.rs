//! A picture to look at, enlarged.

use crate::compilers::PixelImage;
use crate::studio::canvas::{Canvas, Draw, Pointer, Rect};

/// Shows a picture; nothing without one.
pub struct PictureView {
   image: PixelImage,
   /// Screen pixels per pixel of the picture.
   zoom: f64,
   revision: u64,
   is_damaged: bool,
}

impl PictureView {
   /// A view without a picture yet.
   pub fn new(zoom: f64) -> Self {
      Self {
         image: PixelImage::default(),
         zoom,
         revision: 0,
         is_damaged: true,
      }
   }

   /// Shows another picture.
   pub fn show(&mut self, image: Option<PixelImage>) {
      self.image = image.unwrap_or_default();
      self.revision += 1;
      self.is_damaged = true;
   }

   fn whole(&self) -> Rect {
      Rect::new(
         0.0,
         0.0,
         self.image.w as f64 * self.zoom,
         self.image.h as f64 * self.zoom,
      )
   }
}

impl Canvas for PictureView {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      (self.whole().w, self.whole().h)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      use_sheet(&self.image, self.revision);
   }

   fn draw(&self, _region: Rect) -> Vec<Draw> {
      let source = Rect::new(0.0, 0.0, self.image.w as f64, self.image.h as f64);
      let is_empty = self.image.w == 0 || self.image.h == 0;
      let picture = (!is_empty).then(|| Draw::picture(self.whole(), source, 1.0));
      picture.into_iter().collect()
   }

   fn pointer(&mut self, _event: Pointer) {}

   fn take_damage(&mut self) -> Option<Rect> {
      std::mem::take(&mut self.is_damaged).then(|| self.whole())
   }
}

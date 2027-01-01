//! The metatiles of the map's tilesets on a canvas. A click picks one; a drag picks a rectangle inside one tileset to
//! paint with.

use std::collections::HashSet;

use super::{SessionRef, picture_of, view_colors as colors};
use crate::compilers::PixelImage;
use crate::editing::{PICTURE, PaletteLayout, PalettePlace};
use crate::studio::canvas::{Button, Canvas, Draw, Pointer, Rect};
use crate::worlds::Stamp;

/// Pixels the frame of a picked metatile lies inside its picture.
const FRAME_INSET: f64 = -1.0;

/// The palette's canvas.
pub struct PaletteView {
   session: SessionRef,
   layout: PaletteLayout,
   width: f64,
   anchor: Option<PalettePlace>,
   is_shift_held: bool,
   hover: Option<String>,
   /// The picked metatile that was brought into view.
   seen: Option<String>,
   damaged: bool,
}

impl PaletteView {
   /// A view of a session's palette.
   pub fn new(session: SessionRef) -> Self {
      Self {
         session,
         layout: PaletteLayout::default(),
         width: 0.0,
         anchor: None,
         is_shift_held: false,
         hover: None,
         seen: None,
         damaged: true,
      }
   }

   /// Draws everything again after a change.
   pub fn refresh(&mut self) {
      self.damaged = true;
   }

   /// The metatile under the mouse.
   pub fn hover(&self) -> Option<&str> {
      self.hover.as_deref()
   }

   fn first_picked(&self) -> Option<String> {
      let session = self.session.borrow();
      session.stamp()?.names().next().map(str::to_string)
   }

   /// Takes the metatiles between two places as what is painted next.
   fn pick(&self, from: PalettePlace, to: PalettePlace) {
      let stamp = self.layout.stamp_between(from, to);
      let mut session = self.session.borrow_mut();

      if let Some(stamp) = stamp.filter(|stamp| session.stamp() != Some(stamp)) {
         session.select_stamp(stamp);
      }
   }
}

impl Canvas for PaletteView {
   fn size(&mut self, view_width: f64) -> (f64, f64) {
      self.width = view_width;
      self.layout = PaletteLayout::new(self.session.borrow().palette(), view_width as i32);
      (view_width, f64::from(self.layout.height()))
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      let session = self.session.borrow();
      use_sheet(&session.atlas().image, session.atlas_revision());
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let session = self.session.borrow();
      let picked: HashSet<&str> = session
         .stamp()
         .map(|stamp| stamp.names().collect())
         .unwrap_or_default();
      let side = f64::from(PICTURE);
      let mut out = vec![Draw::fill(region, colors::BACKGROUND)];

      for (name, x, y) in self.layout.pictures() {
         let at = Rect::new(f64::from(x), f64::from(y), side, side);

         if !at.touches(region) {
            continue;
         }

         out.push(Draw::fill(at, colors::PICTURE_BACK));
         out.push(Draw::picture(at, picture_of(&session, Some(name)), 1.0));

         if picked.contains(name) {
            out.push(Draw::fill(at, colors::PICKED));
            out.push(Draw::frame(at.grown(FRAME_INSET), colors::HOVER));
         }
      }

      out
   }

   fn hold_shift(&mut self, held: bool) {
      self.is_shift_held = held;
   }

   fn key(&mut self, key: &str) -> bool {
      let Some(step) = self.layout.step_of(key) else {
         return false;
      };
      let names: Vec<&str> = self.layout.pictures().map(|(name, ..)| name).collect();
      let Some(last) = names.len().checked_sub(1) else {
         return false;
      };
      let now = self.first_picked();
      let at = now
         .and_then(|now| names.iter().position(|name| *name == now))
         .unwrap_or(0);
      let wanted = at.saturating_add_signed(step).min(last);
      self
         .session
         .borrow_mut()
         .select_stamp(Stamp::single(names[wanted]));
      true
   }

   fn pointer(&mut self, event: Pointer) {
      match event {
         Pointer::Double(..) | Pointer::Press(Button::Right, ..) => {}
         Pointer::Press(Button::Left, x, y) => {
            let Some(at) = self.layout.place_at(x as i32, y as i32) else {
               return;
            };
            let picked = self.first_picked().and_then(|name| self.layout.place_of(&name));

            // A rectangle from what is picked to here, at once.
            if let Some(from) = picked.filter(|_| self.is_shift_held) {
               self.pick(from, at);
            } else {
               self.anchor = Some(at);
               self.pick(at, at);
            }
         }
         Pointer::Move(x, y) => {
            let place = self.layout.place_at(x as i32, y as i32);
            self.hover = place
               .and_then(|place| self.layout.name_at(place))
               .map(str::to_string);

            if let (Some(from), Some(to)) = (self.anchor, place) {
               self.pick(from, to);
            }
         }
         Pointer::Release | Pointer::Cancel => self.anchor = None,
         Pointer::Leave => self.hover = None,
      }
   }

   fn take_wanted(&mut self) -> Option<Rect> {
      let now = self.first_picked();

      if now == self.seen {
         return None;
      }

      self.seen = now;
      let (x, y) = self.layout.corner_of(self.seen.as_deref()?)?;
      Some(Rect::new(x, y, f64::from(PICTURE), f64::from(PICTURE)))
   }

   fn take_damage(&mut self) -> Option<Rect> {
      let whole = Rect::new(0.0, 0.0, self.width, f64::from(self.layout.height()));
      std::mem::take(&mut self.damaged).then_some(whole)
   }
}

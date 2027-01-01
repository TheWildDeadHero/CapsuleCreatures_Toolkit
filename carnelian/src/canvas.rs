//! Shows a canvas of the core: draws the visible part, passes the mouse on, and scrolls. The scroll bars work at any
//! time, also during a drag.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk, pango};
use studio_core::compilers::pixel_image::RGBA_BYTES;
use studio_core::studio::{Button, Canvas, Draw, DrawKind, Paint, Pointer, Rect, Scroll};

use crate::cells::texture_of;
use crate::studio::StudioRef;

/// Behind the picture: the Python editor's color.
const BACKGROUND: Paint = Paint(0xFF1E_1E24);

/// Smallest size of a canvas that scrolls, pixels.
const SMALLEST: (i32, i32) = (160, 120);

/// Width of frames, pixels.
const FRAME_WIDTH: f32 = 2.0;

/// Dash and gap of dashed frames, pixels.
const DASH: [f32; 2] = [6.0, 4.0];

/// Height of texts, pixels.
const TEXT_SIZE: f64 = 11.0;

/// Pixels a step of the wheel scrolls.
const WHEEL_STEP: f64 = 60.0;

/// Pixels an arrow key scrolls.
const STEP: f64 = 32.0;

/// Divides a length in the middle.
const HALF: f64 = 0.5;

/// Place of the carried picture beside the pointer, pixels.
const CARRY_OFFSET: i32 = -12;

/// What a drag between canvases holds: the core knows what it carries.
#[derive(Clone, Copy, Debug, Default, glib::Boxed)]
#[boxed_type(name = "CarnelianCarried")]
struct Carried;

/// A picture's place on the sheet.
type Source = (u32, u32, u32, u32);

mod imp {
   use super::*;

   /// The drawing area's state.
   #[derive(Default)]
   pub struct CanvasArea {
      pub(super) studio: RefCell<Option<StudioRef>>,
      pub(super) id: RefCell<String>,
      pub(super) grows: Cell<bool>,
      pub(super) horizontal: gtk::Adjustment,
      pub(super) vertical: gtk::Adjustment,
      pub(super) content: Cell<(f64, f64)>,
      pub(super) sheet: RefCell<Option<gdk::Texture>>,
      pub(super) sheet_revision: Cell<Option<u64>>,
      /// The pictures cut from the sheet so far.
      pub(super) pictures: RefCell<HashMap<Source, gdk::Texture>>,
      pub(super) is_dragging: Cell<bool>,
   }

   #[glib::object_subclass]
   impl ObjectSubclass for CanvasArea {
      const NAME: &'static str = "CarnelianCanvasArea";
      type Type = super::CanvasArea;
      type ParentType = gtk::Widget;
   }

   impl ObjectImpl for CanvasArea {}

   impl WidgetImpl for CanvasArea {
      fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
         const NO_BASELINE: i32 = -1;
         let (w, h) = self.content.get();
         let wanted = match (orientation, self.grows.get()) {
            (gtk::Orientation::Horizontal, true) => SMALLEST.0,
            (_, true) => SMALLEST.1,
            (gtk::Orientation::Horizontal, false) => w.ceil() as i32,
            (_, false) => h.ceil() as i32,
         };

         // A picture that is wider than its pane scrolls: it does not push the pane out of the window.
         let least = match orientation {
            gtk::Orientation::Horizontal => wanted.min(SMALLEST.0),
            _ => wanted,
         };
         (least, wanted, NO_BASELINE, NO_BASELINE)
      }

      fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
         self.parent_size_allocate(width, height, baseline);
         self.obj().read_size();
      }

      fn snapshot(&self, snapshot: &gtk::Snapshot) {
         self.obj().draw(snapshot);
      }
   }
}

glib::wrapper! {
   /// The part of a canvas view that draws and takes the mouse.
   pub struct CanvasArea(ObjectSubclass<imp::CanvasArea>)
      @extends gtk::Widget,
      @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

fn color(paint: Paint) -> gdk::RGBA {
   let [a, r, g, b] = paint
      .0
      .to_be_bytes()
      .map(|channel| f32::from(channel) / f32::from(u8::MAX));
   gdk::RGBA::new(r, g, b, a)
}

fn bounds(rect: Rect) -> graphene::Rect {
   graphene::Rect::new(rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32)
}

impl CanvasArea {
   fn new(studio: &StudioRef, id: &str, grows: bool) -> Self {
      let area: Self = glib::Object::builder().property("focusable", true).build();
      let imp = area.imp();
      imp.studio.replace(Some(studio.clone()));
      imp.id.replace(id.to_string());
      imp.grows.set(grows);
      area.set_overflow(gtk::Overflow::Hidden);

      for adjustment in [&imp.horizontal, &imp.vertical] {
         let weak = area.downgrade();
         adjustment.connect_value_changed(move |_| {
            if let Some(area) = weak.upgrade() {
               area.queue_draw();
            }
         });
      }

      area.take_mouse();
      area.take_keys();
      area.take_carried();
      area.read_size();
      area
   }

   fn with_canvas<T>(&self, action: impl FnOnce(&mut dyn Canvas) -> T) -> Option<T> {
      let imp = self.imp();
      imp.studio.borrow().as_ref()?.canvas(&imp.id.borrow(), action)
   }

   /// Does something with the canvas and shows what it changed.
   fn act<T: Default>(&self, action: impl FnOnce(&mut dyn Canvas) -> T) -> T {
      let imp = self.imp();
      let studio = imp.studio.borrow().clone();
      let id = imp.id.borrow().clone();
      studio
         .and_then(|studio| studio.use_canvas(&id, action))
         .unwrap_or_default()
   }

   fn point(&self, event: Pointer) {
      self.act(|canvas| canvas.pointer(event));
   }

   fn origin(&self) -> (f64, f64) {
      (
         self.imp().horizontal.value().round(),
         self.imp().vertical.value().round(),
      )
   }

   /// Reads the canvas's size again and sets the scroll bars.
   fn read_size(&self) {
      let imp = self.imp();
      let (view_w, view_h) = (f64::from(self.width()), f64::from(self.height()));
      let size = self.with_canvas(|canvas| canvas.size(view_w)).unwrap_or_default();

      if size != imp.content.replace(size) && !imp.grows.get() {
         self.queue_resize();
      }

      let set = |adjustment: &gtk::Adjustment, content: f64, view: f64| {
         adjustment.configure(adjustment.value(), 0.0, content.max(view), STEP, view, view);
      };
      set(&imp.horizontal, size.0, view_w);
      set(&imp.vertical, size.1, view_h);
   }

   /// Shows the canvas again after a change.
   fn refresh(&self) {
      let imp = self.imp();
      let scroll = self.with_canvas(|canvas| canvas.take_scroll()).flatten();
      let old = self.origin();
      let old_content = imp.content.get();
      self.read_size();
      let (view_w, view_h) = (f64::from(self.width()), f64::from(self.height()));
      let moved = match scroll {
         None => old,
         Some(Scroll::By(x, y)) => (old.0 + x, old.1 + y),
         Some(Scroll::Scale(factor)) => {
            let (middle_x, middle_y) = (view_w * HALF, view_h * HALF);
            (
               (old.0 + middle_x) * factor - middle_x,
               (old.1 + middle_y) * factor - middle_y,
            )
         }
      };
      imp.horizontal.set_value(moved.0);
      imp.vertical.set_value(moved.1);

      if let Some(area) = self.with_canvas(|canvas| canvas.take_wanted()).flatten() {
         self.bring_into_view(area);
      }

      let damage = self.with_canvas(|canvas| canvas.take_damage()).flatten();

      if damage.is_some() || imp.content.get() != old_content {
         self.queue_draw();
      }
   }

   /// Scrolls as little as needed to show a part of the picture.
   fn bring_into_view(&self, area: Rect) {
      let imp = self.imp();
      imp.horizontal.clamp_page(area.x, area.right());
      imp.vertical.clamp_page(area.y, area.bottom());

      // A canvas that is shown whole is scrolled by what it stands in.
      let (x, y) = self.origin();
      let mut outer = self.parent();

      while let Some(widget) = outer {
         outer = widget.parent();
         let Some(scroller) = widget.downcast_ref::<gtk::ScrolledWindow>() else {
            continue;
         };
         let place = graphene::Rect::new(
            (area.x - x) as f32,
            (area.y - y) as f32,
            area.w as f32,
            area.h as f32,
         );
         let Some(inside) = scroller.child().and_then(|child| child.first_child()) else {
            continue;
         };

         if let Some(shown) = self.compute_bounds(&inside).filter(|_| !imp.grows.get()) {
            let top = f64::from(shown.y() + place.y());
            scroller
               .vadjustment()
               .clamp_page(top, top + f64::from(place.height()));
         }
      }
   }

   // -- mouse --------------------------------------------------------------------------------------------------------

   fn take_mouse(&self) {
      let click = gtk::GestureClick::builder().button(0).build();
      let area = self.downgrade();
      click.connect_pressed(move |gesture, count, x, y| {
         let Some(area) = area.upgrade() else {
            return;
         };
         let button = match gesture.current_button() {
            gdk::BUTTON_PRIMARY => Button::Left,
            gdk::BUTTON_SECONDARY => Button::Right,
            _ => return,
         };
         gesture.set_state(gtk::EventSequenceState::Claimed);
         area.grab_focus();
         area.imp().is_dragging.set(true);
         let origin = area.origin();
         let is_shifted = gesture
            .current_event_state()
            .contains(gdk::ModifierType::SHIFT_MASK);
         area.with_canvas(|canvas| canvas.hold_shift(is_shifted));
         area.point(Pointer::Press(button, x + origin.0, y + origin.1));

         if button == Button::Left && count % 2 == 0 {
            area.point(Pointer::Double(x + origin.0, y + origin.1));
         }
      });
      let area = self.downgrade();
      click.connect_released(move |_, _, _, _| {
         if let Some(area) = area
            .upgrade()
            .filter(|area| area.imp().is_dragging.replace(false))
         {
            area.point(Pointer::Release);
         }
      });
      let area = self.downgrade();
      click.connect_cancel(move |_, _| {
         // The desktop took the mouse away: nothing is painted.
         if let Some(area) = area
            .upgrade()
            .filter(|area| area.imp().is_dragging.replace(false))
         {
            area.point(Pointer::Cancel);
         }
      });
      self.add_controller(click);

      let motion = gtk::EventControllerMotion::new();
      let area = self.downgrade();
      motion.connect_motion(move |motion, x, y| {
         if let Some(area) = area.upgrade() {
            let is_left = motion
               .current_event_state()
               .contains(gdk::ModifierType::BUTTON1_MASK);

            if is_left && area.imp().is_dragging.get() && !area.contains(x, y) && area.carry(motion) {
               return;
            }

            let origin = area.origin();
            area.point(Pointer::Move(x + origin.0, y + origin.1));
         }
      });
      let area = self.downgrade();
      motion.connect_leave(move |_| {
         if let Some(area) = area.upgrade().filter(|area| !area.imp().is_dragging.get()) {
            area.point(Pointer::Leave);
         }
      });
      self.add_controller(motion);

      let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
      let area = self.downgrade();
      wheel.connect_scroll(move |controller, dx, dy| {
         let Some(area) = area.upgrade() else {
            return glib::Propagation::Proceed;
         };
         let keys = controller.current_event_state();

         // The wheel scrolls, sideways with Shift; with Ctrl it zooms.
         if keys.contains(gdk::ModifierType::CONTROL_MASK) {
            let step = if dy < 0.0 { 1 } else { -1 };
            area.with_canvas(|canvas| canvas.zoom(step));
            area
               .imp()
               .studio
               .borrow()
               .iter()
               .for_each(|studio| studio.changed());
            return glib::Propagation::Stop;
         }

         if !area.imp().grows.get() {
            return glib::Propagation::Proceed;
         }

         let unit = if controller.unit() == gdk::ScrollUnit::Wheel {
            WHEEL_STEP
         } else {
            1.0
         };
         let (dx, dy) = if keys.contains(gdk::ModifierType::SHIFT_MASK) {
            (dy, dx)
         } else {
            (dx, dy)
         };
         let imp = area.imp();
         imp.horizontal.set_value(imp.horizontal.value() + dx * unit);
         imp.vertical.set_value(imp.vertical.value() + dy * unit);
         glib::Propagation::Stop
      });
      self.add_controller(wheel);
   }

   /// Starts a drag to the page's other canvases if the canvas has something to carry.
   fn carry(&self, motion: &gtk::EventControllerMotion) -> bool {
      let Some(picture) = self.act(|canvas| canvas.carried()) else {
         return false;
      };
      let (Some(surface), Some(device)) = (
         self.native().and_then(|native| native.surface()),
         motion.current_event_device(),
      ) else {
         return false;
      };

      // The canvas hears nothing more of this drag.
      self.imp().is_dragging.set(false);
      let content = gdk::ContentProvider::for_value(&Carried.to_value());
      let drag = gdk::Drag::begin(&surface, &device, &content, gdk::DragAction::COPY, 0.0, 0.0);

      if let Some(drag) = &drag {
         gtk::DragIcon::set_from_paintable(drag, &texture_of(&picture), CARRY_OFFSET, CARRY_OFFSET);
      }

      drag.is_some()
   }

   /// Takes what other canvases of the page carry.
   fn take_carried(&self) {
      let target = gtk::DropTarget::new(Carried::static_type(), gdk::DragAction::COPY);
      let area = self.downgrade();
      target.connect_motion(move |_, x, y| {
         let can_drop = area.upgrade().is_some_and(|area| {
            let origin = area.origin();
            area.act(|canvas| canvas.carry_over(x + origin.0, y + origin.1))
         });

         if can_drop {
            gdk::DragAction::COPY
         } else {
            gdk::DragAction::empty()
         }
      });
      let area = self.downgrade();
      target.connect_leave(move |_| {
         if let Some(area) = area.upgrade() {
            area.act(|canvas| canvas.carry_away());
         }
      });
      let area = self.downgrade();
      target.connect_drop(move |_, _, x, y| {
         if let Some(area) = area.upgrade() {
            let origin = area.origin();
            area.act(|canvas| canvas.drop_carried(x + origin.0, y + origin.1));
         }

         true
      });
      self.add_controller(target);
   }

   /// Gives keys to the canvas; the arrows scroll if it does not use them.
   fn take_keys(&self) {
      let keys = gtk::EventControllerKey::new();
      let area = self.downgrade();
      keys.connect_key_pressed(move |_, key, _, held| {
         let Some(area) = area.upgrade() else {
            return glib::Propagation::Proceed;
         };
         let is_used = key_name(key, held).is_some_and(|name| area.act(|canvas| canvas.key(&name)));
         let step = match key {
            gdk::Key::Left => (-STEP, 0.0),
            gdk::Key::Right => (STEP, 0.0),
            gdk::Key::Up => (0.0, -STEP),
            gdk::Key::Down => (0.0, STEP),
            _ => (0.0, 0.0),
         };

         if is_used {
            return glib::Propagation::Stop;
         }

         if step == (0.0, 0.0) || !area.imp().grows.get() {
            return glib::Propagation::Proceed;
         }

         let imp = area.imp();
         imp.horizontal.set_value(imp.horizontal.value() + step.0);
         imp.vertical.set_value(imp.vertical.value() + step.1);
         glib::Propagation::Stop
      });
      self.add_controller(keys);
   }

   // -- drawing ------------------------------------------------------------------------------------------------------

   /// Reads the sheet again if it changed.
   fn load_sheet(&self) {
      let imp = self.imp();
      let known = imp.sheet_revision.get();
      let mut loaded = None;
      self.with_canvas(|canvas| {
         canvas.sheet(&mut |image, revision| {
            if known != Some(revision) && image.w > 0 {
               loaded = Some((texture_of(image), revision));
            }
         });
      });

      if let Some((texture, revision)) = loaded {
         imp.sheet.replace(Some(texture));
         imp.sheet_revision.set(Some(revision));
         imp.pictures.borrow_mut().clear();
      }
   }

   /// A part of the sheet as a texture of its own, which the renderer scales without its neighbours showing.
   fn picture(&self, source: Rect) -> Option<gdk::Texture> {
      let imp = self.imp();
      let key: Source = (source.x as u32, source.y as u32, source.w as u32, source.h as u32);

      if let Some(known) = imp.pictures.borrow().get(&key) {
         return Some(known.clone());
      }

      let sheet = imp.sheet.borrow().clone()?;
      let mut pixels = vec![0; key.2 as usize * key.3 as usize * RGBA_BYTES];
      let stride = key.2 as usize * RGBA_BYTES;
      let mut found = false;
      self.with_canvas(|canvas| {
         canvas.sheet(&mut |image, _| {
            for y in 0..key.3 as usize {
               let from = ((key.1 as usize + y) * image.w + key.0 as usize) * RGBA_BYTES;

               if let Some(row) = image.rgba.get(from..from + stride) {
                  pixels[y * stride..(y + 1) * stride].copy_from_slice(row);
                  found = true;
               }
            }
         });
      });

      if !found {
         return Some(sheet);
      }

      let format = gdk::MemoryFormat::R8g8b8a8;
      let bytes = glib::Bytes::from_owned(pixels);
      let made: gdk::Texture =
         gdk::MemoryTexture::new(key.2 as i32, key.3 as i32, format, &bytes, stride).upcast();
      imp.pictures.borrow_mut().insert(key, made.clone());
      Some(made)
   }

   fn draw(&self, snapshot: &gtk::Snapshot) {
      self.load_sheet();
      let (view_w, view_h) = (f64::from(self.width()), f64::from(self.height()));
      let (x, y) = self.origin();
      let (content_w, content_h) = self.imp().content.get();
      let region = Rect::new(x, y, view_w.min(content_w - x), view_h.min(content_h - y));

      if region.w <= 0.0 || region.h <= 0.0 {
         return;
      }

      let draws = self.with_canvas(|canvas| canvas.draw(region)).unwrap_or_default();
      snapshot.save();
      snapshot.translate(&graphene::Point::new(-x as f32, -y as f32));
      snapshot.append_color(&color(BACKGROUND), &bounds(region));
      let layout = self.create_pango_layout(None);

      for draw in &draws {
         self.draw_one(snapshot, draw, &layout);
      }

      snapshot.restore();
   }

   fn draw_one(&self, snapshot: &gtk::Snapshot, draw: &Draw, layout: &pango::Layout) {
      let paint = color(draw.paint);
      let at = bounds(draw.at);

      match draw.kind {
         DrawKind::Fill => snapshot.append_color(&paint, &at),
         DrawKind::Picture => {
            if let Some(picture) = self.picture(draw.source) {
               let is_faded = draw.opacity < 1.0;

               if is_faded {
                  snapshot.push_opacity(draw.opacity);
               }

               snapshot.append_scaled_texture(&picture, gsk::ScalingFilter::Nearest, &at);

               if is_faded {
                  snapshot.pop();
               }
            }
         }
         DrawKind::Line => {
            // Along the axes a rectangle one pixel wide is sharp.
            if draw.at.w == 0.0 || draw.at.h == 0.0 {
               let line = Rect::new(draw.at.x, draw.at.y, draw.at.w.max(1.0), draw.at.h.max(1.0));
               snapshot.append_color(&paint, &bounds(line));
            } else {
               let path = gsk::PathBuilder::new();
               path.move_to(draw.at.x as f32, draw.at.y as f32);
               path.line_to(draw.at.right() as f32, draw.at.bottom() as f32);
               snapshot.append_stroke(&path.to_path(), &gsk::Stroke::new(1.0), &paint);
            }
         }
         DrawKind::Frame => {
            let outline =
               gsk::RoundedRect::from_rect(bounds(draw.at.grown(f64::from(FRAME_WIDTH) * HALF)), 0.0);
            const SIDES: usize = 4;
            snapshot.append_border(&outline, &[FRAME_WIDTH; SIDES], &[paint; SIDES]);
         }
         DrawKind::Dashes => {
            let path = gsk::PathBuilder::new();
            path.add_rect(&at);
            let stroke = gsk::Stroke::new(FRAME_WIDTH);
            stroke.set_dash(&DASH);
            snapshot.append_stroke(&path.to_path(), &stroke, &paint);
         }
         DrawKind::Text => {
            let size = if draw.at.h > 0.0 { draw.at.h } else { TEXT_SIZE };
            let mut font = pango::FontDescription::new();
            font.set_absolute_size(size * f64::from(pango::SCALE));
            layout.set_font_description(Some(&font));
            layout.set_text(&draw.text);
            snapshot.save();
            snapshot.translate(&graphene::Point::new(draw.at.x as f32, draw.at.y as f32));
            snapshot.append_layout(layout, &paint);
            snapshot.restore();
         }
      }
   }
}

/// A key as the core names it: "Left", "Delete" or "Ctrl+C"; nothing for a key that only changes others.
fn key_name(key: gdk::Key, held: gdk::ModifierType) -> Option<String> {
   let name = match key {
      gdk::Key::Page_Up => "PageUp".to_string(),
      gdk::Key::Page_Down => "PageDown".to_string(),
      gdk::Key::KP_Enter => "Return".to_string(),
      gdk::Key::KP_Delete => "Delete".to_string(),
      gdk::Key::BackSpace => "Backspace".to_string(),
      gdk::Key::space => "Space".to_string(),
      _ => match key.to_unicode().filter(|letter| !letter.is_control()) {
         Some(letter) => letter.to_uppercase().to_string(),
         None => {
            // Shift, Ctrl and the like only change what other keys do.
            let name = key.name()?;
            return (!["_L", "_R", "_Lock"].iter().any(|end| name.ends_with(end)))
               .then(|| modifiers(held) + &name);
         }
      },
   };
   Some(modifiers(held) + &name)
}

/// What is held together with a key, as it stands before the key's name.
fn modifiers(held: gdk::ModifierType) -> String {
   let parts = [
      (gdk::ModifierType::CONTROL_MASK, "Ctrl+"),
      (gdk::ModifierType::ALT_MASK, "Alt+"),
      (gdk::ModifierType::SHIFT_MASK, "Shift+"),
   ];
   parts
      .iter()
      .filter(|(mask, _)| held.contains(*mask))
      .map(|(_, text)| *text)
      .collect()
}

/// A canvas with its scroll bars.
pub struct CanvasView {
   /// What goes into the window.
   pub widget: gtk::Widget,
   area: CanvasArea,
}

impl CanvasView {
   /// A view of a canvas. One that grows takes the room that is left and scrolls; else it is as large as its picture.
   pub fn new(studio: &StudioRef, id: &str, grows: bool) -> Rc<Self> {
      let area = CanvasArea::new(studio, id, grows);

      if !grows {
         area.set_halign(gtk::Align::Start);
         area.set_valign(gtk::Align::Center);
         return Rc::new(Self {
            widget: area.clone().upcast(),
            area,
         });
      }

      area.set_hexpand(true);
      area.set_vexpand(true);
      let grid = gtk::Grid::new();
      grid.attach(&area, 0, 0, 1, 1);
      let vertical = gtk::Scrollbar::new(gtk::Orientation::Vertical, Some(&area.imp().vertical));
      grid.attach(&vertical, 1, 0, 1, 1);
      let horizontal = gtk::Scrollbar::new(gtk::Orientation::Horizontal, Some(&area.imp().horizontal));
      grid.attach(&horizontal, 0, 1, 1, 1);

      // A bar shows while there is something to scroll. The one at the side keeps its room: a picture that fits its
      // width to the view would jump between two widths.
      area.imp().vertical.connect_changed(move |range| {
         let is_needed = range.upper() > range.page_size();
         vertical.set_opacity(if is_needed { 1.0 } else { 0.0 });
         vertical.set_can_target(is_needed);
      });
      area.imp().horizontal.connect_changed(move |range| {
         // Not while the widgets get their places.
         let (bar, is_needed) = (horizontal.clone(), range.upper() > range.page_size());
         glib::idle_add_local_once(move || bar.set_visible(is_needed));
      });
      Rc::new(Self {
         widget: grid.upcast(),
         area,
      })
   }

   /// Shows the canvas again after a change.
   pub fn refresh(&self) {
      self.area.refresh();
   }
}

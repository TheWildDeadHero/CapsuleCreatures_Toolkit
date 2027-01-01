//! A layout that holds a list of fields to a width that is easy to read.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

/// Widest list of fields, pixels: a field's name and its value stay near each other.
const LIST_WIDTH: i32 = 640;

mod imp {
   use super::*;

   #[derive(Default)]
   pub struct NarrowLayout;

   #[glib::object_subclass]
   impl ObjectSubclass for NarrowLayout {
      const NAME: &'static str = "StudioNarrowLayout";
      type Type = super::NarrowLayout;
      type ParentType = gtk::LayoutManager;
   }

   impl ObjectImpl for NarrowLayout {}

   impl LayoutManagerImpl for NarrowLayout {
      fn request_mode(&self, _widget: &gtk::Widget) -> gtk::SizeRequestMode {
         gtk::SizeRequestMode::HeightForWidth
      }

      fn measure(&self, widget: &gtk::Widget, way: gtk::Orientation, other: i32) -> (i32, i32, i32, i32) {
         let room = match way {
            gtk::Orientation::Vertical => other.min(LIST_WIDTH),
            _ => other,
         };
         widget
            .first_child()
            .map_or((0, 0, -1, -1), |child| child.measure(way, room))
      }

      fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, baseline: i32) {
         if let Some(child) = widget.first_child() {
            child.allocate(width.min(LIST_WIDTH), height, baseline, None);
         }
      }
   }
}

glib::wrapper! {
   /// Places its widget's one child at the start, no wider than a list of fields should be.
   pub struct NarrowLayout(ObjectSubclass<imp::NarrowLayout>)
      @extends gtk::LayoutManager;
}

/// Holds a list of fields to its widest where there is more room.
pub fn narrow(list: &gtk::ListBox) -> gtk::Box {
   let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
   holder.append(list);
   holder.set_layout_manager(Some(glib::Object::new::<NarrowLayout>()));
   holder
}

//! A layout that puts lists of short fields beside each other where there is room.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

/// Width from which two lists stand beside each other, and the room between them, pixels.
const WIDE: i32 = 620;
const GAP: i32 = 12;

mod imp {
   use super::*;

   #[derive(Default)]
   pub struct ColumnsLayout;

   #[glib::object_subclass]
   impl ObjectSubclass for ColumnsLayout {
      const NAME: &'static str = "StudioColumnsLayout";
      type Type = super::ColumnsLayout;
      type ParentType = gtk::LayoutManager;
   }

   impl ObjectImpl for ColumnsLayout {}

   impl LayoutManagerImpl for ColumnsLayout {
      fn request_mode(&self, _widget: &gtk::Widget) -> gtk::SizeRequestMode {
         gtk::SizeRequestMode::HeightForWidth
      }

      fn measure(&self, widget: &gtk::Widget, way: gtk::Orientation, other: i32) -> (i32, i32, i32, i32) {
         let lists = children(widget);
         let is_wide = other >= WIDE;
         let room = if is_wide { column_width(other) } else { other };
         let sizes = lists.iter().map(|list| list.measure(way, room));
         let (least, natural) = if way == gtk::Orientation::Horizontal {
            sizes.fold((0, 0), |most, size| (most.0.max(size.0), most.1 + GAP + size.1))
         } else if is_wide {
            sizes.fold((0, 0), |most, size| (most.0.max(size.0), most.1.max(size.1)))
         } else {
            sizes.fold((-GAP, -GAP), |sum, size| {
               (sum.0 + GAP + size.0, sum.1 + GAP + size.1)
            })
         };
         let least = least.max(0);
         (least, natural.max(least), -1, -1)
      }

      fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, _baseline: i32) {
         let is_wide = width >= WIDE;
         let mut at = 0.0;

         for list in children(widget) {
            let step = if is_wide {
               let own = column_width(width);
               let place = gtk::gsk::Transform::new().translate(&gtk::graphene::Point::new(at, 0.0));
               let least = list.measure(gtk::Orientation::Vertical, own).1;
               list.allocate(own, least.min(height), -1, Some(place));
               own
            } else {
               let place = gtk::gsk::Transform::new().translate(&gtk::graphene::Point::new(0.0, at));
               let own = list.measure(gtk::Orientation::Vertical, width).1;
               list.allocate(width, own, -1, Some(place));
               own
            };
            at += (step + GAP) as f32;
         }
      }
   }
}

glib::wrapper! {
   /// Two lists beside each other, or below each other where that is too narrow.
   pub struct ColumnsLayout(ObjectSubclass<imp::ColumnsLayout>)
      @extends gtk::LayoutManager;
}

fn column_width(width: i32) -> i32 {
   (width - GAP) / 2
}

fn children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
   std::iter::successors(widget.first_child(), WidgetExt::next_sibling).collect()
}

/// Two lists that stand beside each other where there is room.
pub fn beside(first: &gtk::ListBox, second: &gtk::ListBox) -> gtk::Box {
   let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
   holder.append(first);
   holder.append(second);
   holder.set_layout_manager(Some(glib::Object::new::<ColumnsLayout>()));
   holder
}

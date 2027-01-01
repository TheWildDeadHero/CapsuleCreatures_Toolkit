//! The names of many tabs below each other, as a sidebar beside their pages.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

/// Width of the list, pixels.
const WIDTH: i32 = 150;

/// A list of a stack's pages that follows it.
pub fn tab_list(stack: &adw::ViewStack) -> gtk::ScrolledWindow {
   let list = gtk::ListBox::builder()
      .selection_mode(gtk::SelectionMode::Browse)
      .css_classes(["navigation-sidebar"])
      .build();
   let pages = stack.pages();

   // True while the list follows the stack: its own signals are not the user's.
   let is_following = Rc::new(Cell::new(false));
   let guard = is_following.clone();
   list.bind_model(Some(&pages), move |page| {
      let label = gtk::Label::builder().xalign(0.0).build();

      if let Some(page) = page.downcast_ref::<adw::ViewStackPage>() {
         page.bind_property("title", &label, "label").sync_create().build();
      }

      label.upcast()
   });
   let shown = stack.clone();
   let guarded = guard.clone();
   list.connect_row_selected(move |_, row| {
      let page = row
         .and_then(|row| shown.pages().item(row.index() as u32))
         .and_downcast::<adw::ViewStackPage>();

      if let Some(page) = page.filter(|_| !guarded.get()) {
         shown.set_visible_child(&page.child());
      }
   });
   let followed = list.downgrade();
   let follow = move |stack: &adw::ViewStack| {
      let Some(list) = followed.upgrade() else {
         return;
      };
      let pages = stack.pages();
      let at = (0..pages.n_items()).find(|&at| {
         let page = pages.item(at).and_downcast::<adw::ViewStackPage>();
         page.is_some_and(|page| Some(page.child()) == stack.visible_child())
      });
      is_following.set(true);
      list.select_row(at.and_then(|at| list.row_at_index(at as i32)).as_ref());
      is_following.set(false);
   };
   let again = follow.clone();
   stack.connect_visible_child_notify(follow);
   let shown = stack.clone();
   pages.connect_items_changed(move |_, _, _, _| again(&shown));
   gtk::ScrolledWindow::builder()
      .child(&list)
      .hscrollbar_policy(gtk::PolicyType::Never)
      .width_request(WIDTH)
      .vexpand(true)
      .build()
}

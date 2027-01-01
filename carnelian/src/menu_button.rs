//! A button that opens a menu.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gio, glib};
use studio_core::studio::{Element, Input, MenuItem};

use crate::fields::Control;
use crate::form_view::Shared;
use crate::row_list::MenuMaker;

/// The group of a button's actions, and the one that takes an entry's id.
const GROUP: &str = "entry";
const CHOOSE: &str = "choose";

impl Shared {
   /// A button with the element's entries.
   pub fn make_menu(self: &Rc<Self>, element: &Element) -> Control {
      let button = gtk::MenuButton::builder().always_show_arrow(true).build();
      let (shared, id) = (Rc::downgrade(self), element.id.clone());
      let choose = move |item: &str| {
         if let Some(shared) = shared.upgrade() {
            shared.studio.input(&id, Input::Value(item.to_string()));
         }
      };
      let group = gio::SimpleActionGroup::new();
      let action = gio::SimpleAction::new(CHOOSE, Some(glib::VariantTy::STRING));
      let chosen = choose.clone();
      action.connect_activate(move |_, item| {
         if let Some(item) = item.and_then(glib::Variant::get::<String>) {
            chosen(&item);
         }
      });
      group.add_action(&action);
      button.insert_action_group(GROUP, Some(&group));
      let known: RefCell<Vec<MenuItem>> = RefCell::default();
      let shown_button = button.clone();
      Control::new(&button, move |shown| {
         shown_button.set_label(&shown.label);

         // An open menu stays open while its entries are the same.
         if *known.borrow() != shown.items {
            let mut maker = MenuMaker::new(GROUP, CHOOSE);
            shown_button.set_menu_model(Some(&maker.menu(&shown.items)));
            maker.add_actions(&group, choose.clone());
            known.replace(shown.items.clone());
         }
      })
   }
}

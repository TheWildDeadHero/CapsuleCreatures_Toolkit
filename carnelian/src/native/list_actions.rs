//! What can be done with the entries of a list: a strip of icons below it, entries in its context menu, and keys.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use studio_core::studio::{MenuItem, Role};

use super::icons::{icon_of, show_icon};
use crate::row_list::RowList;

/// The group of the actions behind "+", and the one that takes an action's id.
const GROUP: &str = "add";
const CHOOSE: &str = "choose";

/// The roles in the order of the strip.
const ORDER: [Role; 6] = [
   Role::Add,
   Role::Remove,
   Role::Duplicate,
   Role::Rename,
   Role::Up,
   Role::Down,
];

/// The keys of a list's actions: what a user reads, the key, what is held, and what it does.
pub const KEYS: [(&str, gdk::Key, gdk::ModifierType, Role); 6] = [
   ("Insert", gdk::Key::Insert, gdk::ModifierType::empty(), Role::Add),
   (
      "<Control>d",
      gdk::Key::d,
      gdk::ModifierType::CONTROL_MASK,
      Role::Duplicate,
   ),
   ("F2", gdk::Key::F2, gdk::ModifierType::empty(), Role::Rename),
   (
      "Delete",
      gdk::Key::Delete,
      gdk::ModifierType::empty(),
      Role::Remove,
   ),
   ("<Alt>Up", gdk::Key::Up, gdk::ModifierType::ALT_MASK, Role::Up),
   (
      "<Alt>Down",
      gdk::Key::Down,
      gdk::ModifierType::ALT_MASK,
      Role::Down,
   ),
];

/// A button of the strip and the actions it runs.
struct Tool {
   button: gtk::Widget,
   actions: Vec<MenuItem>,
}

/// A list with the strip of its actions.
pub struct ActionStrip {
   /// What goes into the form.
   pub widget: gtk::Frame,
   list: Rc<RowList>,
   strip: gtk::Box,
   tools: RefCell<Vec<Tool>>,
}

impl ActionStrip {
   /// Puts a strip below a list.
   pub fn new(list: &Rc<RowList>) -> Rc<Self> {
      let strip = gtk::Box::builder()
         .css_classes(["toolbar", "list-actions"])
         .visible(false)
         .build();
      let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
      list.widget.set_has_frame(false);
      body.append(&list.widget);
      body.append(&strip);
      let widget = gtk::Frame::builder()
         .child(&body)
         .vexpand(list.widget.property::<bool>("vexpand"))
         .hexpand(true)
         .css_classes(["list-frame"])
         .build();
      let made = Rc::new(Self {
         widget,
         list: list.clone(),
         strip,
         tools: RefCell::default(),
      });
      let keys = gtk::EventControllerKey::new();
      let weak = Rc::downgrade(&made);
      keys.connect_key_pressed(move |_, key, _, held| match weak.upgrade() {
         Some(strip) => strip.press_key(key, held),
         None => glib::Propagation::Proceed,
      });
      list.widget.add_controller(keys);
      made
   }

   /// Shows the actions the list has now.
   pub fn show(&self, actions: &[MenuItem]) {
      self.list.set_actions(actions);
      let of_role = |role: Role| {
         let own: Vec<MenuItem> = actions
            .iter()
            .filter(|action| action.role == role)
            .cloned()
            .collect();
         Some(own).filter(|own| !own.is_empty())
      };
      let wanted: Vec<Vec<MenuItem>> = ORDER.into_iter().filter_map(of_role).collect();
      let is_same = |tool: &Tool, wanted: &Vec<MenuItem>| {
         let words = |actions: &[MenuItem]| -> Vec<(String, String)> {
            let words = actions
               .iter()
               .map(|action| (action.id.clone(), action.label.clone()));
            words.collect()
         };
         let is_menu = |actions: &[MenuItem]| actions.len() > 1;
         words(&tool.actions) == words(wanted) && (!is_menu(wanted) || tool.actions == *wanted)
      };
      let mut tools = self.tools.borrow_mut();

      if tools.len() != wanted.len() || !tools.iter().zip(&wanted).all(|(tool, own)| is_same(tool, own)) {
         tools.iter().for_each(|tool| self.strip.remove(&tool.button));
         *tools = wanted
            .iter()
            .map(|actions| {
               let button = self.make_button(actions);
               self.strip.append(&button);
               Tool {
                  button,
                  actions: actions.clone(),
               }
            })
            .collect();
      }

      for (tool, actions) in tools.iter_mut().zip(wanted) {
         tool
            .button
            .set_sensitive(actions.iter().any(|action| action.enabled));
         tool.actions = actions;
      }

      self.strip.set_visible(!tools.is_empty());
   }

   fn make_button(&self, actions: &[MenuItem]) -> gtk::Widget {
      let role = actions.first().map(|action| action.role).unwrap_or_default();
      let icon = icon_of(role).unwrap_or_default();

      if let [action] = actions {
         let button = gtk::Button::builder().css_classes(["flat"]).build();
         let label = action.label.trim_end_matches("...");
         show_icon(&button, icon, &format!("{label}{}", keys_of(role)), &action.tip);
         let (list, action) = (Rc::downgrade(&self.list), action.clone());
         button.connect_clicked(move |_| {
            if let Some(list) = list.upgrade() {
               list.press(&action);
            }
         });
         return button.upcast();
      }

      let menu = gio::Menu::new();

      for action in actions {
         let entry = gio::MenuItem::new(Some(&action.label), None);
         let name = if action.enabled {
            format!("{GROUP}.{CHOOSE}")
         } else {
            "none.none".to_string()
         };
         entry.set_action_and_target_value(Some(&name), Some(&action.id.to_variant()));
         menu.append_item(&entry);
      }

      let button = gtk::MenuButton::builder()
         .icon_name(icon)
         .menu_model(&menu)
         .css_classes(["flat"])
         .tooltip_text(format!("Add{}", keys_of(role)))
         .build();
      let choose = gio::SimpleAction::new(CHOOSE, Some(glib::VariantTy::STRING));
      let (list, actions) = (Rc::downgrade(&self.list), actions.to_vec());
      choose.connect_activate(move |_, id| {
         let id = id.and_then(glib::Variant::get::<String>);
         let action = actions.iter().find(|action| Some(&action.id) == id.as_ref());

         if let (Some(list), Some(action)) = (list.upgrade(), action) {
            list.press(action);
         }
      });
      let group = gio::SimpleActionGroup::new();
      group.add_action(&choose);
      button.insert_action_group(GROUP, Some(&group));
      button.upcast()
   }

   fn press_key(&self, key: gdk::Key, held: gdk::ModifierType) -> glib::Propagation {
      // While a cell is edited the keys are the editor's.
      let focus = self.widget.root().and_then(|root| root.focus());

      if focus.is_some_and(|focus| focus.is::<gtk::Text>()) {
         return glib::Propagation::Proceed;
      }

      let held = held
         & (gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SHIFT_MASK);
      let is_menu = key == gdk::Key::Menu || (key == gdk::Key::F10 && held == gdk::ModifierType::SHIFT_MASK);

      if is_menu {
         return self.list.open_menu_of_chosen();
      }

      let wanted = KEYS
         .iter()
         .find(|(_, own, own_held, _)| *own == key && *own_held == held);
      let tools = self.tools.borrow();
      let tool = wanted.and_then(|(_, _, _, role)| {
         tools
            .iter()
            .find(|tool| tool.actions.iter().any(|action| action.role == *role))
      });
      let Some(tool) = tool.filter(|tool| tool.button.is_sensitive()) else {
         return glib::Propagation::Proceed;
      };
      let (button, action) = (tool.button.clone(), tool.actions.first().cloned());
      drop(tools);

      // Several things can be added: their menu opens.
      match (button.downcast_ref::<gtk::MenuButton>(), action) {
         (Some(menu), _) => menu.popup(),
         (None, Some(action)) => self.list.press(&action),
         _ => {}
      }

      glib::Propagation::Stop
   }
}

/// The keys of a role, as they follow its name in a tip.
fn keys_of(role: Role) -> String {
   let keys = KEYS.iter().find(|(_, _, _, own)| *own == role);
   let shown = keys.map(|(_, key, held, _)| gtk::accelerator_get_label(*key, *held));
   shown.map(|keys| format!(" ({keys})")).unwrap_or_default()
}

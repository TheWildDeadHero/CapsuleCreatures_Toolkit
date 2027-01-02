//! The core's commands in a window: their actions, their keys, and the build's lists and buttons.

use std::cell::RefCell;

use adw::prelude::*;
use gtk::{gio, glib};
use studio_core::studio::{MenuItem, StudioWindow};

use crate::row_list::MenuMaker;
use crate::studio::StudioRef;

/// The action of the menu's entries, with its group.
pub const COMMAND: &str = "command";
pub const WINDOW_GROUP: &str = "win";
const COMMAND_ACTION: &str = "win.command";

/// The actions of the application's own dialogs, with their group.
pub const PREFERENCES_ACTION: &str = "win.preferences";
pub const SHORTCUTS_ACTION: &str = "win.shortcuts";
pub const ABOUT_ACTION: &str = "win.about";

/// The group of the actions in a list of the build, and the room between the lists and buttons, pixels.
const TOOL_GROUP: &str = "tool";
const TOOL_SPACING: i32 = 6;

/// Lets a window's menus and keys run the core's commands.
pub fn add_command_action(window: &adw::ApplicationWindow, studio: &StudioRef) {
   let command = gio::SimpleAction::new(COMMAND, Some(glib::VariantTy::STRING));
   let runner = studio.clone();
   command.connect_activate(move |_, id| {
      if let Some(id) = id.and_then(glib::Variant::get::<String>) {
         runner.command(&id);
      }
   });
   window.add_action(&command);
}

/// The commands that have keys now.
#[derive(Default)]
pub struct CommandKeys {
   shown: RefCell<Vec<MenuItem>>,
}

impl CommandKeys {
   /// Gives the commands' keys to the application.
   pub fn show(&self, app: &gtk::Application, entries: &[MenuItem]) {
      if *self.shown.borrow() == entries {
         return;
      }

      // The keys of a page that is no longer in front do nothing.
      for entry in self
         .shown
         .borrow()
         .iter()
         .filter(|entry| !entry.shortcut.is_empty())
      {
         let action = gio::Action::print_detailed_name(COMMAND_ACTION, Some(&entry.id.to_variant()));
         app.set_accels_for_action(&action, &[]);
      }

      for entry in entries.iter().filter(|entry| !entry.shortcut.is_empty()) {
         let action = gio::Action::print_detailed_name(COMMAND_ACTION, Some(&entry.id.to_variant()));
         let keys = accelerator(&entry.shortcut);
         let keys: &[&str] = if entry.enabled { &[&keys] } else { &[] };
         app.set_accels_for_action(&action, keys);
      }

      self.shown.replace(entries.to_vec());
   }
}

/// The build's lists and buttons.
pub struct BuildBar {
   /// What goes on the header bar.
   pub widget: gtk::Box,
   /// The lists of what is built. A narrow window can hide them: the Build menu has the same choices.
   pub lists: gtk::Box,
   buttons: gtk::Box,
   /// What is on the bar now.
   shown: RefCell<Vec<MenuItem>>,
   studio: StudioRef,
}

/// The widgets a box holds, as the kind they all are.
fn children<W: IsA<glib::Object>>(row: &gtk::Box) -> Vec<W> {
   let inside = row.observe_children();
   (0..inside.n_items())
      .filter_map(|at| inside.item(at).and_downcast())
      .collect()
}

impl BuildBar {
   /// A bar without lists and buttons.
   pub fn new(studio: &StudioRef) -> Self {
      let row = || gtk::Box::builder().spacing(TOOL_SPACING).build();
      let (widget, lists, buttons) = (row(), row(), row());
      widget.set_visible(false);
      widget.append(&lists);
      widget.append(&buttons);
      Self {
         widget,
         lists,
         buttons,
         shown: RefCell::default(),
         studio: studio.clone(),
      }
   }

   /// Shows the build as it is now: a list for every tool with others inside, a button for the rest.
   pub fn show(&self) {
      let tools = self.studio.read(StudioWindow::tools);

      // A list that is open would close.
      if *self.shown.borrow() == tools {
         return;
      }

      self.shown.replace(tools.clone());
      self.widget.set_visible(!tools.is_empty());
      let (lists, buttons): (Vec<_>, Vec<_>) = tools.into_iter().partition(|tool| !tool.items.is_empty());

      if children::<gtk::MenuButton>(&self.lists).len() != lists.len() {
         self.make_lists(lists.len());
      }

      for (list, tool) in children::<gtk::MenuButton>(&self.lists).iter().zip(&lists) {
         self.show_list(list, tool);
      }

      if children::<gtk::Button>(&self.buttons).len() != buttons.len() {
         self.make_buttons(&buttons);
      }

      for (button, tool) in children::<gtk::Button>(&self.buttons).iter().zip(&buttons) {
         button.set_sensitive(tool.enabled);
         button.set_tooltip_text(Some(&tool.tip));
      }
   }

   fn make_lists(&self, count: usize) {
      children::<gtk::MenuButton>(&self.lists)
         .iter()
         .for_each(|list| self.lists.remove(list));

      for _ in 0..count {
         // A name that has no room is cut, so the window can still be made smaller.
         let list = gtk::MenuButton::builder()
            .always_show_arrow(true)
            .can_shrink(true)
            .build();
         self.lists.append(&list);
      }
   }

   fn show_list(&self, list: &gtk::MenuButton, tool: &MenuItem) {
      let chosen = tool.items.iter().find(|item| item.checked == Some(true));
      let label = chosen.map_or(tool.label.as_str(), |item| item.label.as_str());
      let tip = chosen.map_or("", |item| item.tip.as_str());
      let group = gio::SimpleActionGroup::new();
      let mut maker = MenuMaker::new(TOOL_GROUP, COMMAND);
      let menu = maker.menu(&tool.items);
      let studio = self.studio.clone();
      maker.add_actions(&group, move |id| studio.command(id));
      list.insert_action_group(TOOL_GROUP, Some(&group));
      list.set_menu_model(Some(&menu));
      list.set_label(label);
      list.set_tooltip_text(Some(if tip.is_empty() { &tool.label } else { tip }));
   }

   fn make_buttons(&self, tools: &[MenuItem]) {
      children::<gtk::Button>(&self.buttons)
         .iter()
         .for_each(|button| self.buttons.remove(button));

      for tool in tools {
         let button = gtk::Button::from_icon_name(build_icon(&tool.id));
         let (studio, id) = (self.studio.clone(), tool.id.clone());
         button.connect_clicked(move |_| studio.command(&id));
         self.buttons.append(&button);
      }
   }
}

/// "Ctrl+Shift+Z" as GTK writes it.
pub fn accelerator(keys: &str) -> String {
   let mut parts: Vec<&str> = keys.split('+').collect();
   let key = parts.pop().unwrap_or_default();
   let modifiers: String = parts.iter().map(|part| format!("<{part}>")).collect();
   format!("{modifiers}{key}")
}

/// The icon of a command of the build.
fn build_icon(id: &str) -> &'static str {
   match id {
      "build.start" => "media-playback-start-symbolic",
      _ => "media-playback-stop-symbolic",
   }
}

/// The icon of a page.
pub fn page_icon(id: &str) -> &'static str {
   match id {
      "world" => "mark-location-symbolic",
      "assets" => "image-x-generic-symbolic",
      "scripts" => "utilities-terminal-symbolic",
      "battle" => "applications-games-symbolic",
      "project" => "preferences-system-symbolic",
      "build" => "applications-engineering-symbolic",
      "audio" => "audio-x-generic-symbolic",
      "bestiary" => "view-list-symbolic",
      _ => "text-x-generic-symbolic",
   }
}

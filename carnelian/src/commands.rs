//! The core's commands in a window: their actions, their keys and the build's buttons.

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

/// The group of the actions in a build button's menu, and the room between those buttons, pixels.
const TOOL_GROUP: &str = "tool";
const PRESS: &str = "press";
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

/// The build's buttons.
pub struct BuildBar {
   /// What goes on the header bar.
   pub widget: gtk::Box,
   studio: StudioRef,
}

impl BuildBar {
   /// A bar without buttons.
   pub fn new(studio: &StudioRef) -> Self {
      Self {
         widget: gtk::Box::builder().spacing(TOOL_SPACING).visible(false).build(),
         studio: studio.clone(),
      }
   }

   /// Shows the buttons as they are now: what the build makes is in a menu beside each.
   pub fn show(&self) {
      let tools = self.studio.read(StudioWindow::tools);
      self.widget.set_visible(!tools.is_empty());

      while self.widget.observe_children().n_items() as usize > tools.len() {
         self
            .widget
            .last_child()
            .iter()
            .for_each(|child| self.widget.remove(child));
      }

      for (at, tool) in tools.iter().enumerate() {
         let known = self.widget.observe_children().item(at as u32);
         let button = known.and_downcast::<adw::SplitButton>();
         let plain = self
            .widget
            .observe_children()
            .item(at as u32)
            .and_downcast::<gtk::Button>();
         let icon = build_icon(&tool.id);
         let (studio, id) = (self.studio.clone(), tool.id.clone());

         if tool.items.is_empty() {
            let button = plain.unwrap_or_else(|| {
               let made = gtk::Button::from_icon_name(icon);
               made.connect_clicked(move |_| studio.command(&id));
               self.widget.append(&made);
               made
            });
            button.set_sensitive(tool.enabled);
            button.set_tooltip_text(Some(&tool.tip));
            continue;
         }

         let studio_of_press = studio;
         let button = button.unwrap_or_else(|| {
            let made = adw::SplitButton::builder().icon_name(icon).build();
            made.set_action_name(Some(&format!("{TOOL_GROUP}.{PRESS}")));
            self.widget.append(&made);
            made
         });
         let group = gio::SimpleActionGroup::new();
         let run = gio::SimpleAction::new(COMMAND, Some(glib::VariantTy::STRING));
         let studio = self.studio.clone();
         run.connect_activate(move |_, id| {
            if let Some(id) = id.and_then(glib::Variant::get::<String>) {
               studio.command(&id);
            }
         });
         group.add_action(&run);

         // Only the button waits for a build to end; its choices do not.
         let press = gio::SimpleAction::new(PRESS, None);
         press.set_enabled(tool.enabled);
         press.connect_activate(move |_, _| studio_of_press.command(&id));
         group.add_action(&press);
         let mut maker = MenuMaker::new(TOOL_GROUP, COMMAND);
         let menu = maker.menu(&tool.items);
         let studio = self.studio.clone();
         maker.add_actions(&group, move |id| studio.command(id));
         button.insert_action_group(TOOL_GROUP, Some(&group));
         button.set_menu_model(Some(&menu));
         button.set_tooltip_text(Some(&tool.tip));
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
      "build.start" => "applications-engineering-symbolic",
      "build.debug" => "media-playback-start-symbolic",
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

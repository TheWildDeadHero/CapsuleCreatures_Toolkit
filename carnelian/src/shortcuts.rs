//! The dialog with every key of the window.

use adw::prelude::*;
use studio_core::studio::{MenuItem, Role};

use crate::commands::accelerator;
use crate::native::list_actions::KEYS;
use crate::studio::StudioRef;

/// The keys of the application itself.
const GENERAL: [(&str, &str); 6] = [
   ("Search Pages", "<Control>k"),
   ("Show or Hide the Sidebar", "F8"),
   ("Show or Hide the Side Pane", "F9"),
   ("Main Menu", "F10"),
   ("Preferences", "<Control>comma"),
   ("Keyboard Shortcuts", "<Control>question"),
];

/// What the keys of a list do.
fn title_of(role: Role) -> &'static str {
   match role {
      Role::Add => "Add an Entry",
      Role::Duplicate => "Duplicate",
      Role::Rename => "Rename",
      Role::Remove => "Remove",
      Role::Up => "Move Up",
      Role::Down => "Move Down",
      _ => "",
   }
}

fn add_entries(section: &adw::ShortcutsSection, entries: &[MenuItem]) -> bool {
   let mut has_keys = false;

   for entry in entries {
      has_keys |= add_entries(section, &entry.items);

      if !entry.shortcut.is_empty() {
         // Undoing is called after what it undoes.
         let title = match entry.id.as_str() {
            "edit.undo" => "Undo",
            "edit.redo" => "Redo",
            _ => entry.label.trim_end_matches("..."),
         };
         section.add(adw::ShortcutsItem::new(title, &accelerator(&entry.shortcut)));
         has_keys = true;
      }
   }

   has_keys
}

/// Opens the dialog over a window.
pub fn show(studio: &StudioRef, parent: &adw::ApplicationWindow) {
   let dialog = adw::ShortcutsDialog::new();
   let general = adw::ShortcutsSection::new(Some("General"));

   for (title, keys) in GENERAL {
      general.add(adw::ShortcutsItem::new(title, keys));
   }

   dialog.add(general);

   for menu in studio.read(|window| window.menus()) {
      let section = adw::ShortcutsSection::new(Some(&menu.label));

      if add_entries(&section, &menu.items) {
         dialog.add(section);
      }
   }

   let lists = adw::ShortcutsSection::new(Some("Lists"));

   for (keys, _, _, role) in KEYS {
      lists.add(adw::ShortcutsItem::new(title_of(role), keys));
   }

   lists.add(adw::ShortcutsItem::new("Menu of the Entry", "<Shift>F10"));
   dialog.add(lists);
   dialog.present(Some(parent));
}

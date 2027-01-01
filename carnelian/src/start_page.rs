//! What the window shows while nothing is open.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::glib;
use studio_core::studio::MenuItem;

use crate::studio::StudioRef;

/// Width of the list of files on the start page, pixels.
const RECENT_WIDTH: i32 = 560;

/// Before the place of a file in the menu of files opened last.
pub const RECENT: &str = "file.recent.";

/// A page that offers what can be opened.
pub struct StartPage {
   /// What goes into the window.
   pub widget: adw::StatusPage,
   studio: StudioRef,
}

impl StartPage {
   /// The page without its buttons.
   pub fn new(studio: &StudioRef) -> Self {
      let widget = adw::StatusPage::builder()
         .icon_name("applications-engineering-symbolic")
         .title("Open a Game or a World")
         .description("A game's reference/project.json, or a world.json. Dropping the file here works too.")
         .build();
      Self {
         widget,
         studio: studio.clone(),
      }
   }

   /// Shows what a game can be opened with, and the files opened last.
   pub fn show(&self, menus: &[MenuItem]) {
      let body = gtk::Box::builder()
         .orientation(gtk::Orientation::Vertical)
         .spacing(24)
         .halign(gtk::Align::Center)
         .build();
      let buttons = gtk::Box::builder().spacing(12).halign(gtk::Align::Center).build();
      body.append(&buttons);

      // The first menu is File: what can be done without a game is on the page too.
      let file = menus
         .first()
         .map(|menu| menu.items.as_slice())
         .unwrap_or_default();
      let commands = file.iter().take_while(|item| !item.id.is_empty());

      for item in commands.filter(|item| item.enabled && item.items.is_empty()) {
         let button = gtk::Button::builder()
            .label(&item.label)
            .css_classes(["pill"])
            .build();

         if item.id == "file.open" {
            button.add_css_class("suggested-action");
         }

         let (studio, id) = (self.studio.clone(), item.id.clone());
         button.connect_clicked(move |_| studio.command(&id));
         buttons.append(&button);
      }

      let recent: Vec<&MenuItem> = file
         .iter()
         .flat_map(|item| &item.items)
         .filter(|item| item.id.starts_with(RECENT))
         .collect();

      if !recent.is_empty() {
         let list = adw::PreferencesGroup::builder()
            .title("Opened Recently")
            .width_request(RECENT_WIDTH)
            .build();

         for item in recent {
            let path = PathBuf::from(&item.label);
            // A game's manifest is in the game's folder "reference".
            let folder = path
               .ancestors()
               .skip(1)
               .filter_map(|folder| folder.file_name())
               .find(|name| *name != "reference")
               .unwrap_or_default();
            let row = adw::ActionRow::builder()
               .title(glib::markup_escape_text(&folder.to_string_lossy()))
               .subtitle(glib::markup_escape_text(&item.label))
               .subtitle_lines(1)
               .activatable(true)
               .build();
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let (studio, id) = (self.studio.clone(), item.id.clone());
            row.connect_activated(move |_| studio.command(&id));
            list.add(&row);
         }

         body.append(&list);
      }

      self.widget.set_child(Some(&body));
   }
}

//! ProjectCarnelian: the Studio as a GNOME application, on the same core as ProjectLapis.

mod ask;
mod canvas;
mod cells;
mod code_view;
mod commands;
mod completion;
mod fields;
mod form_view;
mod menu_button;
mod narrow;
mod native;
mod onboarding;
mod performance;
mod preferences;
mod python_view;
mod row_list;
mod shortcuts;
mod sound;
mod start_page;
mod studio;
mod styles;
mod suggestions;
mod tab_list;
mod window;

use std::path::Path;

use adw::prelude::*;
use gtk::{gio, glib};
use studio_core::studio::launch::{self, EXIT_USAGE, Wanted};

/// The application's id.
const APP_ID: &str = "org.capsulecreatures.carnelian";

/// The application's own icons. GTK finds them below a path made of the application's id.
static ICONS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/carnelian.gresource"));

/// Makes the application's icons known.
fn add_icons() {
   if let Ok(icons) = gio::Resource::from_data(&glib::Bytes::from_static(ICONS)) {
      gio::resources_register(&icons);
   }
}

fn main() -> glib::ExitCode {
   let mut words = std::env::args_os().map(|word| word.to_string_lossy().into_owned());
   let program = words.next().unwrap_or_default();
   let name = Path::new(&program)
      .file_name()
      .unwrap_or_default()
      .to_string_lossy();
   let launch = match launch::read(&name, &words.collect::<Vec<_>>()) {
      Wanted::Window(launch) => launch,
      Wanted::Help(text) => {
         println!("{text}");
         return glib::ExitCode::SUCCESS;
      }
      Wanted::Refused(text) => {
         eprintln!("{text}");
         return glib::ExitCode::from(EXIT_USAGE);
      }
   };
   add_icons();
   let app = adw::Application::builder()
      .application_id(APP_ID)
      .flags(gio::ApplicationFlags::NON_UNIQUE)
      .build();
   app.connect_startup(|_| {
      sourceview::init();
      styles::load();
   });
   app.connect_activate(move |app| window::show(app, &launch));

   // The words are read already.
   app.run_with_args(&[program])
}

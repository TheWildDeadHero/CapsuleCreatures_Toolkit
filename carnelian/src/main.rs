//! ProjectCarnelian: the Studio as a GNOME application, on the same core as ProjectLapis.

mod ask;
mod canvas;
mod cells;
mod code_view;
mod completion;
mod fields;
mod form_view;
mod menu_button;
mod narrow;
mod performance;
mod row_list;
mod sound;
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

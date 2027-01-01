//! Puts the application's icons into one file that the program holds.

use std::env;
use std::path::PathBuf;
use std::process::Command;

/// The folder of the icons and the list of them in it.
const FOLDER: &str = "icons";
const LIST: &str = "icons/carnelian.gresource.xml";

/// What the program includes.
const RESULT: &str = "carnelian.gresource";

fn main() {
   println!("cargo:rerun-if-changed={FOLDER}");
   let result = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default()).join(RESULT);
   let made = Command::new("glib-compile-resources")
      .arg(format!("--sourcedir={FOLDER}"))
      .arg(format!("--target={}", result.display()))
      .arg(LIST)
      .status();

   match made {
      Ok(status) if status.success() => {}
      Ok(status) => panic!("glib-compile-resources failed: {status}"),
      Err(problem) => panic!("glib-compile-resources (part of GLib's development files): {problem}"),
   }
}

//! What this computer can build a game for: the target packages for its system.

use std::sync::LazyLock;

use crate::error::Outcome;
use crate::json::repr_text;
use crate::packages::{SYSTEM, TargetPackage, games};
use crate::refuse;

/// Something a game can be built for: a target package as the editor shows it.
#[derive(Debug, PartialEq)]
pub struct Target {
   /// Its word. This computer's own target has the engine's word for it, which is the same on every system.
   pub id: &'static str,
   /// What the user reads.
   pub title: String,
   /// The preset for finding faults.
   pub debug_preset: &'static str,
   /// The preset for playing.
   pub release_preset: &'static str,
   /// Whether the result starts by itself; an emulator starts it otherwise.
   pub is_native: bool,
   /// The endings its result can have, the preferred one first.
   pub endings: Vec<&'static str>,
   /// Where all this is from.
   pub package: &'static TargetPackage,
}

impl Target {
   fn of(package: &'static TargetPackage) -> Self {
      let is_native = package.is_native();
      let (id, title) = if is_native {
         (package.platform(), format!("This PC ({})", package.name()))
      } else {
         (package.id(), package.name().to_string())
      };
      Self {
         id,
         title,
         debug_preset: package.preset(true),
         release_preset: package.preset(false),
         is_native,
         endings: package.endings(),
         package,
      }
   }

   /// The preset of a debug or a release build.
   pub fn preset(&self, is_debug: bool) -> &'static str {
      if is_debug {
         self.debug_preset
      } else {
         self.release_preset
      }
   }
}

static TARGETS: LazyLock<Vec<Target>> = LazyLock::new(|| {
   let here = games().iter().filter(|package| package.builds_on(SYSTEM));
   here.map(Target::of).collect()
});

/// What this computer builds, itself first.
pub fn targets() -> &'static [Target] {
   &TARGETS
}

/// The target of this computer itself.
pub fn own_target() -> &'static Target {
   &targets()[0]
}

/// The target with a word.
pub fn target(id: &str) -> Outcome<&'static Target> {
   if let Some(target) = targets().iter().find(|target| target.id == id) {
      return Ok(target);
   }

   let ids: Vec<&str> = targets().iter().map(|target| target.id).collect();
   refuse!(
      "this computer cannot build {} (it builds {})",
      repr_text(id),
      ids.join(", ")
   );
}

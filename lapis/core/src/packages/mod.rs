//! The target packages (peridot/README.md): what games can be built for. Those of the toolkit's folder peridot/targets
//! are taken into the program when it is built (build.rs).

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;
use std::sync::LazyLock;

use crate::json::{self, Json};

mod target_package;

pub use target_package::{ANY_SYSTEM, TargetPackage};

include!(concat!(env!("OUT_DIR"), "/target_packages.rs"));

/// Where a program that a package carries lies, beside this program: a folder for each package.
const CARRIED: &str = "targets";

/// What the packages call this computer's system.
pub const SYSTEM: &str = if cfg!(windows) {
   "windows"
} else if cfg!(target_os = "macos") {
   "macos"
} else {
   "linux"
};

static GAMES: LazyLock<Vec<TargetPackage>> = LazyLock::new(|| {
   let folder = env::current_exe().unwrap_or_default().with_file_name(CARRIED);
   games_of(MANIFESTS, &folder)
});

static LIMITS: LazyLock<Json> = LazyLock::new(|| read(REGISTRY));

/// A file that is part of this program.
fn read(text: &str) -> Json {
   json::parse(text).expect("the target packages are checked before they are merged")
}

/// The packages among some manifests that a game can choose, with everything they take from others.
fn games_of(manifests: &[&str], carried: &std::path::Path) -> Vec<TargetPackage> {
   let written: BTreeMap<String, TargetPackage> = manifests
      .iter()
      .map(|text| {
         let mut package = TargetPackage::new(read(text));
         // Before another package takes them over: they lie in this one's folder.
         let folder: PathBuf = carried.join(package.id());
         package.place_carried(&folder);
         (package.id().to_string(), package)
      })
      .collect();
   let mut games: Vec<TargetPackage> = written
      .values()
      .map(|package| whole(package, &written))
      .filter(TargetPackage::is_game)
      .collect();
   games.sort_by(|a, b| {
      let place = |package: &TargetPackage| (!package.is_native(), package.order());
      place(a).cmp(&place(b)).then_with(|| a.name().cmp(b.name()))
   });
   games
}

fn whole(package: &TargetPackage, written: &BTreeMap<String, TargetPackage>) -> TargetPackage {
   match package.extends() {
      Some(other) => package.extending(&whole(&written[other], written)),
      None => package.clone(),
   }
}

/// Every target a game can choose, this kind of computer first.
pub fn games() -> &'static [TargetPackage] {
   &GAMES
}

/// The smallest value a limit has in the packages of one of the engine's platforms; nothing when no package is for it.
/// A package that leaves it out has the value of the list of every limit (peridot/limits.json).
pub fn limit(platform: &str, key: &str) -> Option<i64> {
   let usual = || LIMITS.get("limits")?.get(key)?.integer("default");
   games()
      .iter()
      .filter(|package| package.platform() == platform)
      .filter_map(|package| package.limits()?.integer(key).or_else(usual))
      .min()
}

#[cfg(test)]
mod tests {
   use std::path::Path;

   use super::*;

   const BASE: &str = r#"{"id": "base", "kind": "base", "name": "Base", "platform": "x", "order": 3, "docs": "a.md",
      "run": {"kind": "emulator", "emulators": [{"bundled": {"linux-x86_64": {"program": "bin/emu"}}}]},
      "limits": {"max_stats": 9, "buttons": ["a", "b"]}}"#;
   const GAME: &str = r#"{"id": "one", "kind": "game", "name": "One", "extends": "base",
      "limits": {"buttons": ["a"]}}"#;
   const NATIVE: &str =
      r#"{"id": "two", "kind": "game", "name": "Two", "platform": "y", "run": {"kind": "native"}}"#;

   #[test]
   fn packages_take_from_the_one_they_extend() {
      let games = games_of(&[BASE, GAME, NATIVE], Path::new("/program/targets"));
      let ids: Vec<&str> = games.iter().map(TargetPackage::id).collect();
      assert_eq!(ids, ["two", "one"], "this kind of computer first, and no base");

      let one = &games[1];
      assert_eq!((one.name(), one.platform()), ("One", "x"));
      let limits = one.limits().expect("limits");
      assert_eq!(limits.integer("max_stats"), Some(9), "objects merge");
      assert_eq!(limits.entries("buttons").len(), 1, "lists are replaced");

      let emulator = &one.run().expect("how it runs").entries("emulators")[0];
      let program = emulator
         .get("bundled")
         .and_then(|all| all.get("linux-x86_64")?.text("program"));
      assert_eq!(program, Some("/program/targets/base/bin/emu"));
   }

   #[test]
   fn the_built_in_packages_are_there() {
      let ids: Vec<&str> = games().iter().map(TargetPackage::id).collect();
      assert!(ids.contains(&"gba") && ids.contains(&"linux") && !ids.contains(&"desktop-sdl2"));
      assert_eq!(limit("gba", "max_record_bytes"), Some(100));
      assert_eq!(limit("none", "max_record_bytes"), None);
   }
}

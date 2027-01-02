//! The places a target package names, on this computer. A package writes {names} in them: {home}, {workspace} (the
//! folder that holds the repositories) and the locations of its own toolchain.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::host::{home, variable};
use crate::engine;
use crate::json::Json;
use crate::packages::{ANY_SYSTEM, SYSTEM, TargetPackage};

/// The ending of Windows' programs, which a package may leave out.
const WINDOWS_ENDING: &str = ".exe";

/// What a package's {names} stand for.
pub(super) struct Places {
   names: BTreeMap<String, String>,
}

/// The texts in the list a key holds.
pub(super) fn words<'a>(table: &'a Json, key: &str) -> impl Iterator<Item = &'a str> {
   table.entries(key).iter().filter_map(Json::as_text)
}

/// The texts for this system in a table of systems, then those for every system.
pub(super) fn words_here(table: &Json) -> impl Iterator<Item = &str> {
   words(table, SYSTEM).chain(words(table, ANY_SYSTEM))
}

/// The value of the variable that a key names.
pub(super) fn named_variable(table: &Json, key: &str) -> Option<String> {
   table.text(key).and_then(variable)
}

/// The folder that holds the repositories, the engine's among them.
fn workspace() -> Option<PathBuf> {
   Some(engine::root().ok()?.parent()?.parent()?.to_path_buf())
}

/// A path without what does not change it, such as a slash at its end.
fn tidy(path: impl AsRef<Path>) -> PathBuf {
   path.as_ref().components().collect()
}

impl Places {
   /// The names of a package. A location that is not there keeps its first usual place, for messages.
   pub(super) fn of(package: &TargetPackage) -> Self {
      let mut places = Self {
         names: BTreeMap::new(),
      };
      places.name("home", &home());

      if let Some(workspace) = workspace() {
         places.name("workspace", &workspace);
      }

      let locations = package.toolchain().and_then(|needs| needs.get("locations"));

      for (name, location) in locations.and_then(Json::as_object).into_iter().flatten() {
         // Earlier locations may be part of later ones ({devkitpro}/devkitARM).
         if let Some(place) = places.location(location) {
            places.name(name, &place);
         }
      }

      places
   }

   fn name(&mut self, name: &str, path: &Path) {
      let path = path.to_string_lossy().into_owned();
      self.names.insert(name.to_string(), path);
   }

   fn location(&self, location: &Json) -> Option<PathBuf> {
      let given = named_variable(location, "env").map(tidy);
      // The user's own variable counts even when nothing is there, because the compiler uses it too. On Windows the
      // usual places follow: devkitPro's installer sets a path that only its own shell knows (/opt/devkitpro).
      let has_usual = given.is_none() || cfg!(windows);
      let usual = location.get("default").into_iter().flat_map(words_here);
      let usual = usual.filter_map(|place| self.path(place)).filter(|_| has_usual);
      let places: Vec<PathBuf> = given.into_iter().chain(usual).collect();
      let there = places.iter().find(|place| place.exists());
      there.or(places.first()).cloned()
   }

   /// A text with its names replaced; a name that stands for nothing stays, and is told of.
   fn replaced(&self, text: &str) -> (String, bool) {
      let mut written = String::new();
      let mut is_whole = true;
      let mut rest = text;

      while let Some((before, after)) = rest.split_once('{') {
         written.push_str(before);

         match after.split_once('}') {
            Some((name, after)) if self.names.contains_key(name) => {
               written.push_str(&self.names[name]);
               rest = after;
            }
            _ => {
               is_whole = false;
               written.push('{');
               rest = after;
            }
         }
      }

      written.push_str(rest);
      (written, is_whole)
   }

   /// A text for the user, with the names that stand for something replaced.
   pub(super) fn shown(&self, text: &str) -> String {
      self.replaced(text).0
   }

   /// A text with its names replaced; nothing when one stands for nothing here.
   pub(super) fn filled(&self, text: &str) -> Option<String> {
      let (written, is_whole) = self.replaced(text);
      is_whole.then_some(written)
   }

   /// The path of a place; nothing when one of its names stands for nothing here.
   pub(super) fn path(&self, place: &str) -> Option<PathBuf> {
      self.filled(place).map(tidy)
   }

   /// The file at a place.
   pub(super) fn file(&self, place: &str) -> Option<PathBuf> {
      let path = self.path(place)?;

      if path.is_file() {
         return Some(path);
      }

      let mut name = path.into_os_string();
      name.push(WINDOWS_ENDING);
      Some(PathBuf::from(name)).filter(|path| cfg!(windows) && path.is_file())
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn names_are_replaced() {
      let mut places = Places {
         names: BTreeMap::new(),
      };
      places.name("kit", Path::new("/opt/kit"));
      assert_eq!(places.path("{kit}/bin/"), Some(PathBuf::from("/opt/kit/bin")));
      assert_eq!(places.path("{kit}/{none}"), None);
      assert_eq!(places.shown("in {kit}; set {none}"), "in /opt/kit; set {none}");
   }
}

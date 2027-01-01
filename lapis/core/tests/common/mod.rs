//! A small world on disk that tests open and change.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_core::json::{self, Json};

/// Tells the folders of one run apart.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A folder that is removed with the test.
pub struct Place(pub PathBuf);

impl Drop for Place {
   fn drop(&mut self) {
      let _ = fs::remove_dir_all(&self.0);
   }
}

impl Place {
   /// An empty folder.
   pub fn new() -> Self {
      let number = NEXT.fetch_add(1, Ordering::Relaxed);
      let folder = std::env::temp_dir().join(format!("studio-test-{}-{number}", std::process::id()));
      // A process that was stopped may have had the same number and left its files.
      let _ = fs::remove_dir_all(&folder);
      fs::create_dir_all(&folder).expect("a temporary folder");
      Self(folder.canonicalize().expect("the folder is there"))
   }

   /// A file of the folder.
   pub fn file(&self, path: &str) -> PathBuf {
      self.0.join(path)
   }

   /// Writes a manifest.
   pub fn write(&self, path: &str, text: &str) {
      let file = self.file(path);
      fs::create_dir_all(file.parent().unwrap_or(Path::new(""))).expect("the folder is made");
      fs::write(file, text).expect("the file is written");
   }

   /// Reads a manifest back.
   #[allow(dead_code)]
   pub fn read(&self, path: &str) -> Json {
      json::load(&self.file(path)).expect("the file is a manifest")
   }
}

/// A world with one tileset of two metatiles and two maps, "field" and "house", of one painted chunk each.
#[allow(dead_code)]
pub fn small_world() -> Place {
   let place = Place::new();
   place.write(
      "world.json",
      r#"{"schema": "capsule.world/1", "id": "small", "behaviors": [{"name": "normal"}, {"name": "grass"}],
          "tilesets": {"plain": "tilesets/plain.json"},
          "maps": {"field": "maps/field.json", "house": "maps/house.json"},
          "start": {"map": "field", "x": 1, "y": 1, "facing": "down"}}"#,
   );
   place.write(
      "tilesets/plain.json",
      r##"{"schema": "capsule.tileset/2", "id": "plain",
          "sheets": [{"name": "base", "size": [16, 8], "palette": ["#000000", "#40a040", "#806020"],
                      "shapes": [{"shape": "rect", "x": 0, "y": 0, "w": 8, "h": 8, "color": 1},
                                 {"shape": "rect", "x": 8, "y": 0, "w": 8, "h": 8, "color": 2}]}],
          "metatiles": [{"name": "grass", "tiles": ["base:0", "base:0", "base:0", "base:0"]},
                        {"name": "earth", "tiles": ["base:1", "base:1", "base:1", "base:1"]}]}"##,
   );

   for name in ["field", "house"] {
      let row = "[0, 0, 0, 0, 0, 0, 0, 0]";
      let rows = [row; 8].join(", ");
      place.write(
         &format!("maps/{name}.json"),
         &format!(
            r#"{{"schema": "capsule.map/2", "id": "{name}", "tilesets": ["plain"],
                 "layers": [{{"bg": 3, "priority": 3}}], "metatiles": ["plain/grass"],
                 "chunks": [{{"at": [0, 0], "cells": [{rows}], "layers": [[{rows}]]}}],
                 "border": {{"size": [1, 1], "layers": [[0]]}}}}"#
         ),
      );
   }

   place
}

/// Whether an engine checkout is there: what reads its headers is only tested with one.
#[allow(dead_code)]
pub fn has_engine() -> bool {
   let found = studio_core::engine::root().is_ok();

   if !found {
      eprintln!("no engine checkout: the test is skipped (set CAPSULE_ENGINE)");
   }

   found
}

#[allow(dead_code)]
fn copy(from: &Path, to: &Path) {
   fs::create_dir_all(to).expect("the folder is made");

   for entry in fs::read_dir(from).expect("the folder is there") {
      let entry = entry.expect("an entry");
      let target = to.join(entry.file_name());

      if entry.path().is_dir() {
         copy(&entry.path(), &target);
      } else {
         fs::copy(entry.path(), target).expect("the file is copied");
      }
   }
}

/// Copies of the engine's own games, in its layout, with the starter data they name.
#[allow(dead_code)]
pub fn engine_apps(apps: &[&str]) -> Place {
   let place = Place::new();
   let engine = studio_core::engine::root().expect("an engine");
   let apps = apps.iter().map(|app| format!("apps/{app}"));

   for part in apps.chain(["samples/starter".to_string()]) {
      copy(&engine.join(&part), &place.file(&part));
   }

   place
}

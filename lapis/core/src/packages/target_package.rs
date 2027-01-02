//! One target package.

use std::path::Path;

use crate::json::{Json, JsonObject};

/// The key for every system, beside the systems' names.
pub const ANY_SYSTEM: &str = "any";

/// The order of a package that names none: after the others.
const LAST_ORDER: i64 = 1000;

/// Keys a package never takes from the one it extends.
const OWN_KEYS: [&str; 10] = [
   "schema",
   "id",
   "name",
   "version",
   "api",
   "kind",
   "extends",
   "default_for_new_games",
   "docs",
   "order",
];

/// What a game can be built for, as its target.json says it.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetPackage {
   data: Json,
}

impl TargetPackage {
   /// A package by its manifest.
   pub(super) fn new(data: Json) -> Self {
      Self { data }
   }

   fn needed(&self, key: &str) -> &str {
      self.data.text(key).unwrap_or_default()
   }

   /// Its word.
   pub fn id(&self) -> &str {
      self.needed("id")
   }

   /// What the user reads.
   pub fn name(&self) -> &str {
      self.needed("name")
   }

   /// The engine's word for what it builds for; several packages can share one.
   pub fn platform(&self) -> &str {
      self.needed("platform")
   }

   /// The package it takes everything from that it does not say itself.
   pub(super) fn extends(&self) -> Option<&str> {
      self.data.text("extends")
   }

   /// Whether a game can choose it; others are only extended.
   pub(super) fn is_game(&self) -> bool {
      self.needed("kind") == "game"
   }

   /// Whether its result is a program of this computer, which starts itself.
   pub fn is_native(&self) -> bool {
      self.run().and_then(|run| run.text("kind")) == Some("native")
   }

   /// Its place among the targets.
   pub(super) fn order(&self) -> i64 {
      self.data.integer("order").unwrap_or(LAST_ORDER)
   }

   /// Whether a system can build for it.
   pub fn builds_on(&self, system: &str) -> bool {
      let systems = self.data.entries("hosts");
      systems.iter().any(|own| own.as_text() == Some(system))
   }

   /// The engine's preset for finding faults, or the one for playing.
   pub fn preset(&self, is_debug: bool) -> &str {
      let word = if is_debug { "debug" } else { "release" };
      let presets = self.data.get("presets");
      presets.and_then(|all| all.text(word)).unwrap_or_default()
   }

   /// The endings its result can have, the preferred one first.
   pub fn endings(&self) -> Vec<&str> {
      let outputs = self.data.entries("outputs").iter();
      outputs
         .filter(|output| output.get("run").is_some_and(Json::is_true))
         .filter_map(|output| output.text("suffix"))
         .collect()
   }

   /// What building for it takes.
   pub fn toolchain(&self) -> Option<&Json> {
      self.data.get("toolchain")
   }

   /// How its result starts.
   pub fn run(&self) -> Option<&Json> {
      self.data.get("run")
   }

   /// The emulators that start its result, the preferred one first.
   pub fn emulators(&self) -> &[Json] {
      self.run().map_or(&[], |run| run.entries("emulators"))
   }

   /// The names of those emulators' programs.
   pub fn emulator_programs(&self) -> impl Iterator<Item = &str> {
      let programs = self.emulators().iter().flat_map(|one| one.entries("programs"));
      programs.filter_map(Json::as_text)
   }

   /// What a game may use on it.
   pub fn limits(&self) -> Option<&Json> {
      self.data.get("limits")
   }

   /// The package with everything it does not say itself taken from another.
   pub(super) fn extending(&self, other: &TargetPackage) -> Self {
      let mut shared = other.data.clone();
      OWN_KEYS.iter().for_each(|key| {
         shared.remove(key);
      });
      Self::new(merged(shared, &self.data))
   }

   /// Gives the emulators it carries their full paths.
   pub(super) fn place_carried(&mut self, folder: &Path) {
      let emulators = self
         .data
         .get_mut("run")
         .and_then(|run| run.list_mut("emulators"))
         .into_iter()
         .flatten();
      let carried = emulators
         .filter_map(|emulator| emulator.get_mut("bundled")?.as_object_mut())
         .flat_map(JsonObject::values_mut);

      for program in carried {
         if let Some(file) = program.text("program").map(|file| folder.join(file)) {
            program.set("program", file.to_string_lossy().into_owned());
         }
      }
   }
}

/// Objects merge key by key, everything else is replaced.
fn merged(mut below: Json, own: &Json) -> Json {
   for (key, value) in own.as_object().into_iter().flatten() {
      let both = match below.get(key) {
         Some(lower) if lower.as_object().is_some() && value.as_object().is_some() => {
            merged(lower.clone(), value)
         }
         _ => value.clone(),
      };
      below.set(key, both);
   }

   below
}

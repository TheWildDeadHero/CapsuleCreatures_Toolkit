//! What maps hold besides their cells: encounters, events, objects, locations and overrides.

pub mod encounters;
pub mod events;
pub mod locations;
pub mod objects;
pub mod override_sets;
mod statements;

use crate::compilers::manifest_paths::{is_absolute, relative_to_folder, resolved};
use crate::json::{Json, plain};
use crate::worlds::World;

/// A value as Python prints it; "None" without one.
fn shown_plainly(value: Option<&Json>) -> String {
   plain(value.unwrap_or(&Json::Null))
}

/// A path without empty and "." parts.
fn tidied(path: &str) -> String {
   let root = if path.starts_with('/') { "/" } else { "" };
   let parts: Vec<&str> = path
      .split('/')
      .filter(|part| !matches!(*part, "" | "."))
      .collect();
   let text = format!("{root}{}", parts.join("/"));
   if text.is_empty() { ".".to_string() } else { text }
}

/// A path as a world names it: from the world file, with '/' separators.
fn stored_path(world: &World, path: &str) -> String {
   match is_absolute(path) {
      true => relative_to_folder(&resolved(path.as_ref()), world.file().folder()),
      false => tidied(path),
   }
}

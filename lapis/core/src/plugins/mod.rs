//! Plugins of a game: what they are, the data their connectors add to the game's manifests, and what they add to the
//! editor. Connectors and their data work here; plugins' Python code runs in the Python editor (see [`python`]).

pub mod connectors;
pub mod data;
pub mod manifest;
mod on_world;
pub mod panels;
pub mod project;
mod purity;
pub mod python;
pub mod registry;
pub mod versions;

pub use on_world::{Color, OverlayCell};
pub use registry::{active, battle_templates, forget_game, use_game};

/// Reads every plugin again: their code changed.
pub fn read_again() {
   python::stop();
   connectors::loading::forget();
}

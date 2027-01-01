//! A game's scripts to edit: the manifest and its sources as buffers, checked with the script compiler, with an
//! outline of what they declare and renames that follow every use.

pub mod battle_names;
pub mod completion;
pub mod game_files;
pub mod language_words;
pub mod outline;
pub mod placeholders;
pub mod project;
pub mod renames;
pub mod route_words;
pub mod save_shapes;

pub use outline::{CheckResult, Outline, OutlineItem, OutlineKind};
pub use project::ScriptProject;

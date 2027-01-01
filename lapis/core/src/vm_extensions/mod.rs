//! A game's own commands for the engine's virtual machines, as its extension manifests declare them: each is an
//! alias (a short fixed sequence of the engine's steps) or a native (a C++ function of the game, with the reason no
//! step does). Nothing here writes a manifest: they are the game's source files.

mod checks;
mod files;
mod listing;
mod manifest;
mod steps;

pub use files::{GAME_NATIVES_FILE, game_files, sandbox_manifest, script_sample};
pub use listing::{CommandRow, Extensions, TableSummary, native_class};
pub use manifest::{CommandKind, animation_commands};

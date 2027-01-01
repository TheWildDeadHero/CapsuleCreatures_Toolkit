//! Worlds: the world manifest with its maps and tilesets.

pub mod battle_targets;
pub mod behaviors;
mod compile;
pub mod diagnostics;
pub mod door_bindings;
pub mod draw_order;
pub mod field;
pub mod format;
pub mod game_file;
pub mod game_world;
mod import_events;
pub mod importer;
pub mod interactions;
pub mod map_border;
pub mod map_cells;
pub mod map_dictionary;
pub mod map_groups;
mod map_heads;
pub mod map_layers;
pub mod regions;
pub mod script_names;
pub mod stamp;
pub mod starter_world;
pub mod tile_animations;
pub mod tileset_place;
pub mod tilesets;
mod world;
mod world_edits;

pub use diagnostics::{Diagnostic, Severity, Validator};
pub use format::{AttributeField, Cell, CellArea};
pub use map_heads::MapHead;
pub use stamp::Stamp;
pub use world::{Compiled, World};
pub use world_edits::NewMap;

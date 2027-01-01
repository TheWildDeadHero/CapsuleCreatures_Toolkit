//! What the Studio does with a game's asset manifest: its sprites, direction grids, texts, fonts, text boxes, doors
//! and full-screen graphics. The functions change a manifest's JSON; a [`crate::documents::Document`] step around
//! them makes that undoable.

pub mod asset_tables;
pub mod door_pictures;
pub mod door_sounds;
pub mod doors;
pub mod manifest;
pub mod palette_png;
pub mod picture_files;
pub mod pictures;
pub mod sprite_grid;
pub mod sprites;
pub mod starter_scene;

pub use manifest::{AssetFiles, AssetReport};

/// The place a Python index means in a list: negative ones count from the end.
pub fn python_index(index: i64, count: usize) -> Option<usize> {
   let count = count as i64;
   let place = if index < 0 { index + count } else { index };
   (0..count).contains(&place).then_some(place as usize)
}

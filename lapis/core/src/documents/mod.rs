//! Documents: manifest files being edited, with undo across several of them, and the ones a game shares.

mod data_file;
mod document;
mod edit_group;
mod images;
mod imported_files;
mod outside;
mod schemas;
mod workspace;

pub use data_file::{DataFile, Part};
pub use document::{Document, DocumentRef, HISTORY_LIMIT};
pub use edit_group::{When, group, on_group};
pub use images::Images;
pub use imported_files::ImportedFiles;
pub use outside::Stamp;
pub use schemas::{
   ASSETS_SCHEMA, EFFECT_SOURCE_SCHEMA, SOURCE_TEXT_KEY, data_paths, empty as empty_manifest, image_paths,
};
pub use workspace::{Owner, Workspace};

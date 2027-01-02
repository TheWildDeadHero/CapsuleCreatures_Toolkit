//! The Studio without a window: JSON manifests, documents with undo, worlds, the engine's compilers, pictures and
//! editing sessions. ProjectLapis (KDE) and ProjectCarnelian (GNOME) show it; the command line runs the same code.

pub mod animation;
pub mod assets;
pub mod audio;
pub mod battle;
pub mod bestiary;
pub mod compilers;
pub mod documents;
pub mod drawing;
pub mod editing;
pub mod engine;
pub mod error;
pub mod gba_memory;
pub mod json;
pub mod map_contents;
pub mod packages;
pub mod plugins;
pub mod project;
pub mod python_text;
pub mod screens;
pub mod scripts;
pub mod studio;
pub mod texts;
pub mod vm_extensions;
pub mod worlds;

pub use error::{Outcome, StudioError};

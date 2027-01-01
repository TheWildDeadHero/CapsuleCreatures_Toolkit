//! The engine's audio tools, natively: the manifest's checks (`capsule.audio/1`), the song command stream and its text
//! form, WAV and MIDI files as samples and songs, and the C++ table a game's build compiles.

pub mod assembler;
pub mod banks;
pub mod checks;
pub mod commands;
pub mod decoder;
pub mod dpcm;
pub mod midi;
pub mod table_code;
pub mod voices;
pub mod wav_sample;

pub use assembler::Assembled;
pub use checks::{AudioSet, DataFiles, FolderFiles, check};

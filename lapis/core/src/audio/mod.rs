//! Audio: a game's songs, instruments, samples and sound effects (`capsule.audio/1`), and how they sound.

pub mod cache_folder;
pub mod envelopes;
pub mod keymaps;
pub mod manifest;
pub mod previews;
pub mod priority;
pub mod renderer;
pub mod renders;
pub mod samples;
pub mod song_view;
pub mod songs;
pub mod sounds;
pub mod state_timeline;
pub mod voices;
pub mod wave_file;

pub use manifest::{AudioManifest, Kind};

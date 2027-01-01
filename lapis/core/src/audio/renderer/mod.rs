//! The engine's sound driver and the console's sound chip, natively: a sound is heard as the game will play it, with
//! no compiler and no other program. The samples, the driver's state and what it writes are the engine's, bit by bit.

pub mod chip;
pub mod clips;
pub mod driver;
pub mod files;
pub mod fine_mixer;
mod mixer;
mod notes;
pub mod run;
mod sequencer;
pub mod state;
pub mod table;
mod tones;

pub use clips::ClipSound;
pub use driver::Driver;
pub use files::render_files;
pub use run::{End, Ends, FrameTaker, Play, Request, render};
pub use table::Table;

//! Editors without a window: their state and actions. The applications show a session and pass input on; the command
//! line and the tests drive the same code.

mod map_session;
mod map_stroke;
mod palette;

pub use map_session::{MapSession, MapTool};
pub use map_stroke::MapStroke;
pub use palette::{PICTURE, PaletteLayout, PalettePlace, PaletteSection};

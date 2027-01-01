//! Building the open game: a build that runs beside the window, and the page that shows and steers it.

mod desk;
mod log;
mod page;

pub use desk::{BuildDesk, BuildRef, News};
pub use page::{BUILD_PAGE, BuildPage};
pub(super) use page::{
   BUILD_TARGET, COMMANDS, DEBUG, DEBUG_PRESET, DEBUG_TARGET, EMULATOR, SHOW_LOG, START, STOP, build_menu,
   build_tools,
};

//! Building the open game: a build that runs beside the window, and the page that shows and steers it.

mod desk;
mod kind;
mod log;
mod page;

pub use desk::{BuildDesk, BuildRef, News};
pub use kind::{BUILD_AND_TEST, BUILD_TYPES, BuildType};
pub use page::{BUILD_PAGE, BuildPage};
pub(super) use page::{
   BUILD_TARGET, BUILD_TYPE, COMMANDS, EMULATOR, SHOW_LOG, START, STOP, TEST, build_menu, build_tools,
};

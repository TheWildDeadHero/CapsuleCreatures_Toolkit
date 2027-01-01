//! What shows before a game is open and while one is made: the start page, the forms for a new game and a sample, and
//! data files shown read-only.

mod data_page;
mod game_form;
mod start_page;

pub use data_page::DataPage;
pub use game_form::{GameForm, GameFormDeed, MadeFrom};
pub use start_page::{START_PAGE, StartDeed, StartPage, StartWishes};

/// What the window shared with these pages is asked to do, by the names of its commands.
pub(super) const OPEN_COMMAND: &str = "file.open";
pub(super) const NEW_COMMAND: &str = "file.new";
pub(super) const SAMPLE_COMMAND: &str = "file.sample";
pub(super) const NOTHING_COMMAND: &str = "file.nothing";

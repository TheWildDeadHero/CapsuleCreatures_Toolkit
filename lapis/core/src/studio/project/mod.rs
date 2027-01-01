//! The Project page: a game's build settings, the GBA's memory, what its last build used and what it leaves out, its
//! code page and the order of its field's frame.

mod build_folder;
mod build_settings;
mod build_usage;
mod desk;
mod field_fade;
mod field_frame;
mod field_profile;
mod field_steps;
mod field_warp;
mod gba_memory;

use super::GameRef;
use super::assets::CodePagePage;
use super::notebook::Notebook;
use super::page::Page;
use super::plugins::{PROJECT_HOST, tabs_for};
use desk::Tab;

/// What the window calls the Project page.
pub const PROJECT_PAGE: &str = "project";

/// The Project page of a game; nothing when only a world is open.
pub fn project_page(game: &GameRef) -> Option<Notebook> {
   game.project()?;
   let mut tabs: Vec<Box<dyn Page>> = vec![
      Box::new(Tab(build_settings::BuildSettingsPanel::new(game))),
      Box::new(Tab(gba_memory::GbaMemoryPanel::new(game))),
      Box::new(Tab(build_usage::BuildUsagePanel::new(game))),
      Box::new(CodePagePage::new(game)),
      Box::new(Tab(field_frame::FieldFramePanel::new(game))),
   ];
   tabs.extend(tabs_for(game, &[PROJECT_HOST]));
   Some(Notebook::new(PROJECT_PAGE, "Project", tabs))
}

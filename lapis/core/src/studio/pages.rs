//! The pages of an open game, in order. Each area adds its own here.

use std::rc::Rc;

use super::assets::assets_page;
use super::audio::AudioPage;
use super::battle::battle_page;
use super::game::GameRef;
use super::maps::MapPage;
use super::page::Page;
use super::plugins;
use super::project::project_page;
use super::scripts::scripts_page;
use super::worlds::{self, WorldPage};
use crate::worlds::World;

/// The pages for a game.
pub fn pages_of(game: &GameRef) -> Vec<Box<dyn Page>> {
   let mut pages: Vec<Box<dyn Page>> = vec![
      Box::new(WorldPage::new(game, world_tabs)),
      Box::new(assets_page(game)),
      Box::new(scripts_page(game)),
      Box::new(battle_page(game)),
   ];

   if let Some(project) = project_page(game) {
      pages.push(Box::new(project));
   }

   pages.push(Box::new(AudioPage::new(game)));
   pages
}

/// The World page's tabs: the map editor and everything else that is edited per map or world.
fn world_tabs(game: &GameRef, world: &Rc<World>) -> Vec<Box<dyn Page>> {
   let mut tabs: Vec<Box<dyn Page>> = vec![Box::new(MapPage::new(game, Rc::clone(world)))];
   tabs.extend(worlds::tabs(game, world));
   tabs.extend(plugins::world_tabs(game, world));
   tabs
}

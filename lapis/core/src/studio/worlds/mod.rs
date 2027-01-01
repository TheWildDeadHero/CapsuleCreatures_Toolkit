//! The World page, and its tabs beside the map editor: what is edited per world.

mod behaviors;
mod desk;
mod doors;
mod field;
mod import_form;
mod interactions;
mod levels;
mod modes;
mod order_view;
mod regions;
mod tileset;
mod world_page;

use std::rc::Rc;

use super::bestiary;
use super::game::GameRef;
use super::map_contents;
use super::page::Page;
use crate::worlds::World;

pub use desk::{Desk, Panel, Tab};
pub(super) use desk::{LIST_WIDTH, buttons, choice_of, choices};
pub use world_page::WorldPage;

/// The tabs for a world, in order.
pub fn tabs(game: &GameRef, world: &Rc<World>) -> Vec<Box<dyn Page>> {
   let share = || Rc::clone(world);
   let mut tabs: Vec<Box<dyn Page>> = vec![
      Box::new(Tab(tileset::TilesetPanel::new(game, share()))),
      Box::new(Tab(levels::LevelsPanel::new(game, share()))),
      Box::new(Tab(modes::ModesPanel::new(game, share()))),
      Box::new(Tab(field::FieldPanel::new(game, share()))),
      Box::new(Tab(behaviors::BehaviorsPanel::new(game, share()))),
      Box::new(Tab(doors::DoorsPanel::new(game, share()))),
      Box::new(Tab(interactions::InteractionsPanel::new(game, share()))),
      Box::new(Tab(regions::RegionsPanel::new(game, share()))),
   ];
   tabs.push(bestiary::tab(game, world));
   tabs.extend(map_contents::tabs(game, world));
   tabs
}

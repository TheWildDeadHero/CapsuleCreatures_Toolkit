//! What a game's plugins add to the Studio's pages: their data on the World page, their tools for the map editor, and
//! their own panels. A native panel shows here as any other page; one written with Qt is a page of the Python editor and
//! opens there.

mod data_fields;
mod data_panel;
mod map_tools;
mod native_form;
mod native_page;
mod native_view;
mod python_page;
mod python_view;

use std::path::PathBuf;
use std::rc::Rc;

use super::battle::{BattleSession, Panel as BattlePagePanel};
use super::game::{Game, GameRef};
use super::page::Page;
use super::worlds::Tab;
use crate::plugins::data::of_world;
use crate::plugins::registry::Panel;
use crate::plugins::{self, project};
use crate::worlds::World;

pub use map_tools::map_extensions;
pub use native_page::{NativeBattlePanel, NativePage};
pub use python_page::{BattlePanel, PythonPage};
pub use python_view::{Deed, PythonView};

/// The pages of the Python editor whose panels the World page shows.
const WORLD_HOSTS: [&str; 2] = ["studio", "map-editor"];

/// The page of the Python editor whose panels the Assets page shows.
pub const ASSETS_HOST: &str = "scene-editor";

/// The page of the Python editor whose panels the Battle page shows.
const BATTLE_HOST: &str = "battle-editor";

/// The page of the Python editor whose panels the Project page shows.
pub const PROJECT_HOST: &str = "project-settings";

/// The page of the Python editor whose panels the Audio page shows.
pub const AUDIO_HOST: &str = "audio-editor";

/// The project manifest of the open game: its own, or the one that names the open world.
fn project_of(game: &Game) -> Option<PathBuf> {
   match game.project() {
      Some(project) => Some(project.path().to_path_buf()),
      None if game.file().as_os_str().is_empty() => None,
      None => project::game_naming(game.file()),
   }
}

/// Loads the plugins of a game that was opened, before its pages are made. Gives a message about those that did not
/// load.
pub fn use_game(game: &Game) -> Option<String> {
   plugins::forget_game();
   let problems = match plugins::use_game(&project_of(game)?) {
      Ok(plugins) => plugins
         .errors
         .iter()
         .map(|(_, problem)| problem.clone())
         .collect(),
      Err(problem) => vec![problem.to_string()],
   };
   (!problems.is_empty()).then(|| format!("Some plugins were not loaded:\n\n{}", problems.join("\n")))
}

/// The plugins that were loaded, as the line about an opened world ends.
pub fn loaded_text() -> String {
   let ids: Vec<String> = plugins::active()
      .iter()
      .flat_map(|plugins| &plugins.plugins)
      .map(|plugin| plugin.id.clone())
      .collect();

   if ids.is_empty() {
      String::new()
   } else {
      format!("; plugins: {}", ids.join(", "))
   }
}

/// The plugins' panels for some pages of the Python editor.
fn panels_for(hosts: &[&str]) -> Vec<Panel> {
   let active = plugins::active();
   active
      .iter()
      .flat_map(|plugins| plugins.panels_for(hosts).cloned())
      .collect()
}

/// The plugins' panels for a page as tabs.
pub fn tabs_for(game: &GameRef, hosts: &[&str]) -> Vec<Box<dyn Page>> {
   panels_for(hosts)
      .into_iter()
      .map(|panel| match panel.is_native {
         true => Box::new(NativePage::new(game, panel)) as Box<dyn Page>,
         false => Box::new(PythonPage::new(game, panel)),
      })
      .collect()
}

/// The plugins' panels for the Battle page.
pub fn battle_panels(session: &Rc<BattleSession>) -> Vec<Box<dyn BattlePagePanel>> {
   panels_for(&[BATTLE_HOST])
      .into_iter()
      .map(|panel| match panel.is_native {
         true => Box::new(NativeBattlePanel::new(session, panel)) as Box<dyn BattlePagePanel>,
         false => Box::new(BattlePanel::new(session, panel)),
      })
      .collect()
}

/// The World page's tabs: the plugins' data, while a plugin of the world's game has a connector, and their panels.
pub fn world_tabs(game: &GameRef, world: &Rc<World>) -> Vec<Box<dyn Page>> {
   let mut tabs: Vec<Box<dyn Page>> = Vec::new();

   if of_world(world).is_some() {
      tabs.push(Box::new(Tab(data_panel::DataPanel::new(game, Rc::clone(world)))));
   }

   tabs.extend(tabs_for(game, &WORLD_HOSTS));
   tabs
}

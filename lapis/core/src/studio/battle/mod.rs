//! The Battle page: a navigator with the panels for the content, the structure and the logic of a game's battle
//! data. A panel implements [`Panel`] and is listed in its group's `panels` function, in the navigator's order.

mod battle_page;
pub mod chart_view;
mod checker;
pub mod content;
mod desk;
mod entry_list;
pub mod logic;
mod new_form;
pub mod parts;
mod presenter_view;
mod session;
pub mod structure;

pub use battle_page::{BattlePage, Group};
pub use desk::{
   Desk, LIST_WIDTH, Manifest, NONE_TEXT, Panel, cell_choice, choice_of, choices, chosen, column, cut,
   place_beside, row,
};
pub use entry_list::EntryList;
pub use session::{BattleSession, EFFECTS_PANEL, Jump};

use super::{GameRef, plugins};

/// The Battle page of a game.
pub fn battle_page(game: &GameRef) -> BattlePage {
   BattlePage::new(game, groups)
}

/// The navigator's groups with their panels.
fn groups(session: &std::rc::Rc<BattleSession>) -> Vec<Group> {
   vec![
      Group::new("content", "Content", Manifest::Content, content::panels(session)),
      Group::new(
         "structure",
         "Structure",
         Manifest::Structure,
         structure::panels(session),
      ),
      Group::new("logic", "Logic", Manifest::Ruleset, logic::panels(session)),
      Group::new("plugins", "Plugins", Manifest::Content, plugin_panels(session)),
   ]
}

/// The panels of the game's plugins.
fn plugin_panels(session: &std::rc::Rc<BattleSession>) -> Vec<Box<dyn Panel>> {
   plugins::panels_for(&[plugins::BATTLE_HOST])
      .into_iter()
      .map(|panel| Box::new(plugins::BattlePanel::new(session, panel)) as Box<dyn Panel>)
      .collect()
}

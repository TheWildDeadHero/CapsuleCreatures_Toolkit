//! The Battle page's panels for the content: species, moves, types, parties, presenters, passives and items, the test
//! save, messages, and the other lists.

use std::rc::Rc;

mod data;
mod growth;
mod messages;
mod moves;
mod parties;
mod passives_items;
mod presenters;
mod species;
mod test_save;
mod types;

use super::{BattleSession, Panel};

/// The panels, in the navigator's order. A new one is one line here.
pub fn panels(session: &Rc<BattleSession>) -> Vec<Box<dyn Panel>> {
   vec![
      Box::new(species::SpeciesPanel::new(session)),
      Box::new(moves::MovesPanel::new(session)),
      Box::new(types::TypesPanel::new(session)),
      Box::new(parties::PartiesPanel::new(session)),
      Box::new(presenters::PresentersPanel::new(session)),
      Box::new(passives_items::PassivesItemsPanel::new(session)),
      Box::new(test_save::TestSavePanel::new(session)),
      Box::new(messages::MessagesPanel::new(session)),
      Box::new(data::DataPanel::new(session)),
   ]
}

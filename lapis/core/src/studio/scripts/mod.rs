//! The Scripts page: a game's sources with their outline, problems and settings, its placeholders and terms, and its
//! virtual machine extensions.

mod extensions_page;
pub(super) mod highlight;
mod history;
mod placeholders_panel;
mod script_page;
mod settings_panel;

pub use extensions_page::ExtensionsPage;
pub use highlight::{marks_of, problem_marks};
pub use script_page::ScriptPage;

use super::game::GameRef;
use super::notebook::Notebook;

/// The page of a game's scripts.
pub fn scripts_page(game: &GameRef) -> Notebook {
   Notebook::new(
      "scripts",
      "Scripts",
      vec![
         Box::new(ScriptPage::new(game)),
         Box::new(ExtensionsPage::default()),
      ],
   )
}

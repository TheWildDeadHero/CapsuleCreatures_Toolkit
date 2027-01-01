//! The desktop's own view of the Studio. The pages describe themselves once, in the Python editor's layout; here they
//! are taken apart for an application that looks and works like its desktop: every page and tab is a place of one
//! navigation list, the panes at the sides stand on their own, the tools have a tool bar, and the buttons below a list
//! become the list's actions. Every control keeps its id, so the pages don't know which view is shown.

mod arrange;
mod fields;
mod lists;
pub(super) mod places;
mod roles;

pub use arrange::{Dock, Layout, Pane, arrange};
pub use places::{Part, Place};
pub use roles::{Role, role_of};

use super::settings::Settings;

/// How the window is laid out and worked with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
   /// As the desktop's other applications.
   #[default]
   Native,
   /// As the Python editor.
   Python,
}

impl View {
   /// What the settings call it.
   pub fn key(self) -> &'static str {
      match self {
         Self::Native => "native",
         Self::Python => "python",
      }
   }

   /// The view with a name.
   pub fn named(key: &str) -> Option<Self> {
      [Self::Native, Self::Python]
         .into_iter()
         .find(|view| view.key() == key)
   }

   /// What the user chose in an application; nothing before the first choice. The applications remember it apart,
   /// because "native" is another view in each.
   pub fn chosen(settings: &Settings, application: &str) -> Option<Self> {
      Self::named(&settings.text(&Self::setting(application))?)
   }

   /// Remembers the choice.
   pub fn choose(self, settings: &Settings, application: &str) {
      settings.set_text(&Self::setting(application), self.key());
   }

   fn setting(application: &str) -> String {
      format!("{application}/view")
   }
}

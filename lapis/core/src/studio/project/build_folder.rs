//! The build folder the GBA memory and Build usage tabs read: one choice for both, remembered for the game.

use std::path::{Path, PathBuf};

use super::desk::{Desk, row};
use crate::gba_memory;
use crate::project;
use crate::studio::form::{Element, Input};
use crate::studio::page::{Answer, Ask, AskKind};

/// The setting with the folder's path, remembered per game.
const SETTING: &str = "build_folder";

const FOLDER: &str = "folder";

const BROWSE: &str = "browse";

/// The choice of a build folder.
#[derive(Default)]
pub struct BuildFolder {
   /// The configured build folders by the game.
   near: Vec<String>,
}

impl BuildFolder {
   /// Looks for build folders by the game again.
   pub fn look(&mut self, desk: &Desk) {
      let folder = desk.project().map(|project| project::game_folder(&project));
      let found = folder.map(|folder| gba_memory::build_folders(&folder));
      let shown = |path: PathBuf| path.to_string_lossy().into_owned();
      self.near = found.unwrap_or_default().into_iter().map(shown).collect();
   }

   /// The chosen folder as text; empty: none.
   fn text(&self, desk: &Desk) -> String {
      let remembered = desk.game.settings().text(&desk.game.own_setting(SETTING));
      remembered
         .or_else(|| self.near.first().cloned())
         .unwrap_or_default()
   }

   /// The chosen folder.
   pub fn path(&self, desk: &Desk) -> Option<PathBuf> {
      let text = self.text(desk);
      let text = text.trim();
      (!text.is_empty()).then(|| PathBuf::from(text))
   }

   /// The elements that choose it, with more beside them.
   pub fn form(&self, desk: &Desk, tip: &str, more: Vec<Element>) -> Element {
      let mut elements = vec![
         Element::line(FOLDER, "Build folder", self.text(desk))
            .suggesting(self.near.iter().cloned())
            .with_tip(tip)
            .growing(),
         Element::button(BROWSE, "Browse...", ""),
      ];
      elements.extend(more);
      row("folder_row", elements)
   }

   /// Takes what the user did. Tells whether another folder is used now.
   pub fn input(&self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      match id {
         FOLDER => Self::choose(desk, input.text().unwrap_or_default()),
         BROWSE => {
            let ask = Ask::path(BROWSE, AskKind::Folder, "Build folder", &[]);
            desk.ask(ask.starting(self.text(desk)));
            false
         }
         _ => false,
      }
   }

   /// Takes the answer to the question for a folder. Tells whether another folder is used now.
   pub fn answer(desk: &mut Desk, id: &str, answer: &Answer) -> bool {
      match answer.value("path").filter(|_| id == BROWSE) {
         Some(path) => Self::choose(desk, path),
         None => false,
      }
   }

   fn choose(desk: &Desk, path: &str) -> bool {
      let key = desk.game.own_setting(SETTING);
      desk.game.settings().set_text(&key, path);
      true
   }
}

/// A folder's own name.
pub fn name_of(folder: &Path) -> String {
   let name = folder.file_name().unwrap_or(folder.as_os_str());
   name.to_string_lossy().into_owned()
}

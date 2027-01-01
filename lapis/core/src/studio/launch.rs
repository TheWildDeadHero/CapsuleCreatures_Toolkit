//! What the window programs are told on the command line: what to open, and the page and the tab to show first.

use std::path::{Path, PathBuf};

use super::window::StudioWindow;
use crate::worlds::game_file::find_project;

/// What the help says, after the program's name.
const USAGE: &str = "[file] [--page PAGE] [--panel PANEL]";

/// The options that take a value.
const PAGE: &str = "--page";
const PANEL: &str = "--panel";

/// The ids of the pages.
const PAGES: [&str; 7] = [
   "world", "assets", "scripts", "battle", "project", "audio", "build",
];

/// What to start with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Launch {
   /// A game (its project manifest or its folder) or one of its data files.
   pub file: Option<PathBuf>,
   /// The page to show first.
   pub page: Option<String>,
   /// The tab or panel to show first.
   pub panel: Option<String>,
}

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
   /// The window.
   Window(Launch),
   /// A text to print; the program ends well.
   Help(String),
   /// Why the words make no sense; the program ends with [`EXIT_USAGE`].
   Refused(String),
}

/// The exit status for words that make no sense.
pub const EXIT_USAGE: u8 = 2;

fn help(program: &str) -> String {
   format!(
      "usage: {program} {USAGE}\n\nCapsuleCreatures Studio: every editor in one window.\n\n\
       file            a game (its folder or its reference/project.json), a world.json, or a manifest of assets,\n\
       \x20               scripts, battle data or audio\n\
       --page PAGE     page to show first: {}\n\
       --panel PANEL   tab or panel to show first, such as map, encounters or species\n\
       -h, --help      show this help",
      PAGES.join(", ")
   )
}

/// Reads the words after the program's name. Words of the toolkit ("-style=fusion") are left to it.
pub fn read(program: &str, words: &[String]) -> Wanted {
   let mut launch = Launch::default();
   let mut words = words.iter();
   let refuse =
      |problem: String| Wanted::Refused(format!("usage: {program} {USAGE}\n{program}: error: {problem}"));

   while let Some(word) = words.next() {
      let (option, given) = match word.split_once('=') {
         Some((option, value)) if word.starts_with("--") => (option, Some(value.to_string())),
         _ => (word.as_str(), None),
      };

      match option {
         "-h" | "--help" => return Wanted::Help(help(program)),
         PAGE | PANEL => {
            let Some(value) = given.or_else(|| words.next().cloned()) else {
               return refuse(format!("argument {option}: expected one argument"));
            };

            if option == PANEL {
               launch.panel = Some(value);
            } else if PAGES.contains(&value.as_str()) {
               launch.page = Some(value);
            } else {
               return refuse(format!(
                  "argument {PAGE}: invalid choice: '{value}' (choose from {})",
                  PAGES.join(", ")
               ));
            }
         }
         _ if option.len() > 1 && option.starts_with('-') => {}
         _ if launch.file.is_none() => launch.file = Some(PathBuf::from(word)),
         _ => return refuse(format!("unrecognized arguments: {word}")),
      }
   }

   Wanted::Window(launch)
}

/// The file to open for what the user named: a game's folder stands for its project manifest.
pub fn file_of(path: &Path) -> PathBuf {
   let project = path.is_dir().then(|| find_project(path)).flatten();
   project.unwrap_or_else(|| path.to_path_buf())
}

impl StudioWindow {
   /// Opens what the command line names, and shows the page and the tab it asks for.
   pub fn launch(&mut self, launch: &Launch) {
      if let Some(file) = &launch.file {
         self.open(&file_of(file));
         self.show_first(launch.page.as_deref(), launch.panel.as_deref());
      } else if launch.page.is_some() || launch.panel.is_some() {
         self.open_nothing();
         self.show_first(launch.page.as_deref(), launch.panel.as_deref());
      }
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   fn of(words: &[&str]) -> Wanted {
      let words: Vec<String> = words.iter().map(ToString::to_string).collect();
      read("studio", &words)
   }

   #[test]
   fn a_file_a_page_and_a_panel_are_read() {
      let wanted = Launch {
         file: Some(PathBuf::from("game")),
         page: Some("battle".to_string()),
         panel: Some("species".to_string()),
      };
      let words = ["-style=fusion", "--page", "battle", "game", "--panel=species"];
      assert_eq!(of(&words), Wanted::Window(wanted));
      assert_eq!(of(&[]), Wanted::Window(Launch::default()));
   }

   #[test]
   fn wrong_words_are_refused() {
      let refused = |words: &[&str]| match of(words) {
         Wanted::Refused(problem) => problem,
         other => panic!("{other:?}"),
      };
      assert!(refused(&["--page", "sky"]).contains("invalid choice: 'sky'"));
      assert!(refused(&["--page"]).ends_with("argument --page: expected one argument"));
      assert!(refused(&["one", "two"]).ends_with("unrecognized arguments: two"));
      assert!(matches!(of(&["--help"]), Wanted::Help(text) if text.starts_with("usage: studio")));
   }
}

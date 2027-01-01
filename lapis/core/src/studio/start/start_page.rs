//! The page that shows while no game is open.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use super::{NEW_COMMAND, NOTHING_COMMAND, OPEN_COMMAND, SAMPLE_COMMAND};
use crate::error::Outcome;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::Page;
use crate::studio::settings::Settings;

/// What the window calls the start page.
pub const START_PAGE: &str = "start";

const RECENT: &str = "recent";
const OPEN_CHOSEN: &str = "open_chosen";

/// What the user wants from the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartDeed {
   /// A command of the File menu.
   Command(String),
   /// A file opened before.
   Open(PathBuf),
}

/// What the start page asks its window to do.
pub type StartWishes = Rc<RefCell<Vec<StartDeed>>>;

/// The start page: what to do first, and the files opened last.
pub struct StartPage {
   settings: Rc<Settings>,
   wishes: StartWishes,
   chosen: usize,
   changes: u64,
}

impl StartPage {
   /// The page for what the Studio remembers.
   pub fn new(settings: &Rc<Settings>, wishes: &StartWishes) -> Self {
      Self {
         settings: settings.clone(),
         wishes: wishes.clone(),
         chosen: 0,
         changes: 0,
      }
   }

   fn open(&self, at: Option<usize>) {
      let files = self.settings.recent_files();

      if let Some(file) = at.and_then(|at| files.get(at)) {
         self.wishes.borrow_mut().push(StartDeed::Open(file.clone()));
      }
   }
}

impl Page for StartPage {
   fn id(&self) -> &str {
      START_PAGE
   }

   fn title(&self) -> &str {
      "Start"
   }

   fn revision(&self) -> u64 {
      self.changes
   }

   fn form(&self) -> Element {
      let files = self.settings.recent_files();
      let has_files = !files.is_empty();
      let row = |(at, file): (usize, &PathBuf)| {
         let folder = file
            .parent()
            .and_then(|folder| folder.file_name())
            .unwrap_or_default();
         let cells = [
            folder.to_string_lossy().into_owned(),
            file.to_string_lossy().into_owned(),
         ];
         Row::new(at.to_string(), cells)
      };
      let columns = ["Folder", "File"].map(|title| (title, Default::default()));
      let recent = if has_files {
         let rows = files.iter().enumerate().map(row).collect();
         Element::table(RECENT, self.chosen.to_string(), columns, rows).growing()
      } else {
         Element::note(
            "nothing",
            "Nothing opened yet: files you open or create are listed here",
         )
      };
      let buttons = vec![
         Element::button(OPEN_COMMAND, "Open project...", ""),
         Element::button(NEW_COMMAND, "New game...", ""),
         Element::button(SAMPLE_COMMAND, "Open a sample...", ""),
         Element::button(NOTHING_COMMAND, "Continue without a project", ""),
      ];
      Element::group(
         Kind::Column,
         "start",
         vec![
            Element::heading("title", "CapsuleCreatures Studio"),
            Element::text(
               "text",
               "Open a game's project manifest (its reference/project.json) to edit its world, assets, scripts, \
                battle data, build settings and code page in one window.",
            ),
            Element::group(Kind::Row, "buttons", buttons),
            Element::heading("recent_title", "Recent projects"),
            recent,
            Element::group(
               Kind::Row,
               "recent_buttons",
               vec![Element::button(OPEN_CHOSEN, "Open selected", "").when(has_files)],
            ),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.changes += 1;

      match (id, input) {
         (RECENT, Input::Value(row)) => self.chosen = row.parse().unwrap_or_default(),
         (RECENT, Input::ActivateRow(row)) => self.open(row.parse().ok()),
         (OPEN_CHOSEN, _) => self.open(Some(self.chosen)),
         (_, Input::Press) => self.wishes.borrow_mut().push(StartDeed::Command(id.to_string())),
         _ => {}
      }
   }

   fn is_dirty(&self) -> bool {
      false
   }

   fn undo_label(&self) -> Option<String> {
      None
   }

   fn redo_label(&self) -> Option<String> {
      None
   }

   fn undo(&mut self) {}

   fn redo(&mut self) {}

   fn save(&mut self) -> Outcome<()> {
      Ok(())
   }
}

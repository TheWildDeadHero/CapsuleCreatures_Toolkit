//! A page of the Python editor as it shows here: what it is, and the button that opens it in a window of its own.

use std::rc::Rc;

use crate::plugins::python::{self, Window};
use crate::plugins::registry::Panel;
use crate::studio::Game;
use crate::studio::form::{Element, Kind};
use crate::studio::page::{Answer, Ask};

/// The Python editor's program for one panel.
const PROGRAM: &str = "capsule_studio.ui.panel_app";

/// The button that opens the window.
const OPEN: &str = "python_open";

/// The question for unsaved changes.
const SETTLE: &str = "python_settle";

/// Milliseconds between two looks whether the window is still open.
const LOOK_TIME: u64 = 500;

/// What the page around the view says after something was done.
#[derive(Debug)]
pub enum Deed {
   /// Nothing.
   Nothing,
   /// A line for the status bar.
   Say(String),
   /// Something failed.
   Warn(String),
   /// A question.
   Ask(Ask),
}

/// A panel of the Python editor.
pub struct PythonView {
   panel: Panel,
   /// The panel the Python editor opens; a tab is part of one.
   opened: String,
   /// Why the Python editor cannot run here.
   missing: Option<String>,
   window: Option<Rc<Window>>,
   looked: u64,
}

impl PythonView {
   /// The view of a plugin's panel.
   pub fn new(panel: Panel) -> Self {
      let opened = panel.id.clone();
      Self::inside(panel, &opened)
   }

   /// The view of something inside another panel of the Python editor.
   pub fn inside(panel: Panel, opened: &str) -> Self {
      Self {
         opened: opened.to_string(),
         missing: python::check().err().map(|problem| problem.to_string()),
         panel,
         window: None,
         looked: 0,
      }
   }

   /// The panel.
   pub fn panel(&self) -> &Panel {
      &self.panel
   }

   /// Everything it shows.
   pub fn form(&self) -> Element {
      let Panel { title, plugin, .. } = &self.panel;
      let is_open = self.window.is_some();
      let state = if is_open {
         "It is open in a window of the Python editor."
      } else {
         ""
      };
      let open = Element::button(
         OPEN,
         format!("Open {title}"),
         "Open this page in the Python editor",
      )
      .when(!is_open && self.missing.is_none());
      Element::group(
         Kind::Column,
         "python",
         vec![
            Element::heading("python_title", title),
            Element::text(
               "python_about",
               format!(
                  "This page is part of the plugin {plugin}. It is written for the Python editor (ProjectOnyx) and \
                   opens there, in a window of its own on this game."
               ),
            ),
            Element::note(
               "python_files",
               "Both programs work on the same files: the window shows what was saved here, and after it saves, this \
                one offers to load the files again.",
            ),
            Element::problem("python_missing", self.missing.clone().unwrap_or_default()),
            Element::group(Kind::Row, "python_actions", vec![open]),
            Element::note("python_state", state),
         ],
      )
   }

   fn open(&mut self, game: &Game) -> Deed {
      let file = super::project_of(game).unwrap_or_else(|| game.file().to_path_buf());
      let words = [self.opened.clone(), file.display().to_string()];

      match Window::open(&self.panel.title, PROGRAM, &words) {
         Ok(window) => {
            self.window = Some(window);
            Deed::Say(format!("{} opens in the Python editor", self.panel.title))
         }
         Err(problem) => Deed::Warn(problem.to_string()),
      }
   }

   /// Takes a press of its button.
   pub fn input(&mut self, game: &Game, id: &str) -> Deed {
      if id != OPEN || self.window.is_some() {
         return Deed::Nothing;
      }

      if game.workspace().dirty().is_empty() {
         return self.open(game);
      }

      let text = "The window shows the files as they were saved last. Save all changes first?";
      let question = Ask::form(
         SETTLE,
         "Unsaved changes",
         "Save",
         vec![Element::text("text", text)],
      );
      Deed::Ask(question.or("Don't save"))
   }

   /// Takes the answer to its question.
   pub fn answer(&mut self, game: &Game, id: &str, answer: &Answer) -> Deed {
      if id != SETTLE || *answer == Answer::Cancel {
         return Deed::Nothing;
      }

      if *answer != Answer::Other {
         let workspace = game.workspace();
         let saved = workspace.check_unchanged().and_then(|()| workspace.save_dirty());

         if let Err(problem) = saved {
            return Deed::Warn(problem.to_string());
         }
      }

      self.open(game)
   }

   /// Whether its window is open.
   pub fn is_open(&self) -> bool {
      self.window.is_some()
   }

   /// Looks whether its window is still open. Nothing when that did not change.
   pub fn tick(&mut self, now: u64) -> Option<Deed> {
      if now.saturating_sub(self.looked) < LOOK_TIME {
         return None;
      }

      self.looked = now;
      let deed = match self.window.as_ref()?.is_open() {
         Ok(true) => return None,
         Ok(false) => Deed::Say(format!("{}: the window was closed", self.panel.title)),
         Err(problem) => Deed::Warn(problem.to_string()),
      };
      self.window = None;
      Some(deed)
   }
}

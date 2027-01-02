//! A plugin's native panel: it asks the Python side for the form and makes the changes it answers with.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::native_form::Kept;
use crate::documents::{DocumentRef, Owner, group};
use crate::error::Outcome;
use crate::json::Json;
use crate::plugins::panels::{PanelAnswer, PanelStep};
use crate::plugins::registry::Panel;
use crate::plugins::{self, python};
use crate::studio::Game;
use crate::studio::form::{Element, Input, Kind};

thread_local! {
   /// The number of the panel made last.
   static VIEWS: Cell<u64> = const { Cell::new(0) };
}

/// What the page around the view tells the user after something was done.
#[derive(Clone, Default)]
pub struct Said {
   /// A line for the status bar.
   pub status: Option<String>,
   /// A change that was refused: what it is called, and why.
   pub refused: Option<(String, String)>,
   /// The document it changed: what Undo acts on now.
   pub changed: Option<DocumentRef>,
}

/// What a form was made from: the running Python program, and the documents with their changes.
type State = (Option<u64>, Vec<(PathBuf, u64)>);

/// A form with the state it shows.
struct Shown {
   state: State,
   form: Json,
}

/// A native panel of a plugin.
pub struct NativeView {
   panel: Panel,
   /// Its number on the Python side.
   view: u64,
   /// Holds the files it works on in the game's workspace.
   owner: Rc<Owner>,
   shown: RefCell<Option<Shown>>,
   kept: Kept,
   /// The document its last change was made in.
   last: Option<DocumentRef>,
}

fn state_of(game: &Game) -> State {
   let documents = game.workspace().documents();
   let revisions = documents
      .iter()
      .map(|own| (own.path().to_path_buf(), own.revision()));
   (python::current(), revisions.collect())
}

impl NativeView {
   /// The view of a plugin's panel.
   pub fn new(panel: Panel) -> Self {
      let view = VIEWS.get() + 1;
      VIEWS.set(view);
      Self {
         panel,
         view,
         owner: Rc::default(),
         shown: RefCell::default(),
         kept: Kept::default(),
         last: None,
      }
   }

   /// The panel.
   pub fn panel(&self) -> &Panel {
      &self.panel
   }

   /// The document Undo and Redo act on: the one the panel changed last.
   pub fn document(&self) -> Option<DocumentRef> {
      self.last.clone()
   }

   /// The files the panel works on.
   pub fn documents(&self, game: &Game) -> Vec<DocumentRef> {
      game.workspace().held_by(&self.owner)
   }

   fn ask(&self, game: &Game, event: Option<Json>) -> Outcome<PanelAnswer> {
      let registry = plugins::active().unwrap_or_default();
      let answer = registry.panel(&self.panel, self.view, event, &game.workspace().documents())?;

      // The window follows files another program changes only while they are open. One that does not open is the
      // panel's to tell about.
      for (path, schema) in &answer.opened {
         let _ = game.workspace().open(Path::new(path), schema, &self.owner);
      }

      Ok(answer)
   }

   /// The form for what the documents hold now; asked for again when they changed.
   fn current_form(&self, game: &Game) -> Outcome<Json> {
      let state = state_of(game);

      if let Some(shown) = self.shown.borrow().as_ref().filter(|shown| shown.state == state) {
         return Ok(shown.form.clone());
      }

      let form = self.ask(game, None)?.form;
      self.keep(game, form.clone());
      Ok(form)
   }

   fn keep(&self, game: &Game, form: Json) {
      let state = state_of(game);
      self.shown.replace(Some(Shown { state, form }));
   }

   /// Everything it shows.
   pub fn form(&self, game: &Game) -> Element {
      match self.current_form(game) {
         Ok(form) => self.kept.element(&form),
         Err(problem) => {
            let text = format!("{} cannot be shown: {problem}", self.panel.title);
            Element::group(Kind::Column, "page", vec![Element::problem("failure", text)])
         }
      }
   }

   /// Makes a change of the panel as one undo step, whatever number of files it is in.
   fn make(&mut self, game: &Game, step: PanelStep) -> Outcome<()> {
      let first = group(|| {
         let mut first = None;

         for file in step.files {
            let document = game
               .workspace()
               .open(Path::new(&file.path), &file.schema, &self.owner)?;
            document.edit(&step.label, |data| {
               *data = file.data;
               Ok(())
            })?;
            first.get_or_insert(document);
         }

         Ok(first)
      })?;
      self.last = first.or(self.last.take());
      Ok(())
   }

   /// Takes what the user did with a control.
   pub fn input(&mut self, game: &Game, id: &str, input: &Input) -> Said {
      let form = match self.current_form(game) {
         Ok(form) => form,
         Err(_) => return Said::default(), // the form says why
      };
      let Some(event) = self.kept.event(&form, id, input) else {
         return Said::default();
      };

      match self.ask(game, Some(event)) {
         Ok(answer) => self.take(game, answer),
         Err(problem) => {
            self.shown.take();
            Said {
               refused: Some((self.panel.title.clone(), problem.to_string())),
               ..Said::default()
            }
         }
      }
   }

   fn take(&mut self, game: &Game, answer: PanelAnswer) -> Said {
      let mut said = Said {
         status: answer.status.last().cloned(),
         refused: answer.problems.last().cloned(),
         changed: None,
      };

      for step in answer.steps {
         let label = step.label.clone();

         if let Err(problem) = self.make(game, step) {
            // The form shows a change that was not made: it is asked for again.
            self.shown.take();
            said.refused = Some((label, problem.to_string()));
            return said;
         }

         said.changed = self.last.clone();
      }

      self.keep(game, answer.form);
      said
   }
}

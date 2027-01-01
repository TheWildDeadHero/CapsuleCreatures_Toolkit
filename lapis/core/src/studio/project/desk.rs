//! What the Project page's tabs share: the game, its edits with what they say, questions, undo and saving.

use std::path::PathBuf;

use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::{Answer, Ask, Page};

/// Where a tab keeps the game and what it has to say.
pub struct Desk {
   /// The game.
   pub game: GameRef,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
}

impl Desk {
   /// A desk for a game.
   pub fn new(game: &GameRef) -> Self {
      Self {
         game: game.clone(),
         changes: 0,
         status: None,
         ask: None,
      }
   }

   /// The project manifest.
   pub fn project(&self) -> Option<DocumentRef> {
      self.game.project().cloned()
   }

   /// Something shown changed.
   pub fn touch(&mut self) {
      self.changes += 1;
   }

   /// Shows a line in the status bar.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   /// Asks a question.
   pub fn ask(&mut self, ask: Ask) {
      self.ask = Some(ask);
   }

   /// Tells about something that failed.
   pub fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask(Ask::tell(title, problem));
   }

   /// Runs a change that makes its own steps. A refusal is told.
   pub fn attempt<T>(&mut self, title: &str, change: impl FnOnce() -> Outcome<T>) -> Option<T> {
      self.changes += 1;
      let result = change();
      result
         .inspect_err(|refused| self.warn(title, refused.message()))
         .ok()
   }

   /// Changes a document as one step. A refusal is told.
   pub fn edit<T>(
      &mut self,
      document: &DocumentRef,
      label: &str,
      change: impl FnOnce(&mut Json) -> Outcome<T>,
   ) -> Option<T> {
      self.attempt(label, || document.edit(label, change))
   }
}

/// A tab of the Project page. What every tab does the same way is in [`Tab`].
pub trait Panel {
   /// What the page calls it.
   fn id(&self) -> &'static str;

   /// What the user reads.
   fn title(&self) -> &'static str;

   /// Its desk.
   fn desk(&self) -> &Desk;

   /// Its desk, to change.
   fn desk_mut(&mut self) -> &mut Desk;

   /// Everything it shows.
   fn form(&self) -> Element;

   /// Takes what the user did with an element.
   fn input(&mut self, id: &str, input: Input);

   /// Takes the answer to a question.
   fn answer(&mut self, _id: &str, _answer: &Answer) {}

   /// Follows what changed.
   fn refresh(&mut self) {}

   /// The tab came to the front: other tabs, files and builds may have changed what it shows.
   fn shown(&mut self) {
      self.refresh();
   }

   /// The document it edits besides the project manifest; Undo and Redo act on it then.
   fn own_document(&self) -> Option<DocumentRef> {
      None
   }
}

/// A panel as a page.
pub struct Tab<P>(pub P);

impl<P: Panel> Tab<P> {
   fn documents(&self) -> impl Iterator<Item = DocumentRef> {
      let project = self.0.desk().project();
      project.into_iter().chain(self.0.own_document())
   }

   fn document(&self) -> Option<DocumentRef> {
      self.0.own_document().or_else(|| self.0.desk().project())
   }

   fn after(&mut self) {
      self.0.desk_mut().touch();
      self.0.refresh();
   }
}

impl<P: Panel> Page for Tab<P> {
   fn id(&self) -> &str {
      self.0.id()
   }

   fn title(&self) -> &str {
      self.0.title()
   }

   fn revision(&self) -> u64 {
      let documents = self.documents().map(|document| document.revision());
      self.0.desk().changes + documents.sum::<u64>()
   }

   fn form(&self) -> Element {
      self.0.form()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.0.input(id, input);
      self.after();
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.0.desk_mut().ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.0.answer(id, answer);
      self.after();
   }

   fn take_status(&mut self) -> Option<String> {
      self.0.desk_mut().status.take()
   }

   fn shown(&mut self) {
      self.0.desk_mut().touch();
      self.0.shown();
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.0.desk().game.project()?.path().to_path_buf())
   }

   fn is_dirty(&self) -> bool {
      self.documents().any(|document| document.is_dirty())
   }

   fn undo_label(&self) -> Option<String> {
      self.document()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.document()?.redo_label()
   }

   fn undo(&mut self) {
      self.document().into_iter().for_each(|document| {
         document.undo();
      });
      self.after();
   }

   fn redo(&mut self) {
      self.document().into_iter().for_each(|document| {
         document.redo();
      });
      self.after();
   }

   fn save(&mut self) -> Outcome<()> {
      let changed = self.documents().filter(|document| document.is_dirty());
      changed.into_iter().try_for_each(|document| document.save())
   }
}

/// Elements beside each other.
pub fn row(id: &str, children: Vec<Element>) -> Element {
   Element::group(Kind::Row, id, children)
}

/// Buttons beside each other: id, text and help.
pub fn buttons<const N: usize>(id: &str, buttons: [(&str, &str, &str); N]) -> Element {
   let buttons = buttons.map(|(id, label, tip)| Element::button(id, label, tip));
   row(id, buttons.to_vec())
}

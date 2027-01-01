//! What the World page's tabs share: the world, its edits with what they say, questions, undo and saving.

use std::rc::Rc;

use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind, Row};
use crate::studio::page::{Answer, Ask, AskKind, Page};
use crate::studio::{Choice, GameRef};
use crate::worlds::World;

/// Width a list of names starts with, in pixels.
pub const LIST_WIDTH: i32 = 280;

/// Where a tab keeps the world and what it has to say.
pub struct Desk {
   /// The game.
   pub game: GameRef,
   /// The world.
   pub world: Rc<World>,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
   /// The document the last step was made in.
   last: Option<DocumentRef>,
}

impl Desk {
   /// A desk for a world of a game.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         game: game.clone(),
         world,
         changes: 0,
         status: None,
         ask: None,
         last: None,
      }
   }

   /// Something shown changed.
   pub fn touch(&mut self) {
      self.changes += 1;
   }

   /// Grows with every change of the world and of what the tab shows.
   pub fn revision(&self) -> u64 {
      let documents = self.world.documents();
      self.changes + documents.iter().map(|document| document.revision()).sum::<u64>()
   }

   /// Shows a line in the status bar.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   /// Asks a question.
   pub fn ask(&mut self, ask: Ask) {
      self.ask = Some(ask);
   }

   /// Asks for a name.
   pub fn ask_name(&mut self, id: &str, title: &str, label: &str, name: &str) {
      self.ask(Ask::form(
         id,
         title,
         "OK",
         vec![Element::line("name", label, name)],
      ));
   }

   /// Asks for a file to read, starting in the world's folder.
   pub fn ask_file(&mut self, id: &str, title: &str, patterns: &[&str]) {
      let folder = self.world.file().folder().to_string_lossy().into_owned();
      self.ask(Ask::path(id, AskKind::OpenFile, title, patterns).starting(folder));
   }

   /// Tells about something that failed.
   pub fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask(Ask::tell(title, problem));
   }

   /// Says why an action did nothing: what it needs is not chosen.
   pub fn explain(&mut self, action: &str, missing: &str) {
      self.say(format!("{action}: no {missing} is chosen"));
   }

   /// Runs changes as one step of a document. A refusal is told; so is a change that changes nothing.
   pub fn step<T>(
      &mut self,
      label: &str,
      document: &DocumentRef,
      changes: impl FnOnce() -> Outcome<T>,
   ) -> Option<T> {
      let revision = document.revision();
      self.changes += 1;
      self.last = Some(document.clone());

      match document.step(label, changes) {
         Ok(result) => {
            if document.revision() == revision {
               self.say(format!("{label}: nothing to change"));
            }

            Some(result)
         }
         Err(refused) => {
            self.warn(label, refused.message());
            None
         }
      }
   }

   /// Undo and Redo act on a document from now on: a change was made in it.
   pub fn follow(&mut self, document: &DocumentRef) {
      self.last = Some(document.clone());
   }

   /// Runs a change that makes its own steps, in one document or several. A refusal is told.
   pub fn attempt<T>(&mut self, title: &str, change: impl FnOnce() -> Outcome<T>) -> Option<T> {
      self.changes += 1;
      let result = change();
      result
         .inspect_err(|refused| self.warn(title, refused.message()))
         .ok()
   }

   /// The document this tab changed last, while it has steps to undo or redo.
   pub fn last_edited(&self) -> Option<DocumentRef> {
      let is_open = |last: &&DocumentRef| {
         self
            .world
            .documents()
            .iter()
            .any(|open| open.path() == last.path())
      };
      let has_steps = |last: &&DocumentRef| last.undo_label().or(last.redo_label()).is_some();
      self.last.as_ref().filter(is_open).filter(has_steps).cloned()
   }

   /// Changes the world's manifest as one step.
   pub fn edit<T>(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Option<T> {
      let file = self.world.file().clone();
      self.step(label, &file, || file.edit(label, change))
   }
}

/// A tab of the World page. What every tab does the same way is in [`Tab`].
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

   /// Follows what changed: what is chosen may be gone.
   fn refresh(&mut self) {}

   /// The tab came to the front: other tabs and files may have changed what it shows.
   fn shown(&mut self) {
      self.refresh();
   }

   /// The document Undo and Redo act on.
   fn document(&self) -> Option<DocumentRef> {
      Some(self.desk().world.file().clone())
   }

   /// One of its canvases.
   fn canvas(&mut self, _id: &str) -> Option<&mut dyn Canvas> {
      None
   }

   /// The elements that only follow the mouse.
   fn hover_elements(&self) -> Vec<Element> {
      Vec::new()
   }

   /// Whether something moves by itself.
   fn is_moving(&self) -> bool {
      false
   }

   /// Time passed.
   fn tick(&mut self, _now: u64) {}

   /// Another tab came to the front.
   fn hidden(&mut self) {}
}

/// A panel as a page.
pub struct Tab<P>(pub P);

impl<P: Panel> Page for Tab<P> {
   fn id(&self) -> &str {
      self.0.id()
   }

   fn title(&self) -> &str {
      self.0.title()
   }

   fn revision(&self) -> u64 {
      self.0.desk().revision()
   }

   fn form(&self) -> Element {
      self.0.form()
   }

   fn hover_elements(&self) -> Vec<Element> {
      self.0.hover_elements()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.0.desk_mut().touch();
      self.0.input(id, input);
      self.0.refresh();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      self.0.canvas(id)
   }

   fn take_ask(&mut self) -> Option<Ask> {
      self.0.desk_mut().ask.take()
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.0.desk_mut().touch();
      self.0.answer(id, answer);
      self.0.refresh();
   }

   fn take_status(&mut self) -> Option<String> {
      self.0.desk_mut().status.take()
   }

   fn shown(&mut self) {
      self.0.desk_mut().touch();
      self.0.shown();
   }

   fn hidden(&mut self) {
      self.0.hidden();
   }

   fn is_moving(&self) -> bool {
      self.0.is_moving()
   }

   fn tick(&mut self, now: u64) {
      self.0.tick(now);
   }

   fn is_dirty(&self) -> bool {
      self.0.desk().world.is_dirty()
   }

   fn undo_label(&self) -> Option<String> {
      self.0.document()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.0.document()?.redo_label()
   }

   fn undo(&mut self) {
      if let Some(document) = self.0.document() {
         document.undo();
      }

      self.0.desk_mut().touch();
      self.0.refresh();
   }

   fn redo(&mut self) {
      if let Some(document) = self.0.document() {
         document.redo();
      }

      self.0.desk_mut().touch();
      self.0.refresh();
   }

   fn save(&mut self) -> Outcome<()> {
      self.0.desk().world.save_all()
   }
}

// -- elements --------------------------------------------------------------------------------------------------------

/// A choice of texts. A value that is not offered is added, so it still shows.
pub fn choice_of<T: Into<String>>(
   id: &str,
   label: &str,
   value: &str,
   options: impl IntoIterator<Item = T>,
) -> Element {
   let mut options: Vec<String> = options.into_iter().map(Into::into).collect();

   if !value.is_empty() && !options.iter().any(|option| option == value) {
      options.push(value.to_string());
   }

   Element::choice(
      id,
      label,
      value,
      options.into_iter().map(|text| (text.clone(), text)),
   )
}

/// Options that read as they are called.
pub fn choices<T: Into<String>>(options: impl IntoIterator<Item = T>) -> Vec<Choice> {
   let choice = |option: T| {
      let key: String = option.into();
      Choice {
         label: key.clone(),
         key,
      }
   };
   options.into_iter().map(choice).collect()
}

/// A list of names with a check box each. A ticked name that is not offered is added, so it still shows.
pub fn name_checks(id: &str, names: &[String], ticked: &[String], enabled: bool) -> Element {
   let odd = ticked.iter().filter(|name| !names.contains(name));
   let rows = names
      .iter()
      .chain(odd)
      .map(|name| Row::new(name, [name]).ticked(ticked.contains(name)))
      .collect();
   Element::rows(id, "", rows).when(enabled)
}

/// The ticked names after a check box of [`name_checks`] changed, in the order they are listed.
pub fn names_after(names: &[String], ticked: &[String], input: &Input) -> Option<Vec<String>> {
   let Input::CheckRow(changed, is_ticked) = input else {
      return None;
   };
   let odd = ticked.iter().filter(|name| !names.contains(name));
   let is_kept = |name: &&String| {
      if *name == changed {
         *is_ticked
      } else {
         ticked.contains(name)
      }
   };
   Some(names.iter().chain(odd).filter(is_kept).cloned().collect())
}

/// Buttons beside each other: id, text and help.
pub fn buttons<const N: usize>(id: &str, buttons: [(&str, &str, &str); N]) -> Element {
   let buttons = buttons.map(|(id, label, tip)| Element::button(id, label, tip));
   Element::group(Kind::Row, id, buttons.to_vec())
}

/// What a check says; nothing when all is well.
pub fn verdict(result: &Outcome<()>) -> Element {
   Element::problem(
      "problem",
      result
         .as_ref()
         .err()
         .map(|problem| problem.message().to_string())
         .unwrap_or_default(),
   )
}

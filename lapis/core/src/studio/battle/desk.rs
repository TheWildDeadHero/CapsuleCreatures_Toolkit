//! What the Battle page's panels do the same way: the game's words, edits with what they say, and questions.

use std::rc::Rc;

use super::session::{BattleSession, EFFECTS_PANEL, RULES_PANEL};
use crate::battle::terms::default_terms;
use crate::battle::{BattleProject, Kind};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::canvas::Canvas;
use crate::studio::form::{self, Element, Input, MenuItem};
use crate::studio::page::{Answer, Ask, Completion};

/// Width a list of names starts with, in pixels.
pub const LIST_WIDTH: i32 = 260;

/// A choice for nothing.
pub const NONE_TEXT: &str = "(none)";

/// The document a panel edits when nothing says otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Manifest {
   /// The content: battle.json.
   #[default]
   Content,
   /// The structure: structure.json.
   Structure,
   /// The formulas and rules: ruleset.json.
   Ruleset,
}

/// Where a panel keeps the battle data and what it has to say.
pub struct Desk {
   /// What the panels share.
   pub session: Rc<BattleSession>,
   /// The battle data.
   pub project: Rc<BattleProject>,
   manifest: Manifest,
   changes: u64,
   status: Option<String>,
   ask: Option<Ask>,
   /// The one document the last edit changed, when it was not the panel's own.
   last_changed: Option<DocumentRef>,
}

impl Desk {
   /// A desk for a panel that edits the content.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self::of(session, Manifest::Content)
   }

   /// A desk for a panel that edits one of the documents.
   pub fn of(session: &Rc<BattleSession>, manifest: Manifest) -> Self {
      Self {
         session: Rc::clone(session),
         project: Rc::clone(&session.project),
         manifest,
         changes: 0,
         status: None,
         ask: None,
         last_changed: None,
      }
   }

   /// Something shown changed.
   pub fn touch(&mut self) {
      self.changes += 1;
   }

   /// Grows with every change of what the panel itself shows.
   pub fn changes(&self) -> u64 {
      self.changes
   }

   /// Shows a line in the status bar.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   /// Takes the line for the status bar.
   pub fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   /// Asks a question.
   pub fn ask(&mut self, ask: Ask) {
      self.ask = Some(ask);
   }

   /// Takes the question.
   pub fn take_ask(&mut self) -> Option<Ask> {
      self.ask.take()
   }

   /// Asks for a line of text; the answer's "name" holds it.
   pub fn ask_name(&mut self, id: &str, title: &str, label: &str, name: &str) {
      self.ask(Ask::form(
         id,
         title,
         "OK",
         vec![Element::line("name", label, name)],
      ));
   }

   /// Asks for one of some words, or another one where `is_free`; the answer's "name" holds it.
   pub fn ask_choice(&mut self, id: &str, title: &str, label: &str, words: &[String], is_free: bool) {
      let first = words.first().map(String::as_str).unwrap_or_default();
      let element = if is_free {
         Element::line("name", label, first).suggesting(words.iter())
      } else {
         choice_of("name", label, first, words)
      };
      self.ask(Ask::form(id, title, "OK", vec![element]));
   }

   /// Asks to agree with something.
   pub fn ask_yes(&mut self, id: &str, title: &str, question: &str) {
      self.ask(Ask::form(id, title, "Yes", vec![Element::text("text", question)]));
   }

   /// Tells about something that failed.
   pub fn warn(&mut self, title: &str, problem: &str) {
      self.say(format!("{title}: {problem}"));
      self.ask(Ask::tell(title, problem));
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   /// The document the panel edits.
   pub fn own_document(&self) -> &DocumentRef {
      match self.manifest {
         Manifest::Content => self.project.battle(),
         Manifest::Structure => self.project.structure(),
         Manifest::Ruleset => self.project.ruleset(),
      }
   }

   /// The edits of every document of the battle: what was made from them is made again when they change.
   pub fn revisions(&self) -> Vec<u64> {
      let documents = self.project.documents();
      documents.iter().map(|document| document.revision()).collect()
   }

   /// The document Undo and Redo act on: the panel's own, or the effect source its last edit changed alone.
   pub fn document(&self) -> DocumentRef {
      let changed = self
         .last_changed
         .as_ref()
         .filter(|document| document.undo_label().is_some());
      changed.unwrap_or(self.own_document()).clone()
   }

   /// Runs changes as one step of the panel's document; a refusal is told.
   pub fn edit<T>(
      &mut self,
      label: &str,
      changes: impl FnOnce(&Rc<BattleProject>) -> Outcome<T>,
   ) -> Option<T> {
      let own = self.own_document().clone();
      let project = Rc::clone(&self.project);
      let documents = project.documents();
      let before = self.revisions();
      self.changes += 1;

      match own.step(label, || changes(&project)) {
         Ok(result) => {
            let mut changed = documents
               .into_iter()
               .zip(before)
               .filter(|(document, revision)| document.revision() != *revision)
               .map(|(document, _)| document);
            self.last_changed = match (changed.next(), changed.next()) {
               (Some(only), None) if !Rc::ptr_eq(&only, &own) => Some(only),
               _ => None,
            };
            Some(result)
         }
         Err(refused) => {
            self.warn(label, refused.message());
            None
         }
      }
   }

   /// Sets a field of an entry, or removes it. Does nothing when it is so already.
   pub fn set_field(&mut self, kind: Kind, name: &str, key: &str, value: Option<Json>, label: &str) {
      let is_same = self
         .project
         .entry(kind, name)
         .is_ok_and(|entry| entry.get(key) == value.as_ref());

      if !is_same {
         self.edit(label, |project| project.change_field(kind, name, key, value));
      }
   }

   /// Shows the effect logic of an owner ("move:tackle") on its own panel.
   pub fn open_logic(&self, owner: &str) {
      self.session.jump_to(EFFECTS_PANEL, owner);
   }

   /// Shows a formula of the ruleset on its own panel.
   pub fn open_formula(&self, name: &str) {
      self.session.jump_to(RULES_PANEL, name);
   }

   // -- words --------------------------------------------------------------------------------------------------------

   /// The game's word for a concept.
   pub fn word(&self, concept: &str) -> String {
      self
         .project
         .term(concept)
         .map_or_else(|_| default_word(concept, false), |term| term.one)
   }

   /// The game's word for several of a concept.
   pub fn words(&self, concept: &str) -> String {
      self
         .project
         .term(concept)
         .map_or_else(|_| default_word(concept, true), |term| term.many)
   }

   // -- parts of a form ----------------------------------------------------------------------------------------------

   /// Whether the battle data compiles.
   pub fn errors(&self) -> Element {
      match self.session.verdict() {
         None => Element::text("errors", ""),
         Some(Ok(())) => Element::text("errors", "Compiles."),
         Some(Err(problem)) => Element::problem("errors", format!("Not compiling: {problem}")),
      }
   }
}

fn default_word(concept: &str, is_many: bool) -> String {
   let term = default_terms().into_iter().find(|term| term.concept == concept);
   term.map_or_else(
      || concept.to_string(),
      |term| if is_many { term.many } else { term.one },
   )
}

/// A page of the Battle page's navigator.
pub trait Panel {
   /// What the page calls it.
   fn id(&self) -> &str;

   /// What the user reads, with the game's words.
   fn title(&self) -> String;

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

   /// Follows what changed: what is chosen may be gone. Called after every input and when the panel comes to the
   /// front.
   fn refresh(&mut self) {}

   /// The document Undo, Redo and "Save this file" act on.
   fn document(&self) -> Option<DocumentRef> {
      Some(self.desk().document())
   }

   /// Chooses what another panel wants to show here. Tells whether it is there.
   fn choose(&mut self, _what: &str) -> bool {
      false
   }

   /// The menu of a right click on a row.
   fn row_menu(&self, _id: &str, _row: Option<&str>) -> Vec<MenuItem> {
      Vec::new()
   }

   /// Runs an entry of the menu of a row.
   fn menu_chosen(&mut self, _id: &str, _row: Option<&str>, _item: &str) {}

   /// One of its canvases.
   fn canvas(&mut self, _id: &str) -> Option<&mut dyn Canvas> {
      None
   }

   /// The elements that only follow the mouse and time.
   fn hover_elements(&self) -> Vec<Element> {
      Vec::new()
   }

   /// What can stand at the cursor of a source text.
   fn complete(&self, _id: &str, _text: &str, _cursor: usize) -> Completion {
      Completion::default()
   }

   /// Where the cursor of a source text is.
   fn cursor_moved(&mut self, _id: &str, _cursor: usize) {}

   /// Whether something plays.
   fn is_moving(&self) -> bool {
      false
   }

   /// Time passed.
   fn tick(&mut self, _now: u64) {}

   /// Another panel came to the front: what plays stops.
   fn hidden(&mut self) {}
}

// -- elements --------------------------------------------------------------------------------------------------------

/// A choice of texts. A value that is not offered is added, so it still shows.
pub fn choice_of<T: Into<String>>(
   id: &str,
   label: &str,
   value: &str,
   options: impl IntoIterator<Item = T>,
) -> Element {
   let options = with_value(value, options);
   Element::choice(
      id,
      label,
      value,
      options.into_iter().map(|text| (text.clone(), text)),
   )
}

/// Options and, when it is none of them, the value.
fn with_value<T: Into<String>>(value: &str, options: impl IntoIterator<Item = T>) -> Vec<String> {
   let mut options: Vec<String> = options.into_iter().map(Into::into).collect();

   if !value.is_empty() && !options.iter().any(|option| option == value) {
      options.push(value.to_string());
   }

   options
}

/// The start of a text, as far as a field takes it.
pub fn cut(text: &str, most: usize) -> String {
   text.chars().take(most).collect()
}

/// Where something goes that is dropped beside another place of its list; nothing when it stays where it is.
pub fn place_beside(from: usize, other: usize, side: form::Side) -> Option<usize> {
   let gap = if side == form::Side::Below {
      other + 1
   } else {
      other
   };
   let to = if gap > from { gap - 1 } else { gap };
   (to != from).then_some(to)
}

/// A choice for one cell of a table. What it says now can be chosen too, whatever the options are.
pub fn cell_choice<T: Into<String>>(value: &str, options: impl IntoIterator<Item = T>) -> form::CellForm {
   form::CellForm::Choice(choices(with_value(value, options)))
}

/// Options that read as they are called, for the cells of a table.
pub fn choices<T: Into<String>>(options: impl IntoIterator<Item = T>) -> Vec<form::Choice> {
   let choice = |option: T| {
      let key: String = option.into();
      form::Choice {
         label: key.clone(),
         key,
      }
   };
   options.into_iter().map(choice).collect()
}

/// Elements beside each other.
pub fn row(id: &str, children: Vec<Element>) -> Element {
   Element::group(form::Kind::Row, id, children)
}

/// Elements below each other.
pub fn column(id: &str, children: Vec<Element>) -> Element {
   Element::group(form::Kind::Column, id, children)
}

/// The value of a chosen option; nothing for [`NONE_TEXT`] or an empty one.
pub fn chosen(text: &str) -> Option<&str> {
   Some(text).filter(|text| !text.is_empty() && *text != NONE_TEXT)
}

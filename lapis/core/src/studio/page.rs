//! A page of the Studio, and the questions it asks.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use super::canvas::Canvas;
use super::form::{Element, Input, KEY_MARK, MenuItem};
use super::native::Part;
use crate::error::Outcome;

/// What a question looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskKind {
   /// Elements to fill in, or a text to read.
   Form,
   /// A file to open; the answer's "path" names it, or all of them ([`Answer::paths`]).
   OpenFile,
   /// A file to write; the answer's "path" names it.
   SaveFile,
   /// A folder; the answer's "path" names it.
   Folder,
}

/// A question to the user.
#[derive(Clone, Debug)]
pub struct Ask {
   /// What the page calls it: the answer comes back with this name.
   pub id: String,
   /// What it looks like.
   pub kind: AskKind,
   /// The dialog's title.
   pub title: String,
   /// What it shows, for [`AskKind::Form`].
   pub elements: Vec<Element>,
   /// The button that agrees (empty: only Close).
   pub accept: String,
   /// A second way to go on, such as "Don't save" (empty: none).
   pub other: String,
   /// The names files may have, as "*.json"; every file when empty.
   pub patterns: Vec<String>,
   /// Whether several files can be opened at once ([`Answer::paths`]), for [`AskKind::OpenFile`].
   pub many: bool,
   /// The file or folder the question starts at (empty: where the last one of its kind ended).
   pub start: String,
}

impl Ask {
   /// A question with elements to fill in.
   pub fn form(id: &str, title: &str, accept: &str, elements: Vec<Element>) -> Self {
      Self {
         id: id.to_string(),
         kind: AskKind::Form,
         title: title.to_string(),
         elements,
         accept: accept.to_string(),
         other: String::new(),
         patterns: Vec::new(),
         many: false,
         start: String::new(),
      }
   }

   /// A question for a file or a folder.
   pub fn path(id: &str, kind: AskKind, title: &str, patterns: &[&str]) -> Self {
      let patterns = patterns.iter().map(ToString::to_string).collect();
      Self {
         kind,
         patterns,
         ..Self::form(id, title, "", Vec::new())
      }
   }

   /// A message to read.
   pub fn tell(title: &str, text: &str) -> Self {
      Self::form(
         "told",
         title,
         "",
         vec![Element::new(super::form::Kind::Text, "text", text)],
      )
   }

   /// The question for several files at once.
   pub fn several(mut self) -> Self {
      self.many = true;
      self
   }

   /// The question starting at a file or folder.
   pub fn starting(mut self, path: impl Into<String>) -> Self {
      self.start = path.into();
      self
   }

   /// The question with a second way to go on.
   pub fn or(mut self, other: &str) -> Self {
      self.other = other.to_string();
      self
   }
}

/// The user's answer to an [`Ask`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
   /// Agreed; the elements' values by id.
   Accept(BTreeMap<String, String>),
   /// Chose the second way.
   Other,
   /// Closed the question.
   Cancel,
}

impl Answer {
   /// The value of an element, if the user agreed.
   pub fn value(&self, id: &str) -> Option<&str> {
      match self {
         Self::Accept(values) => values.get(id).map(String::as_str),
         _ => None,
      }
   }

   /// Every file the user chose.
   pub fn paths(&self) -> Vec<PathBuf> {
      let files = self.value("path").unwrap_or_default();
      files
         .split(KEY_MARK)
         .filter(|path| !path.is_empty())
         .map(PathBuf::from)
         .collect()
   }

   /// A value without spaces around it; nothing when it is empty.
   pub fn name(&self, id: &str) -> Option<&str> {
      self.value(id).map(str::trim).filter(|name| !name.is_empty())
   }

   /// The ids of the ticked check boxes, without a prefix they share.
   pub fn ticked(&self, prefix: &str) -> Option<Vec<String>> {
      let Self::Accept(values) = self else {
         return None;
      };
      let ticked = values.iter().filter(|(_, value)| *value == "true");
      Some(
         ticked
            .filter_map(|(id, _)| id.strip_prefix(prefix))
            .map(str::to_string)
            .collect(),
      )
   }
}

/// A sound to play: 16-bit samples, one after another for each channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
   /// Samples per second and channel.
   pub rate: u32,
   /// 1 for mono, 2 for stereo.
   pub channels: u32,
   /// The samples.
   pub samples: Rc<Vec<i16>>,
}

/// What happens to the sound now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SoundChange {
   /// Plays this instead of what plays now.
   Play(Sound),
   /// Silence.
   Stop,
}

/// What can stand at the cursor of a source text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Completion {
   /// Characters before the cursor that the chosen word replaces.
   pub replaced: usize,
   /// The words, with what they are.
   pub words: Vec<(String, String)>,
}

/// A page of the Studio window.
pub trait Page {
   /// What the window calls it.
   fn id(&self) -> &str;

   /// What the user reads.
   fn title(&self) -> &str;

   /// Grows with every change of the form.
   fn revision(&self) -> u64;

   /// Everything it shows.
   fn form(&self) -> Element;

   /// The parts it shows one at a time, such as its tabs (none: it is one piece). [`Page::show_part`] takes their ids.
   fn parts(&self) -> Vec<Part> {
      Vec::new()
   }

   /// The id of the part in front.
   fn front_part(&self) -> Option<String> {
      None
   }

   /// The part in front, without what leads to the others; all of a page in one piece.
   fn front_form(&self) -> Element {
      self.form()
   }

   /// The elements that only follow the mouse; they are part of the form too, and change without a new revision.
   fn hover_elements(&self) -> Vec<Element> {
      Vec::new()
   }

   /// Takes what the user did with an element.
   fn input(&mut self, id: &str, input: Input);

   /// The menu of a right click on a row (none: beside the rows).
   fn row_menu(&self, _id: &str, _row: Option<&str>) -> Vec<MenuItem> {
      Vec::new()
   }

   /// Runs an entry of [`Page::row_menu`].
   fn menu_chosen(&mut self, _id: &str, _row: Option<&str>, _item: &str) {}

   /// One of its canvases.
   fn canvas(&mut self, _id: &str) -> Option<&mut dyn Canvas> {
      None
   }

   /// The question it asks now; taken once.
   fn take_ask(&mut self) -> Option<Ask> {
      None
   }

   /// The elements of a question that follow what is filled in, as they are with the values of now: what depends on
   /// another value is usable or not, or tells something else. None: the question stays as it was asked.
   fn ask_follows(&self, _id: &str, _filled: &Answer) -> Vec<Element> {
      Vec::new()
   }

   /// Takes the answer to a question.
   fn answer(&mut self, _id: &str, _answer: &Answer) {}

   /// The line for the status bar since the last call.
   fn take_status(&mut self) -> Option<String> {
      None
   }

   /// The page came to the front: other pages may have changed what it shows.
   fn shown(&mut self) {}

   /// Brings one of its parts, such as a tab, to the front. Tells whether there is one.
   fn show_part(&mut self, _id: &str) -> bool {
      false
   }

   /// Another page came to the front: what plays here stops.
   fn hidden(&mut self) {}

   /// Menus the window shows while the page is in front.
   fn menus(&self) -> Vec<MenuItem> {
      Vec::new()
   }

   /// Runs an entry of [`Page::menus`].
   fn command(&mut self, _id: &str) {}

   /// What can stand at the cursor of a source text, a number of characters into it.
   fn complete(&self, _id: &str, _text: &str, _cursor: usize) -> Completion {
      Completion::default()
   }

   /// The cursor of a source text moved, to a number of characters into it: what a menu inserts goes there.
   fn cursor_moved(&mut self, _id: &str, _cursor: usize) {}

   /// Whether something moves by itself (a playback, a build): then [`Page::tick`] is called many times a second.
   fn is_moving(&self) -> bool {
      false
   }

   /// Time passed: milliseconds since a fixed moment.
   fn tick(&mut self, _now: u64) {}

   /// What happens to the sound since the last call.
   fn take_sound(&mut self) -> Option<SoundChange> {
      None
   }

   /// The desktop could not play the sound: nothing is heard, but what follows the sound goes on.
   fn sound_failed(&mut self, _problem: &str) {}

   /// A text for the clipboard since the last call.
   fn take_copied(&mut self) -> Option<String> {
      None
   }

   /// Whether the user closed the page: the window takes it away.
   fn is_finished(&self) -> bool {
      false
   }

   /// A file or folder to open with the desktop's own program for it since the last call.
   fn take_opened(&mut self) -> Option<PathBuf> {
      None
   }

   /// The file it edits; nothing while it has none open.
   fn file(&self) -> Option<PathBuf> {
      None
   }

   /// The files with changes that are not saved which are not among the game's shared documents.
   fn unsaved_files(&self) -> Vec<PathBuf> {
      Vec::new()
   }

   /// Whether something is not saved.
   fn is_dirty(&self) -> bool;

   /// What Undo would take back.
   fn undo_label(&self) -> Option<String>;

   /// What Redo would apply again.
   fn redo_label(&self) -> Option<String>;

   /// Takes the last change back.
   fn undo(&mut self);

   /// Applies the last change taken back again.
   fn redo(&mut self);

   /// Writes every changed file.
   fn save(&mut self) -> Outcome<()>;
}

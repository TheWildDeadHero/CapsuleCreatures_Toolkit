//! One manifest file being edited.

use std::cell::{Cell, Ref, RefCell};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use super::edit_group::{EditGroup, current_group, drop_through, group};
use super::images::Images;
use super::imported_files::ImportedFiles;
use super::outside::Stamp;
use super::schemas;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, Layout, repr, repr_text};
use crate::refuse;

/// Undo steps kept.
pub const HISTORY_LIMIT: usize = 200;

/// A document shared by the pages that show it.
pub type DocumentRef = Rc<Document>;

/// One entry of a document's undo or redo history.
pub(super) struct EditStep {
   /// Tells the steps of a document apart.
   pub id: u64,
   /// What the step is called.
   pub label: String,
   /// The manifest to go back (or forward) to.
   pub data: Json,
   /// The group the step is part of.
   pub group: Option<Rc<EditGroup>>,
}

impl EditStep {
   /// Whether the step is part of a group.
   pub fn is_in(&self, group: &Rc<EditGroup>) -> bool {
      self.group.as_ref().is_some_and(|own| Rc::ptr_eq(own, group))
   }
}

/// One manifest file being edited: its JSON, its undo history and whether it has unsaved changes. It knows nothing
/// about any window: change it with [`Document::edit`] and compare [`Document::revision`] to see changes.
///
/// The manifest is borrowed while [`Document::edit`]'s closure runs, so that closure must not touch the document in
/// another way. Changes made of several edits, or that read the document between them, go in [`Document::step`].
pub struct Document {
   path: PathBuf,
   schema: String,
   data: RefCell<Json>,
   undo_steps: RefCell<Vec<EditStep>>,
   redo_steps: RefCell<Vec<EditStep>>,
   next_id: Cell<u64>,
   revision: Cell<u64>,
   /// How many of the revisions are saves.
   saves: Cell<u64>,
   dirty: Cell<bool>,
   /// Steps open now: an inner one is part of the outermost one.
   depth: Cell<usize>,
   /// Whether a step also groups the edits of other documents made inside it.
   groups_edits: Cell<bool>,
   /// Documents that take part in every step of this one.
   partners: RefCell<Vec<Weak<Document>>>,
   /// The text layout the file keeps, when it is not the editors' own.
   layout: Cell<Option<Layout>>,
   /// Imported images the next save writes, and images read.
   images: Images,
   /// Imported data files the next save writes.
   imported_files: ImportedFiles,
   /// The file as it was when it was read or written here last; nothing for a file not touched yet.
   pub(super) seen: Cell<Option<Stamp>>,
}

/// Why bytes are no UTF-8 text, as Python says it.
fn utf8_reason(error: &std::string::FromUtf8Error) -> &'static str {
   /// Bytes that begin a character: from the first of two bytes to the last of four.
   const FIRST_BYTES: std::ops::RangeInclusive<u8> = 0xC2..=0xF4;
   let problem = error.utf8_error();

   if problem.error_len().is_none() {
      return "unexpected end of data";
   }

   match error.as_bytes().get(problem.valid_up_to()) {
      Some(first) if FIRST_BYTES.contains(first) => "invalid continuation byte",
      _ => "invalid start byte",
   }
}

/// Reads a JSON file; the message names it.
fn load_named(path: &Path) -> Outcome<Json> {
   json::load(path).map_err(|problem| StudioError::new(format!("cannot read {}: {problem}", path.display())))
}

impl Document {
   /// Wraps manifest data. It must have the schema.
   pub fn new(mut data: Json, path: &Path, schema: &str) -> Outcome<DocumentRef> {
      if data.text("schema") != Some(schema) {
         let found = data.get("schema").map_or("None".to_string(), repr);
         refuse!("schema is {found}, expected {}", repr_text(schema));
      }

      if schema == schemas::ASSETS_SCHEMA && !data.has("assets") {
         data.set("assets", Json::Array(Vec::new()));
      }

      Ok(Rc::new(Self {
         path: std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()),
         schema: schema.to_string(),
         data: RefCell::new(data),
         undo_steps: RefCell::default(),
         redo_steps: RefCell::default(),
         next_id: Cell::new(0),
         revision: Cell::new(0),
         saves: Cell::new(0),
         dirty: Cell::new(false),
         depth: Cell::new(0),
         groups_edits: Cell::new(false),
         partners: RefCell::default(),
         layout: Cell::new(None),
         images: Images::default(),
         imported_files: ImportedFiles::default(),
         seen: Cell::new(None),
      }))
   }

   /// A new manifest with nothing in it yet; the first save writes it.
   pub fn empty(path: &Path, schema: &str) -> Outcome<DocumentRef> {
      match schemas::empty(schema) {
         Some(data) => Self::new(data, path, schema),
         None => Err(StudioError::new(format!("unknown schema {}", repr_text(schema)))),
      }
   }

   /// Loads a manifest file.
   pub fn open(path: &Path, schema: &str) -> Outcome<DocumentRef> {
      Self::read(path, || Self::new(json::load(path)?, path, schema))
   }

   /// Reads a file as a document that knows what the file was then.
   fn read(path: &Path, open: impl FnOnce() -> Outcome<DocumentRef>) -> Outcome<DocumentRef> {
      let seen = Stamp::of(path);
      let document = open()?;
      document.seen.set(seen);
      Ok(document)
   }

   /// Loads a manifest file that keeps its own text layout when it is saved (one a tool wrote).
   pub fn open_keeping_layout(path: &Path, schema: &str) -> Outcome<DocumentRef> {
      let text = std::fs::read_to_string(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
      let document = Self::open(path, schema)?;
      let layout = Layout::detect(&text, &document.data());
      document.layout.set(layout);
      Ok(document)
   }

   /// A new text file that is a document too: an effect source.
   pub fn new_text(text: &str, path: &Path) -> Outcome<DocumentRef> {
      let schema = schemas::EFFECT_SOURCE_SCHEMA;
      let data = Json::object([("schema", schema.into()), (schemas::SOURCE_TEXT_KEY, text.into())]);
      Self::new(data, path, schema)
   }

   /// Loads a text file as a document: undo, sharing and saving work as for manifests.
   pub fn open_text(path: &Path) -> Outcome<DocumentRef> {
      let bytes = std::fs::read(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
      let text = String::from_utf8(bytes).map_err(|e| {
         StudioError::new(format!(
            "{}: not UTF-8 text ({})",
            path.display(),
            utf8_reason(&e)
         ))
      })?;
      Self::read(path, || {
         Self::new_text(&text.replace("\r\n", "\n").replace('\r', "\n"), path)
      })
   }

   /// [`Document::open`] for a file whose name the user gave: when it cannot be read, the message names it.
   pub fn open_named(path: &Path, schema: &str) -> Outcome<DocumentRef> {
      Self::read(path, || Self::new(load_named(path)?, path, schema))
   }

   /// [`Document::open_keeping_layout`] for a file whose name the user gave: when it cannot be read, the message names
   /// it.
   pub fn open_named_keeping_layout(path: &Path, schema: &str) -> Outcome<DocumentRef> {
      load_named(path)?;
      Self::open_keeping_layout(path, schema)
   }

   /// Makes each step also hold the edits of other documents made inside it.
   pub fn group_edits(&self) {
      self.groups_edits.set(true);
   }

   /// Makes documents take part in every step of this one.
   pub fn set_partners(&self, partners: &[DocumentRef]) {
      self
         .partners
         .replace(partners.iter().map(Rc::downgrade).collect());
   }

   /// The documents that take part in every step of this one.
   pub fn partners(&self) -> Vec<DocumentRef> {
      self.partners.borrow().iter().filter_map(Weak::upgrade).collect()
   }

   /// The folder the manifest's paths count from.
   pub fn folder(&self) -> &Path {
      self.path.parent().unwrap_or(Path::new(""))
   }

   /// Its images: the imported ones not written yet, and the ones in files.
   pub fn images(&self) -> &Images {
      &self.images
   }

   /// Its imported data files that are not written yet.
   pub fn imported_files(&self) -> &ImportedFiles {
      &self.imported_files
   }

   /// The full path of the file.
   pub fn path(&self) -> &Path {
      &self.path
   }

   /// The schema of the manifest.
   pub fn schema(&self) -> &str {
      &self.schema
   }

   /// The manifest, to read.
   pub fn data(&self) -> Ref<'_, Json> {
      self.data.borrow()
   }

   /// Whether there are changes since the last save.
   pub fn is_dirty(&self) -> bool {
      self.dirty.get()
   }

   /// Whether a step is open: then the manifest can differ from what its revision stood for.
   pub fn is_in_step(&self) -> bool {
      self.depth.get() > 0
   }

   /// Grows with every change, of its imported data files too; views compare it to know when to refresh.
   pub fn revision(&self) -> u64 {
      self.revision.get() + self.imported_files.changes()
   }

   /// Grows with every change, but not with a save: a form with things typed in that are not applied yet is read
   /// again when this is another number.
   pub fn edits(&self) -> u64 {
      self.revision() - self.saves.get()
   }

   /// The label of the step undo() would revert.
   pub fn undo_label(&self) -> Option<String> {
      self.undo_steps.borrow().last().map(|step| step.label.clone())
   }

   /// The label of the step redo() would apply.
   pub fn redo_label(&self) -> Option<String> {
      self.redo_steps.borrow().last().map(|step| step.label.clone())
   }

   /// The text of a source file's document ([`Document::open_text`]).
   pub fn source_text(&self) -> String {
      self
         .data
         .borrow()
         .text(schemas::SOURCE_TEXT_KEY)
         .unwrap_or_default()
         .to_string()
   }

   /// Forgets the steps so far: what they made is where the document starts.
   pub fn forget_steps(&self) {
      self.undo_steps.borrow_mut().clear();
      self.redo_steps.borrow_mut().clear();
   }

   /// Marks a document that no file holds yet as unsaved.
   pub fn mark_unsaved(&self) {
      self.dirty.set(true);
   }

   /// Writes the manifest, and the imported images and data files it names.
   pub fn save(&self) -> Outcome<()> {
      if self.schema == schemas::EFFECT_SOURCE_SCHEMA {
         let failed = |e| StudioError::new(system_message(&e, &self.path));
         std::fs::create_dir_all(self.folder()).map_err(failed)?;
         std::fs::write(&self.path, self.source_text()).map_err(failed)?;
         self.seen.set(Stamp::of(&self.path));
         self.set_state(false);
         self.saves.set(self.saves.get() + 1);
         return Ok(());
      }

      self
         .images
         .write(self.folder(), &schemas::image_paths(&self.data()))?;
      self
         .imported_files
         .write(self.folder(), &schemas::data_paths(&self.data()))?;
      json::save_as(&self.path, &self.data(), self.layout.get())?;
      self.seen.set(Stamp::of(&self.path));
      self.set_state(false);
      self.saves.set(self.saves.get() + 1);
      Ok(())
   }

   /// The same document for another file, with its history: for "Save as". This one has no history any more. The new
   /// one is not saved yet.
   pub fn moved_to(&self, path: &Path) -> DocumentRef {
      Rc::new(Self {
         path: std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()),
         schema: self.schema.clone(),
         data: self.data.clone(),
         undo_steps: RefCell::new(self.undo_steps.take()),
         redo_steps: RefCell::new(self.redo_steps.take()),
         next_id: self.next_id.clone(),
         revision: Cell::new(self.revision() + 1),
         saves: Cell::new(0),
         dirty: Cell::new(true),
         depth: Cell::new(0),
         groups_edits: self.groups_edits.clone(),
         partners: RefCell::default(),
         layout: self.layout.clone(),
         images: Images::default(),
         imported_files: self.imported_files.taken(),
         seen: Cell::new(None),
      })
   }

   /// Makes changes as one undo step. When they are refused, the manifest is put back as it was. Inside a
   /// [`Document::step`] of the same document they are part of that step, and inside [`super::group`] the step joins
   /// the group. Changes that leave the manifest the same make no step.
   pub fn edit<T>(self: &Rc<Self>, label: &str, changes: impl FnOnce(&mut Json) -> Outcome<T>) -> Outcome<T> {
      self.step(label, || changes(&mut self.data.borrow_mut()))
   }

   /// Changes the manifest as part of the step that is open: the one of this document, or of a document it is a
   /// partner of.
   pub fn amend<T>(&self, changes: impl FnOnce(&mut Json) -> T) -> T {
      debug_assert!(self.depth.get() > 0, "a change outside a step cannot be undone");
      changes(&mut self.data.borrow_mut())
   }

   /// Runs edits (of this document, and of others when it groups them) as one undo step. The document can be read
   /// between them. When they are refused, the manifest is put back as it was.
   pub fn step<T>(self: &Rc<Self>, label: &str, changes: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      if self.groups_edits.get() && current_group().is_none() {
         return group(|| self.step_together(label, changes));
      }

      self.step_together(label, changes)
   }

   fn step_together<T>(self: &Rc<Self>, label: &str, changes: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      let taking_part: Vec<DocumentRef> = std::iter::once(self.clone()).chain(self.partners()).collect();
      let before: Vec<Json> = taking_part
         .iter()
         .map(|document| document.data.borrow().clone())
         .collect();
      taking_part
         .iter()
         .for_each(|document| document.depth.set(document.depth.get() + 1));
      let result = changes();

      // The partners' steps end first, as they began last.
      for (document, before) in taking_part.iter().zip(before).rev() {
         document.depth.set(document.depth.get() - 1);

         if result.is_err() {
            document.data.replace(before);
         } else {
            document.finish_step(label, before);
         }
      }

      result
   }

   /// Keeps what the manifest was before a step, unless an outer step goes on or nothing changed.
   fn finish_step(self: &Rc<Self>, label: &str, before: Json) {
      if self.depth.get() > 0 || *self.data.borrow() == before {
         return;
      }

      let id = self.next_id.get();
      let group = current_group();
      self.next_id.set(id + 1);
      self.undo_steps.borrow_mut().push(EditStep {
         id,
         label: label.to_string(),
         data: before,
         group: group.clone(),
      });

      // Inside a group the history settles when the group ends, so a group rolled back leaves it as it was.
      match group {
         Some(open) => open.record(self, id),
         None => self.settle(),
      }

      self.set_state(true);
   }

   /// Reverts the last step (of a group: the whole group). Tells whether something was undone.
   pub fn undo(&self) -> bool {
      self.take_step(false)
   }

   /// Applies the last undone step again (of a group: the whole group). Tells whether something was redone.
   pub fn redo(&self) -> bool {
      self.take_step(true)
   }

   /// The documents to save with this one so that no grouped step is saved in part: this one, then every unsaved
   /// member of a group in its history, and theirs in turn.
   pub fn unsaved_with_groups(self: &Rc<Self>) -> Vec<DocumentRef> {
      let mut found = vec![self.clone()];
      let mut next = 0;

      while let Some(document) = found.get(next).cloned() {
         next += 1;
         let undo_steps = document.undo_steps.borrow();
         let redo_steps = document.redo_steps.borrow();
         let groups = undo_steps
            .iter()
            .chain(redo_steps.iter())
            .filter_map(|step| step.group.as_ref());

         for member in groups.flat_map(|group| group.members()) {
            if member.is_dirty() && !found.iter().any(|known| Rc::ptr_eq(known, &member)) {
               found.push(member);
            }
         }
      }

      found
   }

   /// The steps undo() or redo() takes from, oldest first.
   pub(super) fn history(&self, forward: bool) -> &RefCell<Vec<EditStep>> {
      if forward {
         &self.redo_steps
      } else {
         &self.undo_steps
      }
   }

   /// Whether a history's newest step is part of a group.
   pub(super) fn is_next(&self, forward: bool, group: &Rc<EditGroup>) -> bool {
      self
         .history(forward)
         .borrow()
         .last()
         .is_some_and(|step| step.is_in(group))
   }

   /// Moves the newest step of one history to the other, exchanging the manifests.
   pub(super) fn swap_step(&self, forward: bool) {
      let taken = self.history(forward).borrow_mut().pop();

      if let Some(mut step) = taken {
         step.data = self.data.replace(step.data);
         self.history(!forward).borrow_mut().push(step);
      }
   }

   /// Takes back a step of a group that failed, without a redo step. Tells whether it was the newest step.
   pub(super) fn revert_step(&self, id: u64) -> bool {
      let mut steps = self.undo_steps.borrow_mut();

      if steps.last().is_none_or(|step| step.id != id) {
         return false;
      }

      if let Some(step) = steps.pop() {
         self.data.replace(step.data);
      }

      true
   }

   /// Sets the unsaved state after a change.
   pub(super) fn set_state(&self, unsaved: bool) {
      self.dirty.set(unsaved);
      self.revision.set(self.revision.get() + 1);
   }

   /// After a new step: clears the redo history and keeps the newest steps, group members included.
   pub(super) fn settle(&self) {
      let undone = self.redo_steps.take();
      drop_through(true, undone.into_iter().filter_map(|step| step.group).collect());

      let extra = self.undo_steps.borrow().len().saturating_sub(HISTORY_LIMIT);
      let trimmed: Vec<EditStep> = self.undo_steps.borrow_mut().drain(..extra).collect();
      drop_through(false, trimmed.into_iter().filter_map(|step| step.group).collect());
   }

   fn take_step(&self, forward: bool) -> bool {
      let Some(group) = self
         .history(forward)
         .borrow()
         .last()
         .map(|step| step.group.clone())
      else {
         return false;
      };

      if let Some(group) = group {
         return group.step(forward);
      }

      self.swap_step(forward);
      self.set_state(true);
      true
   }
}

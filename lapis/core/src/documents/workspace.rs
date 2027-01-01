//! The open game's documents, shared: one per file, whichever page opens it first.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use indexmap::IndexMap;

use super::document::{Document, DocumentRef};
use crate::compilers::manifest_paths::resolved;
use crate::error::Outcome;
use crate::refuse;

/// Holds documents in a [`Workspace`]: they stay shared while it lives.
#[derive(Debug, Default)]
pub struct Owner;

/// A shared document with the owners that hold it.
struct Shared {
   document: DocumentRef,
   owners: Vec<Weak<Owner>>,
}

/// The documents of one open game. A file opened twice would become two documents, and saving one would overwrite
/// the other's changes; here every page gets the same one, with one history and one unsaved mark. A document that no
/// owner holds any more leaves once it has no unsaved changes.
#[derive(Default)]
pub struct Workspace {
   shared: RefCell<IndexMap<PathBuf, Shared>>,
}

impl Workspace {
   /// A file's shared document, when it is open.
   pub fn find(&self, path: &Path) -> Option<DocumentRef> {
      self
         .shared
         .borrow()
         .get(&resolved(path))
         .map(|shared| shared.document.clone())
   }

   /// A file's shared document: the open one, or opened now.
   pub fn open(&self, path: &Path, schema: &str, owner: &Rc<Owner>) -> Outcome<DocumentRef> {
      self.open_with(path, schema, owner, |file| Document::open(file, schema))
   }

   /// A file's shared document: the open one, or what an opener makes (for a file that may not exist yet).
   pub fn open_with(
      &self,
      path: &Path,
      schema: &str,
      owner: &Rc<Owner>,
      opener: impl FnOnce(&Path) -> Outcome<DocumentRef>,
   ) -> Outcome<DocumentRef> {
      let file = resolved(path);
      self.prune();

      let document = match self.find(&file) {
         Some(found) if found.schema() != schema => {
            refuse!("{} is open as {}, not {schema}", file.display(), found.schema())
         }
         Some(found) => found,
         None => opener(&file)?,
      };

      self.adopt(document.clone(), owner);
      Ok(document)
   }

   /// Shares a document that was made elsewhere. When its file is open already, that document is the shared one: use
   /// the one given back.
   pub fn adopt(&self, document: DocumentRef, owner: &Rc<Owner>) -> DocumentRef {
      let mut all = self.shared.borrow_mut();
      let shared = all.entry(resolved(document.path())).or_insert_with(|| Shared {
         document,
         owners: Vec::new(),
      });

      if !shared
         .owners
         .iter()
         .any(|known| known.ptr_eq(&Rc::downgrade(owner)))
      {
         shared.owners.push(Rc::downgrade(owner));
      }

      shared.document.clone()
   }

   /// Ends an owner's hold of a file (it is not part of the owner's data any more).
   pub fn forget(&self, path: &Path, owner: &Rc<Owner>) {
      if let Some(shared) = self.shared.borrow_mut().get_mut(&resolved(path)) {
         shared.owners.retain(|known| !known.ptr_eq(&Rc::downgrade(owner)));
      }
   }

   /// Ends an owner's hold of every file. What nobody else holds leaves at once, with its unsaved changes.
   pub fn release(&self, owner: &Rc<Owner>) {
      let leaving = Rc::downgrade(owner);
      self.shared.borrow_mut().retain(|_, shared| {
         let is_held = shared.owners.iter().any(|known| known.ptr_eq(&leaving));
         shared.owners.retain(|known| !known.ptr_eq(&leaving));
         !is_held || shared.owners.iter().any(|known| known.strong_count() > 0)
      });
   }

   /// Every shared document, in the order they opened.
   pub fn documents(&self) -> Vec<DocumentRef> {
      self.prune();
      self
         .shared
         .borrow()
         .values()
         .map(|shared| shared.document.clone())
         .collect()
   }

   /// The documents an owner holds, in the order they opened.
   pub fn held_by(&self, owner: &Rc<Owner>) -> Vec<DocumentRef> {
      let wanted = Rc::downgrade(owner);
      let all = self.shared.borrow();
      let held = all
         .values()
         .filter(|shared| shared.owners.iter().any(|known| known.ptr_eq(&wanted)));
      held.map(|shared| shared.document.clone()).collect()
   }

   /// The shared documents with unsaved changes.
   pub fn dirty(&self) -> Vec<DocumentRef> {
      self
         .documents()
         .into_iter()
         .filter(|document| document.is_dirty())
         .collect()
   }

   /// Writes every shared document with unsaved changes. Gives the files written.
   pub fn save_dirty(&self) -> Outcome<Vec<PathBuf>> {
      let mut written = Vec::new();

      for document in self.dirty() {
         document.save()?;
         written.push(document.path().to_path_buf());
      }

      self.prune();
      Ok(written)
   }

   /// Drops the documents nobody holds any more, unless they have unsaved changes.
   fn prune(&self) {
      self.shared.borrow_mut().retain(|_, shared| {
         shared.owners.retain(|owner| owner.strong_count() > 0);
         !shared.owners.is_empty() || shared.document.is_dirty()
      });
   }
}

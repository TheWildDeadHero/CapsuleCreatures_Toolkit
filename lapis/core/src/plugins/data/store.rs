//! Where the documents of a game's files come from.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use crate::compilers::manifest_paths::resolved;
use crate::documents::{Document, DocumentRef, empty_manifest};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr};
use crate::refuse;
use crate::worlds::World;

/// The schema of a listed file that does not exist yet: only maps can be missing.
const MISSING_SCHEMA: &str = "capsule.map/2";

/// Gives the documents of a game's files.
pub trait Store {
   /// The document of a file.
   fn document(&self, path: &Path) -> Outcome<DocumentRef>;

   /// The open documents; their changes count.
   fn opened(&self) -> Vec<DocumentRef>;
}

/// The schema of a file that the Studio edits.
pub fn schema_of(path: &Path) -> Outcome<String> {
   let shown = path.display();
   let data = json::load(path).map_err(|e| StudioError::new(format!("{shown}: cannot read ({e})")))?;
   let schema = data.get("schema").unwrap_or(&Json::Null);

   match schema.as_text().filter(|own| empty_manifest(own).is_some()) {
      Some(schema) => Ok(schema.to_string()),
      None => refuse!("{shown}: the Studio does not edit {} files", repr(schema)),
   }
}

/// Documents opened from files: the command line's.
#[derive(Default)]
pub struct FileStore {
   documents: RefCell<IndexMap<PathBuf, DocumentRef>>,
}

impl FileStore {
   /// Writes what changed. Gives the files.
   pub fn save(&self) -> Outcome<Vec<PathBuf>> {
      let mut written = Vec::new();

      for (path, document) in self.documents.borrow().iter() {
         if document.is_dirty() {
            document.save()?;
            written.push(path.clone());
         }
      }

      Ok(written)
   }
}

impl Store for FileStore {
   fn document(&self, path: &Path) -> Outcome<DocumentRef> {
      let path = resolved(path);

      if let Some(open) = self.documents.borrow().get(&path) {
         return Ok(Rc::clone(open));
      }

      let document = Document::open_keeping_layout(&path, &schema_of(&path)?)?;
      self.documents.borrow_mut().insert(path, Rc::clone(&document));
      Ok(document)
   }

   fn opened(&self) -> Vec<DocumentRef> {
      self.documents.borrow().values().cloned().collect()
   }
}

/// A world's documents, which its pages share.
pub struct WorldStore<'a> {
   world: &'a World,
}

impl<'a> WorldStore<'a> {
   /// The documents of a world.
   pub fn new(world: &'a World) -> Self {
      Self { world }
   }
}

impl Store for WorldStore<'_> {
   fn document(&self, path: &Path) -> Outcome<DocumentRef> {
      if let Some(open) = self.world.workspace().find(path) {
         // The world holds it from now on, so that saving the world saves it.
         return self.world.open_file(path, open.schema());
      }

      let schema = if path.exists() {
         schema_of(path)?
      } else {
         MISSING_SCHEMA.to_string()
      };
      self.world.open_file(path, &schema)
   }

   fn opened(&self) -> Vec<DocumentRef> {
      self.world.workspace().documents()
   }
}

/// Opens a game's file as something else opens it.
type Opener<'a> = &'a dyn Fn(&Path) -> Outcome<DocumentRef>;

/// Documents that something else opens: a rename's.
pub struct OpenerStore<'a> {
   opener: Opener<'a>,
   documents: RefCell<Vec<DocumentRef>>,
}

impl<'a> OpenerStore<'a> {
   /// Documents from an opener. Those that are open already count from the start.
   pub fn new(opener: Opener<'a>, open: Vec<DocumentRef>) -> Self {
      Self {
         opener,
         documents: RefCell::new(open),
      }
   }
}

impl Store for OpenerStore<'_> {
   fn document(&self, path: &Path) -> Outcome<DocumentRef> {
      let document = (self.opener)(path)?;
      let mut documents = self.documents.borrow_mut();

      if !documents.iter().any(|own| Rc::ptr_eq(own, &document)) {
         documents.push(Rc::clone(&document));
      }

      Ok(document)
   }

   fn opened(&self) -> Vec<DocumentRef> {
      self.documents.borrow().clone()
   }
}

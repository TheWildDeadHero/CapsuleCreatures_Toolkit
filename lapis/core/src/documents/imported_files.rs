//! Data files a manifest imported: samples, songs, MIDI files. They wait for the next save.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::error::{Outcome, StudioError, system_message};

/// The data files of one manifest that no save wrote yet, by the paths the manifest names them with.
#[derive(Default)]
pub struct ImportedFiles {
   pending: RefCell<IndexMap<String, Rc<Vec<u8>>>>,
   changes: Cell<u64>,
}

impl ImportedFiles {
   /// Holds a file until the next save.
   pub fn add(&self, path: &str, bytes: Vec<u8>) {
      self.put(path, Some(Rc::new(bytes)));
   }

   /// Puts back what waited for a path before, or nothing.
   pub fn put(&self, path: &str, bytes: Option<Rc<Vec<u8>>>) {
      let mut pending = self.pending.borrow_mut();
      self.changes.set(self.changes.get() + 1);

      match bytes {
         Some(bytes) => {
            pending.insert(path.to_string(), bytes);
         }
         None => {
            pending.shift_remove(path);
         }
      }
   }

   /// Grows with every change.
   pub fn changes(&self) -> u64 {
      self.changes.get()
   }

   /// The bytes of a file that waits.
   pub fn get(&self, path: &str) -> Option<Rc<Vec<u8>>> {
      self.pending.borrow().get(path).cloned()
   }

   /// Whether files wait for the next save.
   pub fn is_empty(&self) -> bool {
      self.pending.borrow().is_empty()
   }

   /// Takes every file that waits.
   pub(super) fn taken(&self) -> Self {
      Self {
         pending: RefCell::new(self.pending.take()),
         changes: Cell::default(),
      }
   }

   /// Writes the files a manifest still names, and forgets the rest.
   pub(super) fn write(&self, folder: &Path, used: &[String]) -> Outcome<()> {
      let pending = self.pending.borrow();

      for (path, bytes) in pending.iter().filter(|(path, _)| used.contains(path)) {
         let file = folder.join(path);
         let written = std::fs::create_dir_all(file.parent().unwrap_or(folder))
            .and_then(|()| std::fs::write(&file, bytes.as_slice()));
         written.map_err(|problem| StudioError::new(system_message(&problem, &file)))?;
      }

      drop(pending);
      self.pending.borrow_mut().clear();
      Ok(())
   }
}

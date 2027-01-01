//! Files that another program changes while they are open here.

use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use super::document::{Document, DocumentRef};
use super::schemas::EFFECT_SOURCE_SCHEMA;
use super::workspace::Workspace;
use crate::error::Outcome;
use crate::refuse;

/// The undo step that loading a file again makes.
const LOAD_AGAIN: &str = "Load the changed file";

/// What tells one state of a file from another without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
   changed: SystemTime,
   bytes: u64,
}

impl Stamp {
   /// A file as it is now; nothing when there is none.
   pub fn of(path: &Path) -> Option<Self> {
      let found = path.metadata().ok()?;
      Some(Self {
         changed: found.modified().ok()?,
         bytes: found.len(),
      })
   }
}

impl Document {
   /// What the file holds now.
   fn read_again(&self) -> Outcome<DocumentRef> {
      if self.schema() == EFFECT_SOURCE_SCHEMA {
         Self::open_text(self.path())
      } else {
         Self::open_named(self.path(), self.schema())
      }
   }

   /// The file's state when another program changed it since it was read or saved here. A file that only was written
   /// again with the same content did not change.
   pub fn changed_outside(&self) -> Option<Stamp> {
      let seen = self.seen.get()?;
      let now = Stamp::of(self.path()).filter(|now| *now != seen)?;

      let is_same = !self.is_dirty() && self.read_again().is_ok_and(|file| *file.data() == *self.data());

      if is_same {
         self.seen.set(Some(now));
      }

      (!is_same).then_some(now)
   }

   /// Takes what another program wrote into the file, as an undo step: undoing it brings back what was here.
   pub fn load_again(self: &Rc<Self>) -> Outcome<()> {
      let file = self.read_again()?;
      let data = file.data().clone();
      self.edit(LOAD_AGAIN, |own| {
         *own = data;
         Ok(())
      })?;
      self.seen.set(file.seen.get());
      self.set_state(false);
      Ok(())
   }

   /// Keeps what is here: the next save writes over what another program wrote.
   pub fn keep_mine(&self) {
      self.seen.set(Stamp::of(self.path()));
      self.mark_unsaved();
   }
}

impl Workspace {
   /// The documents whose file another program changed since it was read or saved here, with the file's state.
   pub fn changed_outside(&self) -> Vec<(DocumentRef, Stamp)> {
      let changed = |document: DocumentRef| {
         let stamp = document.changed_outside()?;
         Some((document, stamp))
      };
      self.documents().into_iter().filter_map(changed).collect()
   }

   /// Refuses to save while a file with unsaved changes here was changed by another program.
   pub fn check_unchanged(&self) -> Outcome<()> {
      for (document, _) in self.changed_outside() {
         if document.is_dirty() {
            refuse!(
               "{}: another program changed it since it was read here",
               document.path().display()
            );
         }
      }

      Ok(())
   }
}

#[cfg(test)]
mod tests {
   use std::fs;

   use super::*;
   use crate::json::Json;

   const SCHEMA: &str = "capsule.bestiary/1";

   #[test]
   fn notices_and_loads_what_another_program_wrote() {
      let folder = std::env::temp_dir().join(format!("studio-outside-{}", std::process::id()));
      fs::create_dir_all(&folder).expect("a folder for the test");
      let path = folder.join("bestiary.json");
      let written = |name: &str| format!("{{\"schema\": \"{SCHEMA}\", \"name\": \"{name}\"}}");
      fs::write(&path, written("a")).expect("the file is written");
      let document = Document::open(&path, SCHEMA).expect("the file is a document");
      let is_changed = || document.changed_outside().is_some();
      let name = || document.data().text("name").map(str::to_string);
      assert!(!is_changed());

      let edit = |name: &str| {
         document.edit("Name", |data| {
            data.set("name", Json::from(name));
            Ok(())
         })
      };
      edit("mine").expect("the change is fine");
      fs::write(&path, written("theirs")).expect("the file is written");
      assert!(is_changed());
      document.load_again().expect("the file is fine");
      assert_eq!(name().as_deref(), Some("theirs"));
      assert!(!document.is_dirty() && !is_changed());
      document.undo();
      assert_eq!(name().as_deref(), Some("mine"));

      fs::write(&path, written("again theirs")).expect("the file is written");
      assert!(is_changed());
      document.keep_mine();
      assert!(!is_changed() && document.is_dirty());
      document.save().expect("the file can be written");
      assert!(!is_changed());
      fs::remove_dir_all(&folder).expect("the test's folder goes");
   }
}

//! A page with a data file, read-only.

use std::path::{Path, PathBuf};

use crate::error::Outcome;
use crate::studio::data_view::{DataDeed, DataView};
use crate::studio::form::{Element, Input};
use crate::studio::page::Page;

/// Before the file in the page's name.
const ID: &str = "data:";

/// The page.
pub struct DataPage {
   id: String,
   title: String,
   view: DataView,
   is_closed: bool,
   changes: u64,
}

impl DataPage {
   /// The name of a file's page.
   pub fn id_of(path: &Path) -> String {
      format!("{ID}{}", path.display())
   }

   /// Whether a page's name is one of a data file.
   pub fn is_one(id: &str) -> bool {
      id.starts_with(ID)
   }

   /// Reads a file.
   pub fn open(path: &Path) -> Outcome<Self> {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      Ok(Self {
         id: Self::id_of(path),
         title: format!("{name} (read-only)"),
         view: DataView::open(path)?,
         is_closed: false,
         changes: 0,
      })
   }
}

impl Page for DataPage {
   fn id(&self) -> &str {
      &self.id
   }

   fn title(&self) -> &str {
      &self.title
   }

   fn revision(&self) -> u64 {
      self.changes
   }

   fn form(&self) -> Element {
      self.view.form()
   }

   fn input(&mut self, id: &str, input: Input) {
      self.is_closed |= self.view.input(id, &input) == DataDeed::Close;
      self.changes += 1;
   }

   fn is_finished(&self) -> bool {
      self.is_closed
   }

   fn file(&self) -> Option<PathBuf> {
      Some(self.view.file().path.clone())
   }

   fn is_dirty(&self) -> bool {
      false
   }

   fn undo_label(&self) -> Option<String> {
      None
   }

   fn redo_label(&self) -> Option<String> {
      None
   }

   fn undo(&mut self) {}

   fn redo(&mut self) {}

   fn save(&mut self) -> Outcome<()> {
      Ok(())
   }
}

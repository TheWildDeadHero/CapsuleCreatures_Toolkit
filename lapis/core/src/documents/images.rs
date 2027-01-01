//! The images of a manifest: imported ones that wait for the next save, and the ones in files.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use indexmap::IndexMap;

use crate::compilers::{PixelImage, png_file};
use crate::error::{Outcome, StudioError};

/// A shared picture.
pub type ImageRef = Rc<PixelImage>;

/// The images of one manifest, by the paths the manifest names them with.
#[derive(Default)]
pub struct Images {
   /// Imported, not written yet.
   pending: RefCell<IndexMap<String, ImageRef>>,
   /// Read from files, with the files' times.
   read: RefCell<HashMap<String, (SystemTime, ImageRef)>>,
}

impl Images {
   /// Holds an imported image until the next save.
   pub fn add(&self, path: &str, image: PixelImage) {
      self.pending.borrow_mut().insert(path.to_string(), Rc::new(image));
   }

   /// Whether images wait for the next save.
   pub fn is_pending(&self) -> bool {
      !self.pending.borrow().is_empty()
   }

   /// The imported images that wait for the next save.
   pub fn pending(&self) -> IndexMap<String, ImageRef> {
      self.pending.borrow().clone()
   }

   /// The images that wait for the next save, by their paths in the manifest.
   pub fn imported(&self) -> HashMap<String, PixelImage> {
      let pending = self.pending.borrow();
      pending
         .iter()
         .map(|(path, image)| (path.clone(), (**image).clone()))
         .collect()
   }

   /// An image: the imported one, or the file's; nothing when it cannot be read.
   pub fn get(&self, folder: &Path, path: &str) -> Option<ImageRef> {
      if let Some(image) = self.pending.borrow().get(path) {
         return Some(image.clone());
      }

      let file = folder.join(path);
      let time = file.metadata().and_then(|found| found.modified()).ok()?;

      if let Some((known, image)) = self.read.borrow().get(path).filter(|(known, _)| *known == time) {
         let _ = known;
         return Some(image.clone());
      }

      let image = Rc::new(png_file::read(&file).ok()?);
      self
         .read
         .borrow_mut()
         .insert(path.to_string(), (time, image.clone()));
      Some(image)
   }

   /// A manifest path for a new image, "folder/stem.png", with a number when that name is used already.
   pub fn unique_path(&self, base: &Path, folder: &str, stem: &str, used: &[String]) -> String {
      let kept = |c: char| {
         if c.is_alphanumeric() || c == '-' || c == '_' {
            c
         } else {
            '_'
         }
      };
      let cleaned: String = stem.to_lowercase().chars().map(kept).collect();
      let safe = match cleaned.trim_matches('_') {
         "" => "frame",
         name => name,
      };
      let names = std::iter::once(format!("{folder}/{safe}.png"))
         .chain((1..).map(|number: u32| format!("{folder}/{safe}_{number}.png")));
      let is_free = |name: &String| {
         !self.pending.borrow().contains_key(name) && !used.contains(name) && !base.join(name).exists()
      };
      names.into_iter().find(is_free).expect("some number is free")
   }

   /// Writes the imported images among the ones a manifest names, and forgets the rest.
   pub(super) fn write(&self, folder: &Path, used: &[String]) -> Outcome<()> {
      for (path, image) in self
         .pending
         .borrow()
         .iter()
         .filter(|(path, _)| used.contains(path))
      {
         let file = folder.join(path);

         if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)
               .map_err(|e| StudioError::new(format!("{}: {e}", parent.display())))?;
         }

         png_file::write(&file, image)?;
      }

      self.pending.borrow_mut().clear();
      self.read.borrow_mut().clear();
      Ok(())
   }
}

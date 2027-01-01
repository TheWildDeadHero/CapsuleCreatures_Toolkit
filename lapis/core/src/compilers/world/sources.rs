//! Where a world's compile reads its manifests: the open documents, with their unsaved edits, and the files.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use crate::compilers::manifest_paths::resolved;
use crate::compilers::manifests::strip;
use crate::compilers::tileset_compiler::{self, ImportedImages};
use crate::compilers::{CompiledMap, PixelImage, Tileset};
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, parse};

/// What a compile step gave, shared: a result, or why there is none.
type Shared<T> = Result<Rc<T>, StudioError>;

/// When a kept manifest is out of date.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stamp {
   /// An open document at a revision.
   Open(u64),
   /// A file of a time and size.
   File(Option<SystemTime>, u64),
}

/// The open documents of a world as they are now, to compile them elsewhere (in a thread of its own).
#[derive(Clone, Default)]
pub struct Snapshot {
   /// The world file.
   pub world: PathBuf,
   /// The engine the world is compiled for.
   pub engine: Option<PathBuf>,
   /// The scripts manifest the game's project names.
   pub scripts: Option<PathBuf>,
   /// The manifests by their files.
   pub manifests: HashMap<PathBuf, Json>,
   /// Imported images that are not written yet, by the manifest that names them.
   pub images: HashMap<PathBuf, ImportedImages>,
}

impl Snapshot {
   /// Compiles the world as it was. This may run in a thread of its own.
   pub fn validate(self) -> Outcome<()> {
      if let Some(engine) = &self.engine {
         engine::use_engine(engine);
      }

      let (world, scripts) = (self.world.clone(), self.scripts.clone());
      let scope = super::Scope {
         maps: None,
         scripts: scripts.as_deref(),
      };
      super::compile(&world, &Sources::of(self), scope).map(|_| ())
   }
}

/// Reads manifests without their editor data, each once until it changes.
#[derive(Default)]
pub struct Sources {
   manifests: RefCell<HashMap<PathBuf, (Stamp, Rc<Json>)>>,
   images: RefCell<HashMap<PathBuf, ImportedImages>>,
   tilesets: RefCell<HashMap<String, Shared<Tileset>>>,
   maps: RefCell<HashMap<String, Shared<CompiledMap>>>,
}

impl Sources {
   /// What a snapshot holds, over the files.
   pub fn of(snapshot: Snapshot) -> Self {
      let manifests = snapshot.manifests.into_iter();
      let open = manifests.map(|(path, data)| (path, (Stamp::Open(0), Rc::new(strip(&data)))));
      Self {
         manifests: RefCell::new(open.collect()),
         images: RefCell::new(snapshot.images),
         ..Self::default()
      }
   }

   /// Takes an open document's manifest, unless this revision of it is known.
   pub fn offer(&self, path: &Path, revision: u64, data: &Json) {
      let mut manifests = self.manifests.borrow_mut();
      let stamp = Stamp::Open(revision);

      if manifests.get(path).is_none_or(|(known, _)| *known != stamp) {
         manifests.insert(path.to_path_buf(), (stamp, Rc::new(strip(data))));
      }
   }

   /// Takes the images of a manifest that are not written yet.
   pub fn offer_images(&self, path: &Path, images: ImportedImages) {
      if images.is_empty() {
         self.images.borrow_mut().remove(path);
      } else {
         self.images.borrow_mut().insert(path.to_path_buf(), images);
      }
   }

   /// Drops the documents that are closed now.
   pub fn keep_open(&self, is_open: impl Fn(&Path) -> bool) {
      let is_file = |stamp: &Stamp| matches!(stamp, Stamp::File(..));
      let mut manifests = self.manifests.borrow_mut();
      manifests.retain(|path, (stamp, _)| is_file(stamp) || is_open(path));
   }

   /// Takes a tileset that is compiled already.
   pub fn offer_tileset(&self, name: &str, tileset: Shared<Tileset>) {
      self.tilesets.borrow_mut().insert(name.to_string(), tileset);
   }

   /// Takes a map that is compiled already.
   pub fn offer_map(&self, name: &str, map: Shared<CompiledMap>) {
      self.maps.borrow_mut().insert(name.to_string(), map);
   }

   /// Forgets the tilesets and maps that were compiled elsewhere.
   pub fn forget_compiled(&self) {
      self.tilesets.borrow_mut().clear();
      self.maps.borrow_mut().clear();
   }

   /// Reads a manifest. Messages name the place it is used at.
   pub fn load(&self, path: &Path, at: &str) -> Outcome<Rc<Json>> {
      let path = resolved(path);
      let known = self.manifests.borrow().get(&path).cloned();

      if let Some((Stamp::Open(_), manifest)) = &known {
         return Ok(manifest.clone());
      }

      let file = path.metadata().ok();
      let size = file.as_ref().map_or(0, |file| file.len());
      let stamp = Stamp::File(file.and_then(|file| file.modified().ok()), size);

      if let Some((_, manifest)) = known.filter(|(known, _)| *known == stamp) {
         return Ok(manifest);
      }

      let text = std::fs::read_to_string(&path)
         .map_err(|e| StudioError::new(format!("{at}: cannot read {}: {}", path.display(), reason(&e))))?;
      let read = parse(&text).map_err(|e| StudioError::new(format!("{at}: {}: {e}", path.display())))?;
      let manifest = Rc::new(strip(&read));
      self
         .manifests
         .borrow_mut()
         .insert(path, (stamp, manifest.clone()));
      Ok(manifest)
   }

   /// A map that was compiled elsewhere.
   pub(super) fn compiled_map(&self, name: &str) -> Option<Shared<CompiledMap>> {
      self.maps.borrow().get(name).cloned()
   }

   /// Compiles a tileset.
   pub(super) fn tileset(&self, name: &str, path: &Path) -> Shared<Tileset> {
      if let Some(known) = self.tilesets.borrow().get(name) {
         return known.clone();
      }

      let path = resolved(path);
      let source = self.load(&path, &format!("tileset {}", crate::json::repr_text(name)))?;
      let images = self.images.borrow();
      let none = HashMap::<String, PixelImage>::new();
      let imported = images.get(&path).unwrap_or(&none);
      tileset_compiler::compile_with(name, &path, &source, imported).map(Rc::new)
   }
}

/// Why the system refused a file, without the error's number.
pub fn reason(error: &std::io::Error) -> String {
   let text = error.to_string();
   let end = text.rfind(" (os error").unwrap_or(text.len());
   text[..end].to_string()
}

//! An open world.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use indexmap::IndexMap;

use super::battle_targets::SavedNames;
use super::compile::WorldCompiles;
use super::format::{MAP_SCHEMA, TILESET_SCHEMA, WORLD_SCHEMA};
use super::map_dictionary;
use super::map_heads::MapHeads;
use super::regions;
use crate::compilers::manifest_paths::resolved;
use crate::compilers::world::tree;
use crate::compilers::{CompiledMap, Tileset, map_compiler, tileset_compiler};
use crate::documents::{Document, DocumentRef, Owner, Workspace};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// Compiled maps kept, the most recently used: a large world has hundreds.
const MAP_CACHE_SIZE: usize = 8;

/// What a compile gave: a shared result, or the reason there is none.
pub type Compiled<T> = Result<Rc<T>, StudioError>;

/// A compile kept with what it depended on.
pub(super) struct Kept<T> {
   pub(super) key: String,
   pub(super) result: Compiled<T>,
}

/// An open world: its manifest and the tilesets and maps it lists. Each file is a document of its own, opened when it
/// is first needed and saved with the others. Compiles are kept until something they read changes.
pub struct World {
   pub(super) file: DocumentRef,
   /// The game's documents, shared with the other pages.
   workspace: Rc<Workspace>,
   /// Holds this world's documents in the workspace.
   owner: Rc<Owner>,
   tileset_cache: RefCell<HashMap<String, Kept<Tileset>>>,
   map_cache: RefCell<IndexMap<String, Kept<CompiledMap>>>,
   pub(super) compiles: WorldCompiles,
   pub(super) map_heads: MapHeads,
   followed_battle: RefCell<Vec<String>>,
}

impl World {
   /// Opens a world file.
   pub fn open(path: &Path) -> Outcome<Self> {
      Self::open_in(path, &Rc::default())
   }

   /// Opens a world file among a game's documents.
   pub fn open_in(path: &Path, workspace: &Rc<Workspace>) -> Outcome<Self> {
      let owner = Rc::default();
      // A file that cannot be read is named as it was given.
      let file = workspace.open_with(path, WORLD_SCHEMA, &owner, |full| {
         Document::open(if path.exists() { full } else { path }, WORLD_SCHEMA)
      })?;
      Ok(Self::with_file(file, workspace, owner))
   }

   /// Starts a world that no file holds yet; the first save writes it.
   pub fn start(path: &Path, id: Json, workspace: &Rc<Workspace>) -> Outcome<Self> {
      let owner = Rc::default();
      let file = Document::empty(path, WORLD_SCHEMA)?;
      file.edit("New world", |world| {
         world.set("id", id);
         Ok(())
      })?;
      file.forget_steps();
      Ok(Self::with_file(workspace.adopt(file, &owner), workspace, owner))
   }

   fn with_file(file: DocumentRef, workspace: &Rc<Workspace>, owner: Rc<Owner>) -> Self {
      file.group_edits();
      Self {
         file,
         workspace: workspace.clone(),
         owner,
         tileset_cache: RefCell::default(),
         map_cache: RefCell::default(),
         compiles: WorldCompiles::default(),
         map_heads: MapHeads::default(),
         followed_battle: RefCell::default(),
      }
   }

   /// The world manifest's document.
   pub fn file(&self) -> &DocumentRef {
      &self.file
   }

   /// The tilesets the world lists.
   pub fn tileset_names(&self) -> Vec<String> {
      self.names("tilesets")
   }

   /// The maps the world lists.
   pub fn map_names(&self) -> Vec<String> {
      self.names("maps")
   }

   /// The world's behaviors, in index order.
   pub fn behavior_names(&self) -> Vec<String> {
      let world = self.file.data();
      let objects = world
         .entries("behaviors")
         .iter()
         .filter(|b| b.as_object().is_some());
      objects
         .map(|b| b.text("name").unwrap_or("?").to_string())
         .collect()
   }

   /// Whether a document has unsaved changes.
   pub fn is_dirty(&self) -> bool {
      self.documents().iter().any(|document| document.is_dirty())
   }

   /// The world's documents opened so far, its own first.
   pub fn documents(&self) -> Vec<DocumentRef> {
      self.workspace.held_by(&self.owner)
   }

   /// The game's documents.
   pub fn workspace(&self) -> &Rc<Workspace> {
      &self.workspace
   }

   /// What holds this world's documents: a page's further files of the world are opened with it.
   pub fn owner(&self) -> &Rc<Owner> {
      &self.owner
   }

   /// A map as the compilers read it: with a tree, its levels' values filled in. While the tree is wrong the map is
   /// as it is written; compiling the whole world says why.
   fn with_level_values<'a>(&self, name: &str, map: &'a Json) -> Cow<'a, Json> {
      let world = self.file.data();

      if !regions::has_tree(&world) {
         return Cow::Borrowed(map);
      }

      let resolved = || {
         let tree = tree::load(&world, &self.names("maps")).ok()??;
         tree.subregion_of.get(name)?;
         let file = resolved(&self.file_of("maps", name)?);
         let resolved = tree.resolved_map(name, map, &file, &resolved(self.file.path()));
         Some(resolved.ok()?.manifest)
      };
      resolved().map_or(Cow::Borrowed(map), Cow::Owned)
   }

   fn names(&self, kind: &str) -> Vec<String> {
      let world = self.file.data();
      let listed = world.get(kind).and_then(Json::as_object);
      listed
         .map(|entries| entries.keys().cloned().collect())
         .unwrap_or_default()
   }

   // -- documents ----------------------------------------------------------------------------------------------------

   /// A map's document.
   pub fn map(&self, name: &str) -> Outcome<DocumentRef> {
      self.document("maps", name, MAP_SCHEMA)
   }

   /// A tileset's document.
   pub fn tileset(&self, name: &str) -> Outcome<DocumentRef> {
      self.document("tilesets", name, TILESET_SCHEMA)
   }

   /// A tileset's metatile names in order. A tileset the world does not list, or whose file cannot be read, has none;
   /// compiling a map that uses it says why.
   pub fn metatile_names(&self, tileset_name: &str) -> Vec<String> {
      let Ok(tileset) = self.tileset(tileset_name) else {
         return Vec::new();
      };
      let data = tileset.data();
      let objects = data
         .entries("metatiles")
         .iter()
         .filter(|m| m.as_object().is_some());
      objects
         .map(|m| m.text("name").unwrap_or("?").to_string())
         .collect()
   }

   /// The tilesets of this world a map draws from.
   pub fn tilesets_of(&self, map_data: &Json) -> Vec<String> {
      let known = self.tileset_names();
      let mut used = map_dictionary::tilesets(map_data, &known);
      used.retain(|t| known.contains(t));
      used
   }

   /// Saves every document with changes. The world file goes last, so a failed save never leaves it listing a file
   /// that was not written.
   pub fn save_all(&self) -> Outcome<()> {
      let others = self
         .documents()
         .into_iter()
         .filter(|document| !Rc::ptr_eq(document, &self.file));

      for document in others
         .chain([self.file.clone()])
         .filter(|document| document.is_dirty())
      {
         self.save_one(&document)?;
      }

      Ok(())
   }

   /// Saves one document, then the world file when it has changes too: it lists the document.
   pub fn save_document(&self, document: &DocumentRef) -> Outcome<()> {
      for document in [document, &self.file] {
         if document.is_dirty() {
            self.save_one(document)?;
         }
      }

      Ok(())
   }

   /// Writes a document. After the world file, the battle's field actions follow the names it renamed.
   fn save_one(&self, document: &DocumentRef) -> Outcome<()> {
      if !Rc::ptr_eq(document, &self.file) {
         return document.save();
      }

      let before = SavedNames::read(document.path());
      document.save()?;
      self
         .followed_battle
         .replace(before.follow_renames(document.path())?);
      Ok(())
   }

   /// The battle's field actions that followed the last save, as "field action NAME: OLD -> NEW".
   pub fn followed_battle(&self) -> Vec<String> {
      self.followed_battle.borrow().clone()
   }

   pub(super) fn resolve(&self, relative: &str) -> PathBuf {
      self.file.folder().join(relative)
   }

   /// The file of a listed tileset or map ("tilesets", "maps").
   pub fn file_of(&self, kind: &str, name: &str) -> Option<PathBuf> {
      let world = self.file.data();
      let relative = world.get(kind)?.text(name)?;
      Some(self.resolve(relative))
   }

   /// A document of this world that is open.
   pub(super) fn open_document(&self, path: &Path) -> Option<DocumentRef> {
      self
         .workspace
         .find(path)
         .filter(|found| self.documents().iter().any(|own| Rc::ptr_eq(own, found)))
   }

   fn document(&self, kind: &str, name: &str, schema: &str) -> Outcome<DocumentRef> {
      let Some(path) = self.file_of(kind, name) else {
         refuse!(
            "the world has no {} {}",
            kind.trim_end_matches('s'),
            repr_text(name)
         );
      };

      self.open_file(&path, schema)
   }

   /// The document of any file among the world's, opened with it and saved with it. A listed file that was never
   /// written (an earlier save failed) starts empty and is written with the next save.
   pub fn open_file(&self, path: &Path, schema: &str) -> Outcome<DocumentRef> {
      self.workspace.open_with(path, schema, &self.owner, |file| {
         let document = if file.exists() {
            Document::open(file, schema)?
         } else {
            let started = Document::empty(file, schema)?;
            started.edit("Start", |data| {
               let stem = file.file_stem().unwrap_or_default();
               data.set("id", stem.to_string_lossy().into_owned());
               Ok(())
            })?;
            started.forget_steps();
            started.mark_unsaved();
            started
         };

         // Edits of the world made inside a map's step belong to it.
         document.group_edits();
         Ok(document)
      })
   }

   // -- compiling ----------------------------------------------------------------------------------------------------

   /// A tileset, compiled once per change of its manifest or its images.
   pub fn compiled_tileset(&self, name: &str) -> Compiled<Tileset> {
      let document = self.tileset(name)?;

      // Only compiles that went through are kept: a failed one may be waiting for an image to be fixed.
      if let Some(kept) = self.tileset_cache.borrow().get(name)
         && let Ok(tileset) = &kept.result
         && kept.key == tileset_key(&document, tileset)
      {
         return kept.result.clone();
      }

      let imported = document.images().imported();
      let result =
         tileset_compiler::compile_with(name, document.path(), &document.data(), &imported).map(Rc::new);

      match &result {
         Ok(tileset) => {
            let kept = Kept {
               key: tileset_key(&document, tileset),
               result: result.clone(),
            };
            self.tileset_cache.borrow_mut().insert(name.to_string(), kept);
         }
         Err(_) => {
            self.tileset_cache.borrow_mut().remove(name);
         }
      }

      result
   }

   /// A map, compiled against the tilesets it draws from.
   pub fn compiled_map(&self, name: &str) -> Compiled<CompiledMap> {
      let source = self.map(name)?;
      let mut tilesets = IndexMap::new();
      let mut key = format!("{}|{}", source.revision(), self.file.revision());

      for used in self.tilesets_of(&source.data()) {
         let tileset = self.compiled_tileset(&used)?;
         key += &format!("|{used}:{}", tileset_key(&self.tileset(&used)?, &tileset));
         tilesets.insert(used, tileset);
      }

      if let Some(kept) = self.map_cache.borrow().get(name).filter(|kept| kept.key == key) {
         return kept.result.clone();
      }

      let rules = map_compiler::rules_of(&self.file.data());
      let result = rules
         .and_then(|rules| {
            map_compiler::compile(
               name,
               &self.with_level_values(name, &source.data()),
               &tilesets,
               &rules,
            )
         })
         .map(Rc::new);
      let mut cache = self.map_cache.borrow_mut();
      cache.shift_remove(name);
      cache.insert(
         name.to_string(),
         Kept {
            key,
            result: result.clone(),
         },
      );

      if cache.len() > MAP_CACHE_SIZE {
         cache.shift_remove_index(0);
      }

      result
   }

   /// A map without cells whose dictionary is every metatile of a tileset, for pickers. A fixed tileset's metatiles
   /// may draw tiles other tilesets place, so it is compiled with the tilesets the edited map loads.
   pub fn compiled_preview(&self, name: &str, context: &[String]) -> Compiled<CompiledMap> {
      let wanted = self.compiled_tileset(name)?;
      let mut loaded = IndexMap::from([(name.to_string(), wanted.clone())]);

      if wanted.place.is_some() {
         let others = map_dictionary::distinct(context.iter().cloned().chain([name.to_string()]));
         let compiled = others
            .into_iter()
            .filter_map(|t| Some((t.clone(), self.compiled_tileset(&t).ok()?)));
         loaded = compiled.filter(|(_, tileset)| tileset.place.is_some()).collect();
      }

      let preview = Json::object([
         ("schema", MAP_SCHEMA.into()),
         ("tilesets", Json::array(loaded.keys().cloned())),
         (
            "metatiles",
            Json::array(wanted.metatiles.keys().map(|m| format!("{name}/{m}"))),
         ),
      ]);

      let rules = map_compiler::rules_of(&self.file.data())?;
      map_compiler::compile(&format!("{name} preview"), &preview, &loaded, &rules).map(Rc::new)
   }

   /// What a tileset's pictures depend on: it changes whenever they may have to be drawn again.
   pub fn tileset_key(&self, name: &str) -> String {
      match (self.tileset(name), self.compiled_tileset(name)) {
         (Ok(document), Ok(tileset)) => format!("{name}:{}", tileset_key(&document, &tileset)),
         _ => format!("{name}: broken"),
      }
   }
}

/// What a tileset's compile depends on: its revision and its images' file times.
fn tileset_key(document: &DocumentRef, compiled: &Tileset) -> String {
   let time = |path: &PathBuf| -> Option<u128> {
      let modified = path.metadata().and_then(|found| found.modified()).ok()?;
      Some(modified.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_nanos())
   };
   format!(
      "{}:{:?}",
      document.revision(),
      compiled.files.iter().map(time).collect::<Vec<_>>()
   )
}

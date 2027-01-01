//! Compiling an open world: the documents as they are now, over the files.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use indexmap::IndexMap;

use super::format::{MAP_SCHEMA, TILESET_SCHEMA};
use super::world::{Compiled, Kept, World};
use super::{map_cells, script_names};
use crate::compilers::script_names::ScriptNames;
use crate::compilers::world::{self, CompiledWorld, Scope, Snapshot, Sources};
use crate::engine;
use crate::error::Outcome;
use crate::json::{self, Json};
use crate::map_contents;

/// The compiles of a world, with what they read.
#[derive(Default)]
pub(super) struct WorldCompiles {
   sources: Sources,
   /// The last compile of each list of maps (none: the whole world).
   results: RefCell<HashMap<Option<Vec<String>>, Kept<CompiledWorld>>>,
   /// The last look at the encounters of each map (none: of every map).
   encounters: RefCell<HashMap<Option<String>, Kept<()>>>,
   /// The last look at the maps' events and objects.
   events: RefCell<Option<Kept<()>>>,
   /// What the events' compile reads of each open map as a number, with the revision it was made of.
   event_marks: RefCell<HashMap<PathBuf, (u64, u64)>>,
   /// The scripts' names, with the files they were read from.
   pub(super) script_names: RefCell<Option<(ReadFiles, Outcome<ScriptNames>)>>,
}

/// Files with the times they were changed.
pub(super) type ReadFiles = Vec<(PathBuf, Option<SystemTime>)>;

impl World {
   /// Compiles the whole world, once per change of its documents.
   pub fn compile(&self) -> Compiled<CompiledWorld> {
      self.compile_scope(None)
   }

   /// Compiles some maps, and checks what the rest of the world says about them.
   pub fn compile_maps(&self, maps: &[String]) -> Compiled<CompiledWorld> {
      self.compile_scope(Some(maps))
   }

   fn compile_scope(&self, maps: Option<&[String]>) -> Compiled<CompiledWorld> {
      let key = self.revisions();
      let scope = maps.map(<[String]>::to_vec);

      if let Some(kept) = self
         .compiles
         .results
         .borrow()
         .get(&scope)
         .filter(|kept| kept.key == key)
      {
         return kept.result.clone();
      }

      self.start_missing();
      let sources = self.current_sources();
      let wanted = Scope { maps, scripts: None };

      // What the pages compiled already is not compiled again.
      sources.forget_compiled();

      for name in maps.unwrap_or_default() {
         if let Ok(map) = self.map(name) {
            for used in self.tilesets_of(&map.data()) {
               sources.offer_tileset(&used, self.compiled_tileset(&used));
            }
         }
      }

      let result = world::compile(self.file.path(), sources, wanted).map(Rc::new);
      let kept = Kept {
         key: self.revisions(),
         result: result.clone(),
      };
      self.compiles.results.borrow_mut().insert(scope, kept);
      result
   }

   /// Compiles everything; nothing is wrong when it goes through.
   pub fn validate(&self) -> Outcome<()> {
      self.compile().map(|_| ())
   }

   /// Compiles the maps' events and objects only; again only after a change of what they are read from.
   pub fn check_events(&self, scripts: Option<&Path>) -> Outcome<()> {
      let names = script_names::of(self);
      let key = self.event_key(scripts);
      let mut kept = self.compiles.events.borrow_mut();

      if let Some(kept) = kept.as_ref().filter(|kept| kept.key == key) {
         return kept.result.clone().map(|_| ());
      }

      // The scripts were compiled for their names.
      let known = script_names::manifest(self).zip(names.ok());
      let result = world::check_events(self.file.path(), self.current_sources(), scripts, known);
      *kept = Some(Kept {
         key,
         result: result.clone().map(Rc::new),
      });
      result
   }

   /// What the maps' events are read from: the world, the scripts, and each map's events with the ground under them.
   /// Painting other cells does not change it.
   fn event_key(&self, scripts: Option<&Path>) -> String {
      let files = self
         .compiles
         .script_names
         .borrow()
         .as_ref()
         .map(|(files, _)| files.clone());
      let mut key = vec![format!("{}|{scripts:?}|{files:?}", self.file.revision())];

      for name in self.map_names() {
         let Some(path) = self.file_of("maps", &name) else {
            continue;
         };
         key.push(match self.open_document(&path) {
            Some(map) => {
               let revision = map.revision();
               let mut marks = self.compiles.event_marks.borrow_mut();
               let mark = marks.entry(path).or_default();

               if mark.0 != revision || mark.1 == 0 {
                  *mark = (revision, event_mark(&map.data()));
               }

               format!("{name}:{}", mark.1)
            }
            None => {
               let time = path.metadata().and_then(|found| found.modified()).ok();
               format!("{name}:{time:?}")
            }
         });
      }

      key.join("|")
   }

   /// Compiles the encounter tables of every map, or of one, and nothing else; again only after a change of what they
   /// are read from.
   pub fn check_encounters(&self, map: Option<&str>) -> Outcome<()> {
      let heads: IndexMap<String, Option<String>> = self
         .map_names()
         .into_iter()
         .map(|name| (name.clone(), self.map_head(&name).encounters))
         .collect();
      let key = self.encounter_key(&heads);
      let scope = map.map(str::to_string);
      let mut kept = self.compiles.encounters.borrow_mut();

      if let Some(kept) = kept.get(&scope).filter(|kept| kept.key == key) {
         return kept.result.clone().map(|_| ());
      }

      let maps = heads.into_iter().map(|(name, file)| {
         let map = match file {
            Some(file) => Json::object([("encounters", file.into())]),
            None => Json::object([]),
         };
         (name, map)
      });
      let sources = self.current_sources();
      let result = world::check_encounters(self.file.path(), sources, &maps.collect(), map);
      kept.insert(
         scope,
         Kept {
            key,
            result: result.clone().map(Rc::new),
         },
      );
      result
   }

   /// What the encounters are read from: the maps' files of them, the open documents besides maps and tilesets, and
   /// the files' times.
   fn encounter_key(&self, heads: &IndexMap<String, Option<String>>) -> String {
      let open = self.documents();
      let documents = open
         .iter()
         .filter(|document| ![MAP_SCHEMA, TILESET_SCHEMA].contains(&document.schema()));
      let mut key: Vec<String> = documents
         .map(|document| format!("{}:{}", document.path().display(), document.revision()))
         .collect();
      let mut files: Vec<PathBuf> = Vec::new();

      for (name, file) in heads {
         key.push(format!("{name}:{file:?}"));
         let folder = self.file_of("maps", name);
         let folder = folder.as_deref().and_then(Path::parent);
         files.extend(folder.zip(file.as_ref()).map(|(folder, file)| folder.join(file)));
      }

      files.extend(self.file.data().text("battle").map(|battle| self.resolve(battle)));

      for file in files {
         let time = file.metadata().and_then(|found| found.modified()).ok();
         key.push(format!("{}:{time:?}", file.display()));
      }

      key.join("|")
   }

   /// Reads manifests as this world's compile does: the open documents, then the files.
   pub fn current_sources(&self) -> &Sources {
      let documents = self.documents();
      let sources = &self.compiles.sources;
      sources.keep_open(|path| documents.iter().any(|document| document.path() == path));

      for document in &documents {
         sources.offer(document.path(), document.revision(), &document.data());
         sources.offer_images(document.path(), document.images().imported());
      }

      sources
   }

   /// The documents as they are now, to compile the world in a thread of its own: [`Snapshot::validate`].
   pub fn snapshot(&self) -> Snapshot {
      self.start_missing();
      let mut snapshot = Snapshot {
         world: self.file.path().to_path_buf(),
         engine: engine::root().ok(),
         ..Snapshot::default()
      };

      // The other documents are what their files hold.
      for document in self.documents().iter().filter(|document| document.is_dirty()) {
         let path = document.path().to_path_buf();
         snapshot.manifests.insert(path.clone(), document.data().clone());
         snapshot.images.insert(path, document.images().imported());
      }

      snapshot
   }

   /// Opens the listed files that were never written: they compile as empty.
   fn start_missing(&self) {
      let missing = |kind: &str| -> Vec<String> {
         let world = self.file.data();
         let listed = world.get(kind).and_then(Json::as_object);
         let is_missing = |path: &Json| path.as_text().is_some_and(|path| !self.resolve(path).exists());
         listed
            .into_iter()
            .flatten()
            .filter(|(_, path)| is_missing(path))
            .map(|(name, _)| name.clone())
            .collect()
      };

      // A file that cannot be started is reported by the compile.
      for name in missing("tilesets") {
         let _ = self.tileset(&name);
      }

      for name in missing("maps") {
         let _ = self.map(&name);
      }
   }

   /// The revisions of the open documents: it changes with every edit of the world.
   pub fn revisions(&self) -> String {
      let documents = self.documents();
      let revision = |document: &crate::documents::DocumentRef| {
         format!("{}:{}", document.path().display(), document.revision())
      };
      documents.iter().map(revision).collect::<Vec<_>>().join("|")
   }
}

/// What the events' compile reads of a map, as one number: the events and objects, where its chunks are, and which
/// of the cells they are on are painted.
fn event_mark(map: &Json) -> u64 {
   const KEYS: [&str; 6] = [
      "events",
      "objects",
      "area",
      "object_view",
      "stacked_objects",
      "unpainted_events",
   ];
   let mut hasher = DefaultHasher::new();

   for key in KEYS {
      map.get(key).map(json::repr).hash(&mut hasher);
   }

   for chunk in map_cells::chunks(map) {
      let at = map_cells::position(chunk).map(|at| (at.x, at.y));
      at.hash(&mut hasher);
   }

   let events = map.get("events").and_then(Json::as_object);
   let events = events
      .into_iter()
      .flatten()
      .filter_map(|(_, listed)| listed.as_array());

   for entry in events.flatten().chain(map.entries("objects")) {
      let cell = map_contents::events::cell_of(entry);
      let is_painted = cell.is_some_and(|cell| map_cells::is_painted(map, cell));
      is_painted.hash(&mut hasher);
   }

   hasher.finish()
}

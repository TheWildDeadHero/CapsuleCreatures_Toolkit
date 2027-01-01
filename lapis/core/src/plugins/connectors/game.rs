//! A game as connectors see it: where its blocks are, and the numbers its records have in the compiled data.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::{IndexMap, IndexSet};

use super::attach::{AttachPoint, CELL, POINTS};
use super::targets::CELL_BLOCKS_KEY;
use crate::compilers::battle::manifest::{self as battle_manifest, merge};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::manifests::reference_key;
use crate::documents::{DocumentRef, Stamp};
use crate::error::{Outcome, StudioError, system_reason};
use crate::json::{self, Json, plain, repr_text};
use crate::plugins::project;
use crate::refuse;
use crate::worlds::game_file::PROJECT_SCHEMA;

/// The key of a record's blocks.
pub const BLOCKS_KEY: &str = "ext";

/// The number of the first item: 0 is "no item".
const FIRST_ITEM: i64 = 1;

/// A block's plugins and data on one record.
pub struct Blocks {
   /// The attach point.
   pub point: &'static AttachPoint,
   /// The record's name.
   pub name: String,
   /// Where it is, for messages.
   pub place: String,
   /// Its number in the compiled data.
   pub number: Option<i64>,
   /// The blocks by plugin.
   pub blocks: Json,
}

/// What a connector needs of a map.
#[derive(Debug, Default)]
pub struct MapParts {
   blocks: Json,
   /// The background's number, and its blocks.
   layers: Vec<(Json, usize, Json)>,
   cells: Json,
   /// Where the map has chunks.
   chunks: Vec<(i64, i64)>,
}

impl MapParts {
   fn of(map: &Json) -> Self {
      let blocks = |own: &Json, key: &str| own.get(key).cloned().unwrap_or(Json::Null);
      let layers = map.entries("layers").iter().enumerate();
      let layers = layers.filter(|(_, layer)| layer.as_object().is_some());
      let chunks = map.entries("chunks").iter();
      Self {
         blocks: blocks(map, BLOCKS_KEY),
         layers: layers
            .map(|(at, layer)| {
               let number = layer.get("bg").cloned();
               let number = number.unwrap_or_else(|| i64::try_from(at).unwrap_or_default().into());
               (number, at, blocks(layer, BLOCKS_KEY))
            })
            .collect(),
         cells: blocks(map, CELL_BLOCKS_KEY),
         chunks: chunks
            .filter_map(|chunk| match chunk.entries("at") {
               [x, y] => Some((x.as_integer()?, y.as_integer()?)),
               _ => None,
            })
            .collect(),
      }
   }
}

/// What tells whether a file or an open document is as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
   /// A file.
   File(Option<Stamp>),
   /// An open document's revision.
   Open(u64),
}

/// The maps' parts read before, so that a large world is not read again for every change.
#[derive(Default)]
pub struct MapCache {
   maps: RefCell<HashMap<PathBuf, (State, Rc<MapParts>)>>,
}

/// A game's manifests with the changes of its open documents.
pub struct Game<'a> {
   project_path: PathBuf,
   folder: PathBuf,
   open: HashMap<PathBuf, DocumentRef>,
   cache: &'a MapCache,
   project: Rc<Json>,
   files: RefCell<HashMap<PathBuf, Rc<Json>>>,
   read_files: RefCell<IndexSet<PathBuf>>,
   battle: OnceCell<Option<Rc<Json>>>,
   numbers: RefCell<HashMap<String, Rc<IndexMap<String, i64>>>>,
}

fn read_file(path: &Path) -> Outcome<Json> {
   let shown = path.display();
   let text = std::fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{shown}: cannot read ({})", system_reason(&e))))?;
   json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: invalid JSON ({e})")))
}

impl<'a> Game<'a> {
   /// Reads a game's project manifest. The data of open documents counts instead of their files.
   pub fn open(project_path: &Path, open: &[DocumentRef], cache: &'a MapCache) -> Outcome<Self> {
      let project_path = resolved(project_path);
      let open = open.iter().map(|own| (resolved(own.path()), Rc::clone(own)));
      let mut game = Self {
         folder: project::game_folder(&project_path),
         open: open.collect(),
         cache,
         project: Rc::new(Json::Null),
         files: RefCell::default(),
         read_files: RefCell::default(),
         battle: OnceCell::new(),
         numbers: RefCell::default(),
         project_path,
      };
      game.project = game.read(&game.project_path.clone())?;

      if game.project.text("schema") != Some(PROJECT_SCHEMA) {
         refuse!("{}: schema must be {PROJECT_SCHEMA}", game.project_path.display());
      }

      Ok(game)
   }

   /// The project manifest's file.
   pub fn project_path(&self) -> &Path {
      &self.project_path
   }

   /// The project manifest.
   pub fn project(&self) -> &Json {
      &self.project
   }

   /// The files read so far.
   pub fn read_files(&self) -> Vec<PathBuf> {
      self.read_files.borrow().iter().cloned().collect()
   }

   /// A manifest, with the changes of its open document.
   pub fn read(&self, path: &Path) -> Outcome<Rc<Json>> {
      if let Some(known) = self.files.borrow().get(path) {
         return Ok(Rc::clone(known));
      }

      let data = match self.open.get(path) {
         Some(document) => document.data().clone(),
         None => {
            self.read_files.borrow_mut().insert(path.to_path_buf());
            read_file(path)?
         }
      };
      let data = Rc::new(data);
      self
         .files
         .borrow_mut()
         .insert(path.to_path_buf(), Rc::clone(&data));
      Ok(data)
   }

   fn state_of(&self, path: &Path) -> State {
      match self.open.get(path) {
         Some(document) => State::Open(document.revision()),
         None => State::File(Stamp::of(path)),
      }
   }

   /// What connectors need of a map; it is read again only when it changed.
   fn map_parts(&self, path: &Path) -> Outcome<Rc<MapParts>> {
      let state = self.state_of(path);
      let is_file = matches!(state, State::File(Some(_)));

      if is_file {
         self.read_files.borrow_mut().insert(path.to_path_buf());
      }

      if let Some((known, parts)) = self.cache.maps.borrow().get(path)
         && *known == state
         && !matches!(state, State::File(None))
      {
         return Ok(Rc::clone(parts));
      }

      let parts = Rc::new(match self.open.get(path) {
         Some(document) => MapParts::of(&document.data()),
         None => MapParts::of(&read_file(path)?),
      });
      self
         .cache
         .maps
         .borrow_mut()
         .insert(path.to_path_buf(), (state, Rc::clone(&parts)));
      Ok(parts)
   }

   /// The file the project manifest names under a key.
   pub fn path_of(&self, key: &str) -> Option<PathBuf> {
      let relative = self.project.text(key).filter(|path| !path.is_empty())?;
      Some(resolved(&self.folder.join(relative)))
   }

   /// The world's maps with their files, in its order.
   pub fn maps(&self) -> Outcome<Vec<(String, PathBuf)>> {
      let Some(path) = self.path_of("maps") else {
         return Ok(Vec::new());
      };
      let world = self.read(&path)?;
      let folder = path.parent().unwrap_or(Path::new(""));
      let mut maps = Vec::new();

      for (name, file) in world.get("maps").and_then(Json::as_object).into_iter().flatten() {
         let Some(file) = file.as_text() else {
            refuse!("{}: map {} names no file", path.display(), repr_text(name));
         };
         maps.push((name.clone(), resolved(&folder.join(file))));
      }

      Ok(maps)
   }

   /// The battle data with its structure; nothing when the game has none.
   pub fn battle(&self) -> Outcome<Option<Rc<Json>>> {
      if let Some(battle) = self.battle.get() {
         return Ok(battle.clone());
      }

      let battle = match self.path_of("battle") {
         None => None,
         Some(path) => {
            let open: Vec<_> = self.open.iter().map(|(path, own)| (path, own.data())).collect();
            let sources = open
               .iter()
               .map(|(path, data)| ((*path).clone(), &**data))
               .collect();
            let parts = battle_manifest::read_parts(&path, &sources)
               .map_err(|e| StudioError::new(format!("{}: {e}", path.display())))?;
            let mut read = self.read_files.borrow_mut();
            read.insert(path);
            read.insert(parts.structure_path);
            Some(Rc::new(merge(parts.battle, parts.structure)))
         }
      };
      Ok(self.battle.get_or_init(|| battle).clone())
   }

   /// Every block at an attach point, in the manifests' order.
   pub fn blocks(&self) -> Outcome<Vec<Blocks>> {
      let mut found = Vec::new();
      let mut add = |point: &str, name: String, place: String, number: Option<i64>, blocks: Option<&Json>| {
         let point = POINTS.iter().find(|own| own.name == point);

         if let (Some(point), Some(blocks)) = (point, blocks.filter(|own| !own.is_null())) {
            found.push(Blocks {
               point,
               name,
               place,
               number,
               blocks: blocks.clone(),
            });
         }
      };
      let shown = |path: &Path| path.display().to_string();
      add(
         "project",
         "project".to_string(),
         shown(&self.project_path),
         None,
         self.project.get(BLOCKS_KEY),
      );

      if let Some(path) = self.path_of("maps") {
         let world = self.read(&path)?;
         add(
            "world",
            "world".to_string(),
            shown(&path),
            None,
            world.get(BLOCKS_KEY),
         );

         for (number, (name, file)) in (0..).zip(self.maps()?) {
            let parts = self.map_parts(&file)?;
            let file = shown(&file);
            add(
               "map",
               name.clone(),
               file.clone(),
               Some(number),
               Some(&parts.blocks),
            );

            for (background, at, blocks) in &parts.layers {
               let layer = format!("{name}/{}", plain(background));
               add(
                  "layer",
                  layer,
                  format!("{file}: layers[{at}]"),
                  None,
                  Some(blocks),
               );
            }

            let place = format!("{file}: {CELL_BLOCKS_KEY}");
            add(CELL, name, place, Some(number), Some(&parts.cells));
         }
      }

      let own_name = |entry: &Json, key: &str| entry.get(key).map_or("None".to_string(), plain);

      if let (Some(battle), Some(path)) = (self.battle()?, self.path_of("battle")) {
         let file = shown(&path);
         add(
            "battle",
            "battle".to_string(),
            file.clone(),
            None,
            battle.get(BLOCKS_KEY),
         );

         for (point, list) in POINTS.iter().filter_map(|own| Some((own.name, own.battle_list?))) {
            for (at, entry) in (0..).zip(battle.entries(list)) {
               let place = format!("{file}: {list}[{at}]");
               let number = first_number(point) + at;
               add(
                  point,
                  own_name(entry, "name"),
                  place,
                  Some(number),
                  entry.get(BLOCKS_KEY),
               );
            }
         }
      }

      if let Some(path) = self.path_of("assets") {
         for (at, entry) in self.read(&path)?.entries("assets").iter().enumerate() {
            let place = format!("{}: assets[{at}]", shown(&path));
            let number = reference_key(entry.get("key"), "asset").ok().map(i64::from);
            add(
               "asset",
               own_name(entry, "key"),
               place,
               number,
               entry.get(BLOCKS_KEY),
            );
         }
      }

      if let Some(path) = self.path_of("bestiary") {
         let bestiary = self.read(&path)?;
         add(
            "bestiary",
            "bestiary".to_string(),
            shown(&path),
            None,
            bestiary.get(BLOCKS_KEY),
         );

         for (at, area) in bestiary.entries("areas").iter().enumerate() {
            let place = format!("{}: areas[{at}]", shown(&path));
            add("area", own_name(area, "name"), place, None, area.get(BLOCKS_KEY));
         }
      }

      Ok(found)
   }

   /// The records of a kind with their numbers.
   pub fn numbers(&self, kind: &str) -> Outcome<Rc<IndexMap<String, i64>>> {
      if let Some(known) = self.numbers.borrow().get(kind) {
         return Ok(Rc::clone(known));
      }

      let list = POINTS
         .iter()
         .find(|own| own.name == kind)
         .and_then(|own| own.battle_list);
      let numbers: IndexMap<String, i64> = match (kind, list) {
         ("map", _) => match self.path_of("maps") {
            None => IndexMap::new(),
            Some(path) => {
               let world = self.read(&path)?;
               let maps = world.get("maps").and_then(Json::as_object);
               maps
                  .into_iter()
                  .flat_map(json::JsonObject::keys)
                  .cloned()
                  .zip(0..)
                  .collect()
            }
         },
         (_, Some(list)) => {
            let battle = self.battle()?;
            let entries = battle.as_ref().map_or(&[][..], |battle| battle.entries(list));
            let named = entries.iter().zip(first_number(kind)..);
            named
               .filter_map(|(entry, number)| Some((entry.text("name")?.to_string(), number)))
               .collect()
         }
         _ => IndexMap::new(),
      };
      let numbers = Rc::new(numbers);
      self
         .numbers
         .borrow_mut()
         .insert(kind.to_string(), Rc::clone(&numbers));
      Ok(numbers)
   }

   /// The number a reference means.
   pub fn resolve(&self, kind: &str, name: &str, at: &str) -> Outcome<i64> {
      if kind == "asset" {
         return reference_key(Some(&name.into()), at).map(i64::from);
      }

      match self.numbers(kind)?.get(name) {
         Some(number) => Ok(*number),
         None => refuse!("{at}: there is no {kind} {}", repr_text(name)),
      }
   }

   /// Where a map has chunks; nothing when there is no such map.
   pub fn map_chunks(&self, name: &str) -> Outcome<Option<Rc<MapParts>>> {
      let file = self.maps()?.into_iter().find(|(own, _)| own == name);
      file.map(|(_, path)| self.map_parts(&path)).transpose()
   }
}

impl MapParts {
   /// Whether a chunk is there.
   pub fn has_chunk(&self, at: (i64, i64)) -> bool {
      self.chunks.contains(&at)
   }

   /// The layers: the background's number, and the place in the map's list.
   pub fn layers(&self) -> impl Iterator<Item = (&Json, usize)> {
      self.layers.iter().map(|(number, at, _)| (number, *at))
   }
}

impl Game<'_> {
   /// What connectors need of a map's file.
   pub fn map_file(&self, path: &Path) -> Outcome<Rc<MapParts>> {
      self.map_parts(path)
   }
}

/// The number of the first record of a kind.
fn first_number(kind: &str) -> i64 {
   if kind == "item" { FIRST_ITEM } else { 0 }
}

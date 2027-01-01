//! The connectors of a game's plugins, loaded once and checked once per change.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::attach::point;
use super::checks::{Checked, Connector, Problem, Record, check};
use super::declared::{self, Declared};
use super::game::{Game, MapCache};
use super::schema::Field;
use crate::compilers::manifest_paths::resolved;
use crate::documents::{DocumentRef, Stamp};
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::plugins::manifest::{ConnectorInfo, MANIFEST_FILE};
use crate::plugins::{project, purity, python};
use crate::refuse;
use crate::worlds::Severity;

/// Kinds whose numbers a connector's checks can ask for.
const NUMBERED_KINDS: [&str; 6] = ["species", "move", "item", "party", "presenter", "map"];

/// The list of plugins the connectors were loaded for, with their manifests' states.
type LoadKey = (Json, Vec<Option<Stamp>>);

/// The connectors, or why they could not be loaded, with what they were loaded for.
type Loaded = (LoadKey, Outcome<Vec<Rc<Connector>>>);

/// The open documents' revisions and the read files' states of a check.
type CheckKey = (Vec<(PathBuf, u64)>, Vec<(PathBuf, Option<Stamp>)>);

/// A game's connectors with what was read and checked last.
pub struct GameConnectors {
   project: PathBuf,
   maps: MapCache,
   loaded: RefCell<Option<Loaded>>,
   checked: RefCell<Option<(CheckKey, Rc<Checked>)>>,
   /// Counts the loads, so that forms are made anew.
   loads: Cell<u64>,
}

thread_local! {
   static GAMES: RefCell<HashMap<PathBuf, Rc<GameConnectors>>> = RefCell::default();
}

/// Reads one connector's declarations without Python.
fn read_natively(folder: &Path) -> Outcome<Option<Connector>> {
   let Some(info) = ConnectorInfo::read(folder)? else {
      return Ok(None);
   };
   let id = &info.id;
   purity::check_connector(&info)?;
   let Some(Declared {
      points,
      resolves,
      validates,
   }) = declared::read(id, &info.folder, &info.module)?
   else {
      let why = match python::check() {
         Err(problem) => problem.to_string(),
         Ok(()) => "the Python editor did not answer".to_string(),
      };
      refuse!("plugin {id}: its connector is more than a list of fields: {why}");
   };
   let mut fields = indexmap::IndexMap::new();

   for (point, described) in &points {
      fields.insert(point.clone(), Field::read(described)?);
   }

   Ok(Some(Connector {
      id: id.clone(),
      title: info.title.clone(),
      folder: info.folder.clone(),
      points: fields,
      has_hooks: resolves + validates > 0,
      files: vec![info.folder.join(MANIFEST_FILE)],
   }))
}

/// Reads every connector without Python, by id.
pub fn load_natively(folders: &[PathBuf]) -> Outcome<Vec<Rc<Connector>>> {
   let mut found: Vec<Rc<Connector>> = Vec::new();

   for folder in folders {
      let Some(connector) = read_natively(folder)? else {
         continue;
      };

      if let Some(first) = found.iter().find(|own| own.id == connector.id) {
         refuse!(
            "two plugins are {}: {} and {}",
            connector.id,
            first.folder.display(),
            folder.display()
         );
      }

      found.push(Rc::new(connector));
   }

   found.sort_by(|first, second| first.id.cmp(&second.id));
   Ok(found)
}

/// A connector as the Python side describes it.
fn described(own: &Json) -> Outcome<Rc<Connector>> {
   let text = |key: &str| own.text(key).unwrap_or_default().to_string();
   let mut points = indexmap::IndexMap::new();

   for (name, field) in own.get("points").and_then(Json::as_object).into_iter().flatten() {
      if let Some(point) = point(name) {
         points.insert(point.name.to_string(), Field::read(field)?);
      }
   }

   let hooks = own.integer("resolves").unwrap_or(0) + own.integer("validates").unwrap_or(0);
   let files = own.entries("files").iter().filter_map(Json::as_text);
   Ok(Rc::new(Connector {
      id: text("id"),
      title: text("title"),
      folder: PathBuf::from(text("folder")),
      points,
      has_hooks: hooks > 0,
      files: files.map(PathBuf::from).collect(),
   }))
}

/// The unsaved data of some documents by their files, for the Python side.
pub fn sources_of<'a>(documents: impl IntoIterator<Item = &'a DocumentRef>) -> Json {
   let changed = documents
      .into_iter()
      .filter(|own| own.is_dirty() || own.is_in_step());
   let data = changed.map(|own| (resolved(own.path()).display().to_string(), own.data().clone()));
   Json::Object(data.collect())
}

/// Runs a connector's own checks in Python.
fn run_hooks(connector: &Connector, game: &Game<'_>, records: &[Record]) -> Outcome<Vec<Problem>> {
   let mut numbers = Json::object([("asset", Json::object([]))]);

   for kind in NUMBERED_KINDS {
      let own = game.numbers(kind)?;
      let own = own.iter().map(|(name, number)| (name.clone(), (*number).into()));
      numbers.set(kind, Json::Object(own.collect()));
   }

   let records = records.iter().map(|own| {
      Json::Array(vec![
         own.point.as_str().into(),
         own.name.as_str().into(),
         own.place.as_str().into(),
         own.block.clone(),
         own.number.map_or(Json::Null, Json::from),
         own.values.clone(),
      ])
   });
   let project = game.project_path().display().to_string();
   let sources = Json::Object([(project.clone(), game.project().clone())].into_iter().collect());
   let question = Json::object([
      ("project", project.into()),
      ("plugin", connector.id.as_str().into()),
      ("records", Json::Array(records.collect())),
      ("numbers", numbers),
      ("sources", sources),
   ]);
   let answer = match python::ask("hooks", question) {
      Ok(answer) => answer,
      Err(python::Failure::Missing(problem)) => {
         return Ok(vec![Problem {
            severity: Severity::Warning,
            plugin: connector.id.clone(),
            message: format!("the connector's own checks did not run: {problem}"),
            record: None,
         }]);
      }
      Err(failure) => return Err(failure.problem()),
   };
   let found = answer.as_array().into_iter().flatten().map(|own| {
      let text = |at: usize| {
         own.as_array()
            .and_then(|own| own.get(at)?.as_text())
            .unwrap_or_default()
      };
      Problem {
         severity: match text(0) {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            _ => Severity::Info,
         },
         plugin: connector.id.clone(),
         message: text(1).to_string(),
         record: (!text(2).is_empty()).then(|| (text(2).to_string(), text(3).to_string())),
      }
   });
   Ok(found.collect())
}

impl GameConnectors {
   /// A game's connectors; they are loaded when they are needed.
   pub fn of(project: &Path) -> Rc<Self> {
      let project = resolved(project);
      let make = || {
         Rc::new(Self {
            project: project.clone(),
            maps: MapCache::default(),
            loaded: RefCell::default(),
            checked: RefCell::default(),
            loads: Cell::new(0),
         })
      };
      GAMES.with_borrow_mut(|games| Rc::clone(games.entry(project.clone()).or_insert_with(make)))
   }

   /// The game with its open documents.
   pub fn game(&self, open: &[DocumentRef]) -> Outcome<Game<'_>> {
      Game::open(&self.project, open, &self.maps)
   }

   /// Counts how often the connectors were loaded.
   pub fn loads(&self) -> u64 {
      self.loads.get()
   }

   /// The connectors by id. A changed list of plugins, or a changed plugin.json, loads them again.
   pub fn list(&self, game: &Game<'_>) -> Outcome<Vec<Rc<Connector>>> {
      let folders = project::plugin_folders(&self.project, game.project())?;
      let listed = game
         .project()
         .get(project::PLUGINS_KEY)
         .cloned()
         .unwrap_or(Json::Null);
      let states = folders
         .iter()
         .map(|folder| Stamp::of(&folder.join(MANIFEST_FILE)));
      let key: LoadKey = (listed, states.collect());

      if let Some((known, found)) = &*self.loaded.borrow()
         && *known == key
      {
         return found.clone();
      }

      let found = self.load(game, &folders);
      self.loads.set(self.loads.get() + 1);
      self.checked.replace(None);
      self.loaded.replace(Some((key, found.clone())));
      found
   }

   fn load(&self, game: &Game<'_>, folders: &[PathBuf]) -> Outcome<Vec<Rc<Connector>>> {
      if folders.is_empty() {
         return Ok(Vec::new());
      }

      let project = self.project.display().to_string();
      let sources = Json::Object([(project.clone(), game.project().clone())].into_iter().collect());
      let question = Json::object([("project", project.into()), ("sources", sources)]);

      match python::ask("connectors", question) {
         Ok(connectors) => connectors
            .as_array()
            .into_iter()
            .flatten()
            .map(described)
            .collect(),
         Err(python::Failure::Missing(_)) => load_natively(folders),
         Err(failure) => Err(failure.problem()),
      }
   }

   fn check_key(&self, open: &[DocumentRef]) -> CheckKey {
      let documents = open.iter().map(|own| (own.path().to_path_buf(), own.revision()));
      let checked = self.checked.borrow();
      let read = checked.iter().flat_map(|(_, checked)| checked.read.iter());
      let files = read.map(|path| (path.clone(), Stamp::of(path)));
      (documents.collect(), files.collect())
   }

   /// The build's checks with the open documents' changes, once until something changes.
   pub fn check(&self, open: &[DocumentRef]) -> Outcome<Rc<Checked>> {
      let key = self.check_key(open);

      if let Some((known, checked)) = &*self.checked.borrow()
         && *known == key
      {
         return Ok(Rc::clone(checked));
      }

      let game = self.game(open)?;
      let connectors = self.list(&game)?;
      let checked = Rc::new(check(&game, &connectors, &run_hooks)?);
      self.checked.replace(Some((key, Rc::clone(&checked))));
      let key = self.check_key(open);
      self.checked.replace(Some((key, Rc::clone(&checked))));
      Ok(checked)
   }

   /// One connector.
   pub fn connector(&self, game: &Game<'_>, plugin: &str) -> Outcome<Rc<Connector>> {
      let connectors = self.list(game)?;

      match connectors.iter().find(|own| own.id == plugin) {
         Some(found) => Ok(Rc::clone(found)),
         None => {
            let known: Vec<&str> = connectors.iter().map(|own| own.id.as_str()).collect();
            let known = if known.is_empty() {
               "none".to_string()
            } else {
               known.join(", ")
            };
            Err(StudioError::new(format!(
               "the game has no plugin {} with a connector (it has: {known})",
               crate::json::repr_text(plugin)
            )))
         }
      }
   }
}

/// Forgets every game's connectors: plugins changed.
pub fn forget() {
   GAMES.with_borrow_mut(HashMap::clear);
}

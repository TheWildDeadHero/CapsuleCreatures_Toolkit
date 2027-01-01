//! The open game, shared by its pages.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::settings::Settings;
use crate::compilers::manifest_paths::resolved;
use crate::documents::{Document, DocumentRef, Owner, Workspace};
use crate::error::{Outcome, StudioError};
use crate::json;
use crate::refuse;
use crate::worlds::World;
use crate::worlds::format::WORLD_SCHEMA;
use crate::worlds::game_file::PROJECT_SCHEMA;

/// The data files a game's project manifest names, in the order of the pages: the key, and what it is.
pub const GAME_FILES: [(&str, &str); 6] = [
   ("maps", "world (capsule.world/1)"),
   ("assets", "asset manifest (capsule.assets/1)"),
   ("scripts", "scripts manifest (capsule.scripts/1)"),
   ("battle", "battle data (capsule.battle/1)"),
   ("audio", "audio manifest (capsule.audio/1)"),
   ("bestiary", "bestiary (capsule.bestiary/1)"),
];

/// The project manifest's key of the world.
const WORLD_KEY: &str = "maps";

/// The project manifest's key of the bestiary.
const BESTIARY_KEY: &str = "bestiary";

/// The files of a game that a page opens: their key, the page's title and their schema.
const PAGE_FILES: [(&str, &str, &str); 6] = [
   (WORLD_KEY, "World", WORLD_SCHEMA),
   ("assets", "Assets", "capsule.assets/1"),
   ("scripts", "Scripts", "capsule.scripts/1"),
   ("battle", "Battle", "capsule.battle/1"),
   ("audio", "Audio", "capsule.audio/1"),
   ("bestiary", "Bestiary", "capsule.bestiary/1"),
];

/// The game being edited: its project manifest, its documents, its world, and what several pages follow. A world or
/// another data file can also be open without a game, and so can nothing: then each page makes or opens its own.
pub struct Game {
   file: PathBuf,
   workspace: Rc<Workspace>,
   /// Holds the project manifest in the workspace.
   owner: Rc<Owner>,
   project: Option<DocumentRef>,
   /// The one data file that was opened without its game: its key, as in [`GAME_FILES`].
   only: Option<&'static str>,
   world: RefCell<Option<Rc<World>>>,
   /// The map the map editor shows; the world's other tabs follow it.
   chosen_map: RefCell<Option<String>>,
   /// The tab of the World page to bring to the front.
   wanted_tab: RefCell<Option<String>>,
   /// What the Studio remembers between two runs.
   settings: Rc<Settings>,
   /// The page to bring to the front, and its tab.
   wanted_page: RefCell<Option<(String, String)>>,
   /// The files of the game that are not open, and why.
   problems: Vec<String>,
   /// What pages and map tools share, by its type.
   shared: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
}

/// The game as its pages keep it.
pub type GameRef = Rc<Game>;

/// Refuses a world that lists its maps or tilesets in a way nothing can read: its tabs would show an empty world.
fn check_world(world: &World) -> Outcome<()> {
   for key in ["maps", "tilesets"] {
      let data = world.file().data();

      if data.given(key).is_some_and(|files| files.as_object().is_none()) {
         refuse!("\"{key}\" must be an object of names and files");
      }
   }

   Ok(())
}

impl Game {
   /// No game: the pages start empty.
   pub fn without_files(settings: Rc<Settings>) -> GameRef {
      Rc::new(Self::empty(PathBuf::new(), settings))
   }

   fn empty(file: PathBuf, settings: Rc<Settings>) -> Self {
      Self {
         file,
         workspace: Rc::default(),
         owner: Rc::default(),
         project: None,
         only: None,
         world: RefCell::default(),
         chosen_map: RefCell::default(),
         wanted_tab: RefCell::default(),
         settings,
         wanted_page: RefCell::default(),
         problems: Vec::new(),
         shared: RefCell::default(),
      }
   }

   /// Opens a game (reference/project.json), a world (world.json) or another data file of a game.
   pub fn open(path: &Path) -> Outcome<GameRef> {
      Self::open_with(path, Rc::default())
   }

   /// Opens a game or one of its data files with the user's settings.
   pub fn open_with(path: &Path, settings: Rc<Settings>) -> Outcome<GameRef> {
      let file = path
         .canonicalize()
         .map_err(|e| StudioError::new(format!("{}: {e}", path.display())))?;
      let schema = json::load(&file)?.text("schema").map(str::to_string);
      let mut game = Self::empty(file.clone(), settings);
      let workspace = Rc::clone(&game.workspace);

      match schema.as_deref() {
         Some(WORLD_SCHEMA) => {
            let world = World::open_in(&file, &workspace)?;
            check_world(&world)?;
            game.world.replace(Some(Rc::new(world)));
         }
         Some(PROJECT_SCHEMA) => {
            game.project = Some(workspace.open(&file, PROJECT_SCHEMA, &game.owner)?);

            game.open_named_files();
         }
         other => {
            let known = PAGE_FILES.iter().find(|(key, _, schema)| {
               // A bestiary is a part of the World page: it needs its world.
               *key != BESTIARY_KEY && Some(*schema) == other
            });
            let Some((key, _, schema)) = known else {
               let name = file.file_name().unwrap_or_default().to_string_lossy();
               refuse!(
                  "{name} is neither a game (project.json), a world (world.json) nor a manifest of assets, scripts, \
                   battle data or audio"
               );
            };
            Document::open(&file, schema)?;
            game.only = Some(key);
         }
      }

      Ok(Rc::new(game))
   }

   /// Opens the world, and looks whether the other files can be opened. A game opens without those that cannot.
   fn open_named_files(&mut self) {
      let mut problems = Vec::new();

      for (key, title, schema) in PAGE_FILES {
         let Some(file) = self.named_file(key) else {
            continue;
         };
         let file = resolved(&file);

         if !file.is_file() {
            problems.push(format!("{key}: {} does not exist", file.display()));
            continue;
         }

         let result = if key == WORLD_KEY {
            World::open_in(&file, &self.workspace).and_then(|world| {
               check_world(&world)?;
               self.world.replace(Some(Rc::new(world)));
               Ok(())
            })
         } else {
            Document::open(&file, schema).map(drop)
         };

         if let Err(problem) = result {
            problems.push(format!("{title}: {} did not open ({problem})", file.display()));
         }
      }

      self.problems = problems;
   }

   /// The files the project manifest names that are not open, and why.
   pub fn problems(&self) -> &[String] {
      &self.problems
   }

   /// What the Studio remembers between two runs.
   pub fn settings(&self) -> &Settings {
      &self.settings
   }

   /// The key of a setting that is remembered for this game alone.
   pub fn own_setting(&self, name: &str) -> String {
      format!("{name}:{}", self.file.display())
   }

   /// The game's name: the one in its project manifest, else its folder's.
   pub fn name(&self) -> Option<String> {
      let named = self.project.as_ref()?.data().text("name").map(str::to_string);
      let folder = || Some(self.folder()?.file_name()?.to_string_lossy().into_owned());
      named.filter(|name| !name.is_empty()).or_else(folder)
   }

   /// The file that was opened; empty without one.
   pub fn file(&self) -> &Path {
      &self.file
   }

   /// The game's documents, one per file: open every file of the game through it.
   pub fn workspace(&self) -> &Rc<Workspace> {
      &self.workspace
   }

   /// The project manifest; nothing when only a world is open.
   pub fn project(&self) -> Option<&DocumentRef> {
      self.project.as_ref()
   }

   /// The game's folder, which the paths in the project manifest count from: the one its reference/ folder is in.
   pub fn folder(&self) -> Option<&Path> {
      self.project.as_ref()?.folder().parent()
   }

   /// The key, as in [`GAME_FILES`], of the one data file that was opened without its game.
   pub fn only_file(&self) -> Option<&'static str> {
      self.only
   }

   /// The data file the project manifest names under a key of [`GAME_FILES`], or the one that was opened alone; it
   /// may be missing.
   pub fn named_file(&self, key: &str) -> Option<PathBuf> {
      if self.only == Some(key) {
         return Some(self.file.clone());
      }

      let relative = self
         .project
         .as_ref()?
         .data()
         .text(key)
         .filter(|path| !path.is_empty())?
         .to_string();
      Some(self.folder()?.join(relative))
   }

   /// The world; nothing while the game has none.
   pub fn world(&self) -> Option<Rc<World>> {
      self.world.borrow().clone()
   }

   /// Uses another world from now on (one just made, or an existing one just named).
   pub fn set_world(&self, world: Rc<World>) {
      self.world.replace(Some(world));
      self.chosen_map.replace(None);
   }

   /// Something a page and a map tool share, such as what is selected: one of each type for the game. Give it a
   /// type of its own, with cells for what changes.
   pub fn shared<T: Default + 'static>(&self) -> Rc<T> {
      let mut shared = self.shared.borrow_mut();
      let held = shared
         .entry(TypeId::of::<T>())
         .or_insert_with(|| Rc::<T>::default());
      held
         .clone()
         .downcast()
         .expect("each entry is of the type it is under")
   }

   /// The map the map editor shows.
   pub fn chosen_map(&self) -> Option<String> {
      self.chosen_map.borrow().clone()
   }

   /// Asks for a tab of the World page to come to the front.
   pub fn show_tab(&self, id: &str) {
      self.wanted_tab.replace(Some(id.to_string()));
   }

   /// The tab asked for, once.
   pub fn take_wanted_tab(&self) -> Option<String> {
      self.wanted_tab.take()
   }

   /// Asks for a page of the window to come to the front, with one of its tabs.
   pub fn show_page(&self, id: &str, tab: &str) {
      self.wanted_page.replace(Some((id.to_string(), tab.to_string())));
   }

   /// The page asked for and its tab, once.
   pub fn take_wanted_page(&self) -> Option<(String, String)> {
      self.wanted_page.take()
   }

   /// Makes the map editor, and the tabs that follow it, show a map.
   pub fn choose_map(&self, name: Option<&str>) {
      self.chosen_map.replace(name.map(str::to_string));
   }
}

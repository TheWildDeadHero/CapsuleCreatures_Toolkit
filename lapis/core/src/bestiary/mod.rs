//! A game's bestiary to edit: its entries, the dexes that number them, the parameters every entry has, the areas of
//! the world's maps, and what the engine computes (the habitats, what an entry shows, the held items, the research).
//!
//! The engine's compiler is the one authority: a change that makes a bestiary stop compiling is refused with the
//! compiler's message. One that did not compile before may be changed step by step until it does.

mod areas;
mod create;
mod dexes;
mod entries;
mod functions;
mod habitat;
mod held_items;
mod overrides;
mod parameters;
mod plugins;
mod reading;
mod research;
mod reveal;
mod tiers;
mod value_text;
mod values;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub use crate::compilers::bestiary::functions::{
   FUNCTION_KINDS, HABITAT_KIND, HELD_ITEMS_KIND, RESEARCH_KIND, REVEAL_KIND,
};
use crate::compilers::bestiary::{self as compiler, CompiledBestiary, Surroundings};
pub use crate::compilers::bestiary::{
   SCHEMA, outline::ALL_ENTRIES, parameters::KINDS, research::TASK_EVENTS,
};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::world::Sources;
use crate::documents::{Document, DocumentRef, Owner, Workspace};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::texts::code_pages::{self, TextSettings};
use crate::worlds::World;
use crate::worlds::diagnostics::{Diagnostic, Severity};
use crate::worlds::game_file::{PROJECT_SCHEMA, find_project, game_of};
use crate::{battle::game_files::GameProject, refuse};

pub use create::{DEFAULT_DEX, DEFAULT_FILE, DEFAULT_HABITAT, NewBestiary};
pub use entries::{EntryChange, key_for};
pub use habitat::{HabitatLevel, HabitatRecord, HabitatView, percent};
pub use held_items::{DEFAULT_HELD_ITEMS, HeldItem};
pub use overrides::{Override, OverrideChange};
pub use parameters::{Settings, setting_keys};
pub use reading::ItemKind;
pub use research::{
   DEFAULT_RESEARCH, NewTask, ResearchView, TaskChange, TaskProgress, format_numbers, parse_numbers,
   parse_points,
};
pub use reveal::{DEFAULT_REVEAL, DEX_STATES, format_when, parse_when};
pub use tiers::{format_share, parse_share};
pub use value_text::{NONE_TEXT, format_value, parse_value, split_names};

/// The project manifest's key of the bestiary.
pub const PROJECT_KEY: &str = "bestiary";

/// How the compiler marks its warnings.
const WARNING_MARK: &str = ": warning: ";

/// The revision of a manifest inside the first step; it goes down from here, where no document gets.
const UNSETTLED: u64 = u64::MAX;

/// Counter values by the parameters' names, in the order they were given.
pub type Counters = Vec<(String, i64)>;

/// What a compile gave.
type Compiled = Result<Rc<CompiledBestiary>, StudioError>;

/// The documents a bestiary is opened among.
#[derive(Clone, Default)]
pub struct Holder {
   /// The game's documents.
   pub workspace: Rc<Workspace>,
   /// Holds the bestiary and the project manifest when the game has no world to hold them.
   pub owner: Rc<Owner>,
}

/// A bestiary with the game it belongs to.
pub struct Bestiary {
   project: DocumentRef,
   document: DocumentRef,
   world: Option<Rc<World>>,
   holder: Holder,
   /// The manifests of a game without a world.
   sources: Sources,
   compiled: RefCell<Option<(String, Compiled)>>,
   /// The revision for the next manifest compiled inside a step.
   unsettled: Cell<u64>,
}

/// The name of a document's file.
fn name_of(document: &Document) -> String {
   document
      .path()
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}

/// A project manifest as the battle's own reading of it.
fn game_files(project: &Document) -> GameProject {
   GameProject {
      path: project.path().to_path_buf(),
      data: project.data().clone(),
   }
}

/// The bestiary a project names; the file may be missing.
pub fn bestiary_path(project: &Document) -> Outcome<Option<PathBuf>> {
   game_files(project).file(PROJECT_KEY)
}

impl Holder {
   /// Opens a file among the game's: with its world when there is one.
   fn open(&self, world: Option<&Rc<World>>, path: &Path, schema: &str) -> Outcome<DocumentRef> {
      match world {
         Some(world) => world.open_file(path, schema),
         None => self.workspace.open(path, schema, &self.owner),
      }
   }

   /// The project manifest a path belongs to, and its world.
   fn open_game(&self, path: &Path, world: Option<Rc<World>>) -> Outcome<(DocumentRef, Option<Rc<World>>)> {
      let Some(found) = find_project(path) else {
         refuse!("{}: no reference/project.json in it or above it", path.display());
      };
      let world = match world {
         Some(world) => Some(world),
         None => {
            let project = self
               .workspace
               .open_with(&found, PROJECT_SCHEMA, &self.owner, |file| {
                  code_pages::open_project(file)
               })?;

            match game_files(&project).data_file("maps")? {
               Some(world) => Some(Rc::new(World::open_in(&world, &self.workspace)?)),
               None => return Ok((project, None)),
            }
         }
      };
      Ok((self.open(world.as_ref(), &found, PROJECT_SCHEMA)?, world))
   }
}

impl Bestiary {
   /// Opens the bestiary of the game a path belongs to: its project manifest, its folder or a file in it.
   pub fn open(path: &Path) -> Outcome<Self> {
      Self::open_in(path, None, Holder::default())
   }

   /// Opens the bestiary of a game among its open documents. Without the game's world, that opens too.
   pub fn open_in(path: &Path, world: Option<Rc<World>>, holder: Holder) -> Outcome<Self> {
      let (project, world) = holder.open_game(path, world)?;
      let shown = name_of(&project);
      let Some(file) = bestiary_path(&project)? else {
         refuse!("{shown} names no bestiary (`capsule-studio bestiary PROJECT new` makes one)");
      };

      if !file.is_file() && holder.workspace.find(&file).is_none() {
         let name = file.file_name().unwrap_or_default().to_string_lossy();
         refuse!("{shown}: the bestiary {name} does not exist");
      }

      let document = holder.open(world.as_ref(), &file, SCHEMA)?;
      Ok(Self::of(project, document, world, holder))
   }

   /// The bestiary of the game a world belongs to; nothing without a game, or when it names no bestiary.
   pub fn for_world(world: &Rc<World>) -> Outcome<Option<Self>> {
      let Some((_, folder)) = game_of(world.file().path()) else {
         return Ok(None);
      };
      let file = folder.join("reference").join("project.json");
      let project = world.open_file(&file, PROJECT_SCHEMA)?;

      if bestiary_path(&project)?.is_none() {
         return Ok(None);
      }

      let holder = Holder {
         workspace: world.workspace().clone(),
         owner: world.owner().clone(),
      };
      Self::open_in(&file, Some(world.clone()), holder).map(Some)
   }

   fn of(project: DocumentRef, document: DocumentRef, world: Option<Rc<World>>, holder: Holder) -> Self {
      Self {
         project,
         document,
         world,
         holder,
         sources: Sources::default(),
         compiled: RefCell::default(),
         unsettled: Cell::new(UNSETTLED),
      }
   }

   /// The bestiary's document.
   pub fn document(&self) -> &DocumentRef {
      &self.document
   }

   /// The game's project manifest.
   pub fn project(&self) -> &DocumentRef {
      &self.project
   }

   /// The game's world.
   pub fn world(&self) -> Option<&Rc<World>> {
      self.world.as_ref()
   }

   /// The documents it was opened among.
   pub fn holder(&self) -> &Holder {
      &self.holder
   }

   /// The name of its file.
   pub fn file_name(&self) -> String {
      name_of(&self.document)
   }

   /// Saves what changed: with the world's files when the game has a world.
   pub fn save(&self) -> Outcome<()> {
      if let Some(world) = &self.world {
         return world.save_all();
      }

      for document in [&self.document, &self.project] {
         if document.is_dirty() {
            document.save()?;
         }
      }

      Ok(())
   }

   /// The battle the entries' species are of: the project's, else the world's.
   pub fn battle_path(&self) -> Outcome<Option<PathBuf>> {
      let named = game_files(&self.project).data_file("battle")?;
      Ok(named.or_else(|| {
         let world = self.world.as_ref()?.file();
         let battle = world.data().text("battle")?.to_string();
         Some(resolved(&world.folder().join(battle)))
      }))
   }

   /// The manifests as they are now, open documents included.
   fn sources(&self) -> &Sources {
      let sources = match &self.world {
         Some(world) => world.current_sources(),
         None => &self.sources,
      };
      let revision = if self.document.is_in_step() {
         self.unsettled.replace(self.unsettled.get() - 1)
      } else {
         self.document.revision()
      };
      sources.offer(self.document.path(), revision, &self.document.data());
      sources
   }

   /// What everything computed here depends on: it changes with every document and with the battle's file.
   pub fn key(&self) -> String {
      let world = self.world.as_ref().map(|world| world.revisions());
      let battle = self.battle_path().ok().flatten();
      let changed = battle.and_then(|battle| battle.metadata().ok()?.modified().ok());
      format!(
         "{}|{}|{}|{changed:?}",
         world.unwrap_or_default(),
         self.document.revision(),
         self.project.revision()
      )
   }

   fn compile_with(&self, sources: &Sources) -> Compiled {
      let page = TextSettings::of(&self.project).and_then(|settings| settings.page())?;
      let battle = self.battle_path()?;
      let world = match &self.world {
         Some(world) => Some(world.file().path().to_path_buf()),
         None => game_files(&self.project).data_file("maps")?,
      };
      let project = self.project.data();
      let game = Surroundings {
         world: world.as_deref(),
         battle: battle.as_deref(),
         code_page: &page,
         dex_entries: project.get("dex").and_then(|dex| dex.given("entries")),
         sources,
      };
      compiler::compile(self.document.path(), &game).map(Rc::new)
   }

   /// Compiles it. The result is kept until something changes.
   pub fn compile(&self) -> Compiled {
      let key = self.key();

      if let Some((known, result)) = &*self.compiled.borrow()
         && *known == key
      {
         return result.clone();
      }

      let result = self.compile_with(self.sources());
      self.compiled.replace(Some((key, result.clone())));
      result
   }

   /// Compiles again at the next use, though nothing changed here: another program changed a file.
   pub fn forget_compiled(&self) {
      self.compiled.replace(None);
   }

   /// The compiler's message, when it does not compile.
   pub fn error(&self) -> Option<String> {
      self.compile().err().map(|problem| problem.message().to_string())
   }

   /// What compiles but is probably not meant.
   pub fn warnings(&self) -> Vec<String> {
      self
         .compile()
         .map(|compiled| compiled.warnings.clone())
         .unwrap_or_default()
   }

   /// Runs changes as one undo step with a name of its own.
   pub fn step<T>(&self, label: &str, changes: impl FnOnce(&Self) -> Outcome<T>) -> Outcome<T> {
      let mut inside = String::new();
      let result = self.document.step(label, || {
         let result = changes(self)?;
         inside = self.key();
         Ok(result)
      });

      if result.is_err() {
         self.forget_compiled();
      } else if let Some((key, _)) = &mut *self.compiled.borrow_mut()
         && *key == inside
      {
         // The step's end gave the manifest a new revision; it holds what was compiled last.
         *key = self.key();
      }

      result
   }

   /// Changes the manifest as one undo step. A change after which it does not compile any more is refused.
   pub fn change<T>(&self, label: &str, changes: impl FnOnce(&mut Json) -> Outcome<T>) -> Outcome<T> {
      let has_compiled = self.compile().is_ok();
      let mut after = None;
      let changed = self.document.step(label, || {
         let changed = self.document.edit(label, changes)?;

         if has_compiled {
            after = Some(self.compile_with(self.sources())?);
         }

         Ok(changed)
      })?;

      // The compile is the one of the manifest as it is now. Without one, a step around this one leaves the revision
      // as it was, so what is known must go.
      let compiled = after.map(|compiled| (self.key(), Ok(compiled)));
      self.compiled.replace(compiled);

      Ok(changed)
   }

   /// What the compiler finds wrong.
   pub fn diagnostics(&self) -> Vec<Diagnostic> {
      match self.compile() {
         Ok(compiled) => {
            // The level is the finding's own.
            let warnings = compiled.warnings.iter();
            warnings
               .map(|text| Diagnostic::new(Severity::Warning, text.replacen(WARNING_MARK, ": ", 1)))
               .collect()
         }
         Err(problem) => vec![Diagnostic::new(Severity::Error, problem.message())],
      }
   }
}

/// A name without spaces around it.
fn clean(name: &str, what: &str) -> Outcome<String> {
   match crate::python_text::stripped(name) {
      "" => refuse!("a {what} needs a name"),
      name => Ok(name.to_string()),
   }
}

/// A list's place for a new item: a given one within the list, else its end.
fn insertion(length: usize, at: Option<i64>) -> usize {
   at.map_or(length, |at| {
      usize::try_from(at.max(0)).unwrap_or(length).min(length)
   })
}

/// Where an item goes when it moves; it stays when that is outside the list.
fn moved(at: usize, by: i64, count: usize) -> usize {
   let to = usize::try_from(at as i64 + by).unwrap_or(at);
   if to < count { to } else { at }
}

/// The names in a list, or what to say when there are none.
fn listed(names: &[String]) -> String {
   if names.is_empty() {
      "none".to_string()
   } else {
      names.join(", ")
   }
}

/// A list with one name for another.
fn rename_in(list: Option<&mut Vec<Json>>, old: &str, new: &str) {
   for name in list.into_iter().flatten() {
      if name.as_text() == Some(old) {
         *name = new.into();
      }
   }
}

/// A list without a name.
fn drop_from(list: Option<&mut Vec<Json>>, gone: &str) {
   if let Some(list) = list {
      list.retain(|name| name.as_text() != Some(gone));
   }
}

/// An object with one key for another, in its place.
fn rename_key(object: &mut Json, old: &str, new: &str) -> bool {
   let Some(entries) = object.as_object_mut().filter(|entries| entries.contains_key(old)) else {
      return false;
   };
   let kept = std::mem::take(entries);
   entries.extend(
      kept
         .into_iter()
         .map(|(key, value)| (if key == old { new.to_string() } else { key }, value)),
   );
   true
}

/// The refusal of a name that is taken.
fn already<T>(what: &str, name: &str) -> Outcome<T> {
   refuse!("there is {what} {} already", repr_text(name))
}

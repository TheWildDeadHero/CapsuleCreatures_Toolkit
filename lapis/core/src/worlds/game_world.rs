//! Giving a game its world: naming one that is in its folder, bringing the maps of another one along, or making a new
//! one. Nothing is written until everything has worked.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{World, importer, starter_world};
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::compilers::world::rules::is_truthy;
use crate::documents::{DocumentRef, Workspace};
use crate::engine;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::studio::GAME_FILES;

/// The key of the world in a project manifest.
const WORLD_KEY: &str = "maps";

/// The key of the battle data in a project manifest and in a world.
const BATTLE_KEY: &str = "battle";

/// Where a game's own world is made, from the game folder.
const NEW_WORLD_FOLDER: &str = "data";

/// The name of a new world's file, without its ending.
const NEW_WORLD_STEM: &str = "world";

/// The highest number tried after a new world's name when the plain one is taken.
const LAST_COPY_NUMBER: usize = 99;

/// The id of a new world when the game has no name.
const DEFAULT_WORLD_ID: &str = "world";

/// The engine's sample world, from its checkout.
const SANDBOX_WORLD: &str = "apps/sandbox_map/data/world.json";

/// What adding a world to a game does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddAction {
   /// Nothing: the game names it already.
   Linked,
   /// The world is in the game folder: the game only names it.
   Link,
   /// The world is elsewhere: its maps are imported into the game's own world.
   Import,
}

/// What adding a world to a game would do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddPlan {
   /// What is done.
   pub action: AddAction,
   /// The world file chosen.
   pub source: PathBuf,
   /// The world file the game will name.
   pub target: PathBuf,
   /// The path the game will name it by.
   pub relative: String,
   /// The path it replaces.
   pub replaces: Option<String>,
   /// Whether the import makes a new world file.
   pub creates: bool,
}

/// A world that a game was given.
pub struct AddedWorld {
   /// The world.
   pub world: Rc<World>,
   /// What was done, one line each.
   pub lines: Vec<String>,
}

/// The engine's sample world, when there is one.
pub fn sandbox_world() -> Option<PathBuf> {
   let file = engine::root().ok()?.join(SANDBOX_WORLD);
   file.is_file().then_some(file)
}

/// The folder of a game by its project manifest, which is in the game's reference/ folder.
fn game_folder(project: &DocumentRef) -> PathBuf {
   resolved(project.folder().parent().unwrap_or(Path::new("")))
}

/// A data file the project manifest names. Every one it names must be a path.
fn named_file(project: &DocumentRef, key: &str) -> Outcome<Option<PathBuf>> {
   let data = project.data();

   for (key, _) in GAME_FILES {
      let is_path = |value: &Json| value.as_text().is_some_and(|path| !path.is_empty());

      if data.given(key).is_some_and(|value| !is_path(value)) {
         refuse!(
            "{}: {} must be a path relative to the game folder",
            project.path().file_name().unwrap_or_default().display(),
            repr_text(key)
         );
      }
   }

   let folder = project.folder().parent().unwrap_or(Path::new(""));
   Ok(data.text(key).map(|path| resolved(&folder.join(path))))
}

/// The path of a file inside a folder, as manifests write it.
fn inside(file: &Path, folder: &Path) -> Option<String> {
   file.starts_with(folder).then(|| relative_to_folder(file, folder))
}

fn is_world(file: &Path) -> bool {
   World::open(file).is_ok()
}

/// The first name a new world can take in a game: the plain one when it suits, else the first free numbered one.
fn new_world_file(game: &Path, suits: impl Fn(&Path) -> bool) -> Outcome<PathBuf> {
   let folder = game.join(NEW_WORLD_FOLDER);
   let first = folder.join(format!("{NEW_WORLD_STEM}.json"));

   if suits(&first) {
      return Ok(first);
   }

   (2..=LAST_COPY_NUMBER)
      .map(|number| folder.join(format!("{NEW_WORLD_STEM}_{number}.json")))
      .find(|candidate| !candidate.exists())
      .ok_or_else(|| StudioError::new(format!("no free name for a new world beside {}", first.display())))
}

/// What adding a world to a game would do.
pub fn plan(project: &DocumentRef, source: &Path) -> Outcome<AddPlan> {
   let game = game_folder(project);
   let source = resolved(source);

   if let Err(problem) = World::open(&source) {
      refuse!("{}: not a world file ({problem})", source.display());
   }

   let current = named_file(project, WORLD_KEY)?;
   let current_path = project.data().text(WORLD_KEY).map(str::to_string);

   if let Some(relative) = inside(&source, &game) {
      let is_linked = current.as_ref() == Some(&source);
      return Ok(AddPlan {
         action: if is_linked {
            AddAction::Linked
         } else {
            AddAction::Link
         },
         target: source.clone(),
         source,
         relative,
         replaces: current_path.filter(|_| !is_linked),
         creates: false,
      });
   }

   // The maps go into the world the game names (made when it is missing), else into a new one.
   let suits = |file: &Path| !file.exists() || is_world(file);
   let target = match current
      .clone()
      .filter(|file| file.starts_with(&game) && suits(file))
   {
      Some(own) => own,
      None => new_world_file(&game, suits)?,
   };
   Ok(AddPlan {
      action: AddAction::Import,
      source,
      relative: relative_to_folder(&target, &game),
      replaces: current_path.filter(|_| current.as_ref() != Some(&target)),
      creates: !target.exists(),
      target,
   })
}

/// A new world of a game, in no file yet.
fn start_world(project: &DocumentRef, file: &Path, workspace: &Rc<Workspace>) -> Outcome<World> {
   let game = game_folder(project);
   let folder_name = game.file_name().map(|name| name.to_string_lossy().into_owned());
   let id = project
      .data()
      .get("name")
      .filter(|name| is_truthy(Some(*name)))
      .cloned()
      .or(folder_name.filter(|name| !name.is_empty()).map(Json::from))
      .unwrap_or(DEFAULT_WORLD_ID.into());
   World::start(file, id, workspace)
}

/// Opens the world an import of a plan goes into, or starts it.
pub fn target_world(project: &DocumentRef, plan: &AddPlan, workspace: &Rc<Workspace>) -> Outcome<World> {
   if plan.creates {
      start_world(project, &plan.target, workspace)
   } else {
      World::open_in(&plan.target, workspace)
   }
}

/// Points a world at the game's battle data when it names none, or some outside the game folder. Gives a line when it
/// did.
pub fn follow_battle(project: &DocumentRef, world: &World) -> Outcome<Option<String>> {
   let Some(battle) = named_file(project, BATTLE_KEY)?.filter(|file| file.is_file()) else {
      return Ok(None);
   };
   let folder = world.file().folder().to_path_buf();
   let current = world
      .file()
      .data()
      .text(BATTLE_KEY)
      .map(|path| resolved(&folder.join(path)));

   if current.is_some_and(|file| file.starts_with(game_folder(project))) {
      return Ok(None);
   }

   let relative = relative_to_folder(&battle, &folder);
   world.file().edit("Battle data", |data| {
      data.set(BATTLE_KEY, relative.as_str());
      Ok(())
   })?;
   Ok(Some(format!("battle data: {relative} (the game's)")))
}

/// Names the game's world in its project manifest. A new key goes before the other data files' keys.
pub fn link(project: &DocumentRef, relative: &str) -> Outcome<()> {
   if project.data().text(WORLD_KEY) == Some(relative) {
      return Ok(());
   }

   project.edit("Add world to game", |data| {
      if data.has(WORLD_KEY) {
         data.set(WORLD_KEY, relative);
      } else if let Json::Object(entries) = data {
         let is_file_key = |key: &String| GAME_FILES.iter().any(|(known, _)| known == key);
         let place = entries.keys().position(is_file_key).unwrap_or(entries.len());
         entries.shift_insert(place, WORLD_KEY.to_string(), relative.into());
      }

      Ok(())
   })
}

/// Saves the world, then names it in the game.
fn finish(project: &DocumentRef, world: &World, relative: &str) -> Outcome<()> {
   let folder = world.file().folder();
   std::fs::create_dir_all(folder).map_err(|e| StudioError::new(system_message(&e, folder)))?;
   world.save_all()?;
   link(project, relative)?;
   project.save()
}

/// Makes a new world for a game that has none and names it: empty, or with the starter tileset and map.
pub fn create(project: &DocumentRef, workspace: &Rc<Workspace>, has_starter: bool) -> Outcome<AddedWorld> {
   let game = game_folder(project);
   let current = named_file(project, WORLD_KEY)?;

   if current.as_ref().is_some_and(|file| file.exists()) {
      let path = project.data().text(WORLD_KEY).unwrap_or_default().to_string();
      refuse!("the game has a world already ({path})");
   }

   let target = match current.filter(|file| file.starts_with(&game)) {
      Some(missing) => missing,
      None => new_world_file(&game, |file| !file.exists())?,
   };
   let relative = relative_to_folder(&target, &game);
   let world = start_world(project, &target, workspace)?;
   let mut lines = if has_starter {
      let mut lines = vec![format!("new world {relative}")];
      lines.extend(starter_world::fill(&world)?);
      lines
   } else {
      vec![format!("new empty world {relative} (no tileset or map yet)")]
   };

   lines.extend(follow_battle(project, &world)?);
   finish(project, &world, &relative)?;
   lines.push(format!("{WORLD_KEY}: {relative}"));
   Ok(AddedWorld {
      world: Rc::new(world),
      lines,
   })
}

/// Adds a world to a game. One outside the game folder is imported: the maps chosen (none: all of them), and
/// tilesets besides the ones they draw from.
pub fn add(
   project: &DocumentRef,
   workspace: &Rc<Workspace>,
   source: &Path,
   maps: Option<&[String]>,
   tilesets: &[String],
) -> Outcome<AddedWorld> {
   let plan = plan(project, source)?;
   let world = target_world(project, &plan, workspace)?;

   if plan.action == AddAction::Linked {
      return Ok(AddedWorld {
         world: Rc::new(world),
         lines: vec![format!("the game names this world already ({})", plan.relative)],
      });
   }

   let mut lines = Vec::new();

   if plan.action == AddAction::Import {
      let origin = World::open(&plan.source)?;
      let chosen = maps.map_or_else(|| origin.map_names(), <[String]>::to_vec);

      if chosen.is_empty() && tilesets.is_empty() {
         refuse!(
            "{}: nothing to import (the world has no maps)",
            plan.source.display()
         );
      }

      lines = importer::run(&world, &origin, &chosen, tilesets)?;
   }

   lines.extend(follow_battle(project, &world)?);
   finish(project, &world, &plan.relative)?;
   let was = plan
      .replaces
      .map(|path| format!(" (was {path})"))
      .unwrap_or_default();
   lines.push(format!("{WORLD_KEY}: {}{was}", plan.relative));
   Ok(AddedWorld {
      world: Rc::new(world),
      lines,
   })
}

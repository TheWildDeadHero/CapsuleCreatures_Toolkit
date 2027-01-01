//! Finds the world a game names in its project manifest.

use std::path::{Path, PathBuf};

use super::format::WORLD_SCHEMA;
use crate::compilers::manifest_paths::resolved;
use crate::error::{Outcome, StudioError};
use crate::json;
use crate::refuse;

/// Project manifest schema.
pub const PROJECT_SCHEMA: &str = "capsule.project/1";

/// Key of the project manifest that names the world, relative to the game folder.
const WORLD_KEY: &str = "maps";

/// The folder of a game that holds its project manifest.
const REFERENCE_FOLDER: &str = "reference";

/// The project manifest's file name.
const PROJECT_FILE: &str = "project.json";

/// Folders above a world that may be its game's: its own, and three more.
const SEARCHED_FOLDERS: usize = 4;

/// The project manifest of the game a file or a folder is in.
pub fn find_project(path: &Path) -> Option<PathBuf> {
   let path = resolved(path);
   let is_project = path.is_file() && path.ends_with(Path::new(REFERENCE_FOLDER).join(PROJECT_FILE));

   if is_project {
      return Some(path);
   }

   path
      .ancestors()
      .map(|folder| folder.join(REFERENCE_FOLDER).join(PROJECT_FILE))
      .find(|candidate| candidate.is_file())
}

/// The game whose project manifest names a world as its own: the manifest and the game's folder.
pub fn game_of(world: &Path) -> Option<(json::Json, PathBuf)> {
   let world = resolved(world);
   let folders = world.ancestors().skip(1).take(SEARCHED_FOLDERS);

   for folder in folders {
      let manifest = folder.join(REFERENCE_FOLDER).join(PROJECT_FILE);
      let Some(game) = json::load(&manifest).ok().filter(|_| manifest.is_file()) else {
         continue;
      };
      let own = game.text(WORLD_KEY).map(|path| resolved(&folder.join(path)));

      if game.text("schema") == Some(PROJECT_SCHEMA) && own.as_ref() == Some(&world) {
         return Some((game, folder.to_path_buf()));
      }
   }

   None
}

/// A data file that the game around a file names in its project manifest, when it exists.
pub fn named_by_game(path: &Path, key: &str) -> Option<PathBuf> {
   let project = find_project(path)?;
   let data = json::load(&project).ok()?;

   if data.text("schema") != Some(PROJECT_SCHEMA) {
      return None;
   }

   let game_folder = project.parent()?.parent()?;
   let file = resolved(&game_folder.join(data.text(key).filter(|path| !path.is_empty())?));
   file.is_file().then_some(file)
}

/// The world file to open for a file the user picked: a world itself, or the one a game names.
pub fn world_path(path: &Path) -> Outcome<PathBuf> {
   let full = path
      .canonicalize()
      .map_err(|e| StudioError::new(format!("{}: {e}", path.display())))?;
   let data = json::load(&full)?;
   let schema = data.text("schema");

   if schema == Some(WORLD_SCHEMA) {
      return Ok(full);
   }

   if schema != Some(PROJECT_SCHEMA) {
      let name = full
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();
      refuse!("{name} is neither a game (project.json) nor a world (world.json)");
   }

   let Some(relative) = data.text(WORLD_KEY).filter(|relative| !relative.is_empty()) else {
      refuse!("this game has no world yet");
   };

   // Paths in the manifest count from the game folder, the one reference/ is in.
   match full.parent().and_then(Path::parent) {
      Some(game_folder) => Ok(game_folder.join(relative)),
      None => Err(StudioError::new(
         "a project manifest belongs in the game's reference folder",
      )),
   }
}

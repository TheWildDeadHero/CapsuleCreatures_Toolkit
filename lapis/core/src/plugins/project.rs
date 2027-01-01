//! The plugins a game lists in its project manifest.

use std::path::{Path, PathBuf};

use super::manifest::MANIFEST_FILE;
use crate::compilers::manifest_paths::resolved;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json};
use crate::refuse;
use crate::worlds::game_file::PROJECT_SCHEMA;

/// The project manifest's key of the plugins' folders.
pub const PLUGINS_KEY: &str = "plugins";

/// The project manifest inside a game's folder.
const PROJECT_FILE: &str = "reference/project.json";

/// Folders above a file that may be its game's: its own, and three more.
const SEARCHED_FOLDERS: usize = 4;

/// The folder of a game: the one the folder of its project manifest is in.
pub fn game_folder(project: &Path) -> PathBuf {
   let project = resolved(project);
   project
      .parent()
      .and_then(Path::parent)
      .unwrap_or(Path::new("/"))
      .to_path_buf()
}

/// The project manifest that names a file under any key, or the file itself when it is one.
pub fn game_naming(file: &Path) -> Option<PathBuf> {
   let file = resolved(file);

   for folder in file.ancestors().skip(1).take(SEARCHED_FOLDERS) {
      let project = folder.join(PROJECT_FILE);

      if !project.is_file() {
         continue;
      }

      if resolved(&project) == file {
         return Some(project);
      }

      let Some(data) = json::load(&project)
         .ok()
         .filter(|data| data.text("schema") == Some(PROJECT_SCHEMA))
      else {
         continue;
      };
      let mut named = data
         .as_object()
         .into_iter()
         .flat_map(json::JsonObject::values)
         .filter_map(Json::as_text);

      if named.any(|path| !path.is_empty() && resolved(&folder.join(path)) == file) {
         return Some(project);
      }
   }

   None
}

/// Reads a project manifest as it is.
pub fn read(project: &Path) -> Outcome<Json> {
   let text = std::fs::read_to_string(project).map_err(|e| StudioError::new(system_message(&e, project)))?;
   json::parse(&text)
}

/// The plugins' folders a project manifest lists.
pub fn plugin_folders(project: &Path, data: &Json) -> Outcome<Vec<PathBuf>> {
   let game = game_folder(project);
   let listed: Option<Vec<&str>> = match data.get(PLUGINS_KEY) {
      None => Some(Vec::new()),
      Some(given) => given
         .as_array()
         .and_then(|own| own.iter().map(Json::as_text).collect()),
   };

   match listed {
      Some(listed) => Ok(listed.iter().map(|path| resolved(&game.join(path))).collect()),
      None => refuse!(
         "{}: plugins lists plugin folders (relative to {})",
         project.display(),
         game.display()
      ),
   }
}

/// Whether a game lists a plugin with a connector, by the plugins' manifests alone. A project manifest that cannot
/// be read counts too: the check then says why.
pub fn lists_connectors(project: &Path) -> bool {
   let Ok(folders) = read(project).and_then(|data| plugin_folders(project, &data)) else {
      return true;
   };
   let has_connector = |folder: &PathBuf| {
      let manifest = json::load(&folder.join(MANIFEST_FILE)).ok();
      manifest.is_some_and(|data| data.given("connector").is_some())
   };
   folders.iter().any(has_connector)
}

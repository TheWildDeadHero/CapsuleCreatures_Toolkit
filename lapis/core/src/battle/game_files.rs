//! What the game around a battle names in its project manifest.

use std::path::{Path, PathBuf};

use crate::compilers::battle::limits::PLATFORMS;
use crate::compilers::manifest_paths::resolved;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;
use crate::studio::GAME_FILES;
use crate::worlds::game_file::PROJECT_SCHEMA;
use crate::worlds::game_file::find_project;

/// Key of the platforms a game is built for.
const TARGETS_KEY: &str = "targets";

/// The platforms of a game that names none.
pub(super) const DEFAULT_TARGETS: [&str; 1] = ["gba"];

/// A game's project manifest.
pub struct GameProject {
   /// Its file.
   pub path: PathBuf,
   /// The manifest.
   pub data: Json,
}

impl GameProject {
   /// The game a file belongs to; nothing without one.
   pub fn around(file: &Path) -> Option<Outcome<Self>> {
      let path = find_project(file)?;
      Some(Self::open(path))
   }

   fn open(path: PathBuf) -> Outcome<Self> {
      let data = json::load(&path)
         .map_err(|e| StudioError::new(format!("cannot read {}: {}", path.display(), e.message())))?;

      if data.text("schema") != Some(PROJECT_SCHEMA) {
         let found = data.get("schema").map_or("None".to_string(), repr);
         refuse!("schema is {found}, expected {}", repr_text(PROJECT_SCHEMA));
      }

      Ok(Self { path, data })
   }

   /// The game's folder, which its paths count from.
   pub fn folder(&self) -> &Path {
      self.path.parent().and_then(Path::parent).unwrap_or(Path::new(""))
   }

   /// The file under a key; nothing when the game names none.
   pub fn file(&self, key: &str) -> Outcome<Option<PathBuf>> {
      match self.data.given(key) {
         None => Ok(None),
         Some(Json::Text(relative)) if !relative.is_empty() => {
            Ok(Some(resolved(&self.folder().join(relative))))
         }
         Some(_) => {
            let name = self.path.file_name().unwrap_or_default().to_string_lossy();
            refuse!(
               "{name}: {} must be a path relative to the game folder",
               repr_text(key)
            )
         }
      }
   }

   /// The file under a key, once every data file the manifest names is a path.
   pub fn data_file(&self, wanted: &str) -> Outcome<Option<PathBuf>> {
      let mut found = None;

      for (key, _) in GAME_FILES {
         let file = self.file(key)?;

         if key == wanted {
            found = file;
         }
      }

      Ok(found)
   }
}

/// A data file of the game around a battle, when it can be read and the file exists.
pub fn existing_file(battle: &Path, key: &str) -> Option<PathBuf> {
   let project = GameProject::around(battle)?.ok()?;
   project.data_file(key).ok()?.filter(|path| path.is_file())
}

/// The folder of the game a battle is in; without a game, the battle's own.
pub fn game_folder(battle: &Path) -> PathBuf {
   let around = find_project(battle).and_then(|project| Some(project.parent()?.parent()?.to_path_buf()));
   around.unwrap_or_else(|| battle.parent().unwrap_or(Path::new("")).to_path_buf())
}

/// The platforms the game around a battle is built for: a battle has to compile for each.
pub fn targets(battle: &Path) -> Outcome<Vec<String>> {
   let missing = || DEFAULT_TARGETS.map(str::to_string).to_vec();
   let Some(path) = find_project(battle) else {
      return Ok(missing());
   };
   let data = json::load(&path)
      .map_err(|e| StudioError::new(format!("cannot read {}: {}", path.display(), e.message())))?;
   let Some(given) = data.given(TARGETS_KEY) else {
      return Ok(missing());
   };
   let known = |target: &Json| {
      target
         .as_text()
         .filter(|name| PLATFORMS.contains(name))
         .map(str::to_string)
   };
   let names: Option<Vec<String>> = given
      .as_array()
      .filter(|list| !list.is_empty())
      .and_then(|list| list.iter().map(known).collect());
   let Some(names) = names else {
      refuse!(
         "{}: {TARGETS_KEY} lists platforms ({}), got {}",
         path.display(),
         PLATFORMS.join(", "),
         repr(given)
      );
   };
   let mut distinct = Vec::new();

   for name in names {
      if !distinct.contains(&name) {
         distinct.push(name);
      }
   }

   Ok(distinct)
}

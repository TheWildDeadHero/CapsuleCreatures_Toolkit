//! New games: a folder with the data of a template, a world with one map and a first scene that runs at once.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{PROJECT_FILE, open};
use crate::assets::starter_scene;
use crate::battle::data_templates::Template;
use crate::documents::Workspace;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json};
use crate::refuse;
use crate::worlds::game_file::PROJECT_SCHEMA;
use crate::worlds::game_world;

/// The folder of a new game's data.
const DATA_FOLDER: &str = "data";

/// The manifests of a template that a project names: their schema and its key.
const NAMED_MANIFESTS: [(&str, &str); 2] = [("capsule.battle/1", "battle"), ("capsule.assets/1", "assets")];

/// Whether a folder holds something, or is no folder.
pub(super) fn is_taken(folder: &Path) -> bool {
   let holds_something = || fs::read_dir(folder).map_or(true, |mut entries| entries.next().is_some());
   folder.exists() && holds_something()
}

/// Makes a new game in a new or empty folder and gives its project manifest. Its name is the folder's when none is
/// given.
pub fn create(folder: &Path, template: &Template, name: Option<&str>) -> Outcome<PathBuf> {
   if is_taken(folder) {
      refuse!(
         "{} is not an empty folder: a new game starts in a new folder",
         folder.display()
      );
   }

   let written = template.apply(&folder.join(DATA_FOLDER), None)?;
   let own_name = folder.file_name().unwrap_or_default().to_string_lossy();
   let shown = name.filter(|name| !name.is_empty()).unwrap_or(&own_name);
   let from = Json::object([
      ("id", template.id.as_str().into()),
      ("version", template.version.into()),
   ]);
   let mut project = Json::object([
      ("schema", PROJECT_SCHEMA.into()),
      ("name", starter_scene::build_name(shown).into()),
      ("editor", Json::object([("template", from)])),
   ]);

   for path in &written {
      if path.extension().is_none_or(|ending| ending != "json") {
         continue;
      }

      let schema = json::load(path)
         .ok()
         .and_then(|data| data.text("schema").map(str::to_string));
      let key = NAMED_MANIFESTS
         .iter()
         .find(|(own, _)| schema.as_deref() == Some(own))
         .map(|(_, key)| *key);

      if let Some(key) = key.filter(|key| !project.has(key)) {
         let relative = path.strip_prefix(folder).unwrap_or(path);
         project.set(key, relative.to_string_lossy().into_owned());
      }
   }

   starter_scene::add(folder, &mut project, shown)?;
   let manifest = folder.join(PROJECT_FILE);
   json::save(&manifest, &project)
      .map_err(|problem| StudioError::new(format!("cannot write {}: {problem}", manifest.display())))?;
   let workspace: Rc<Workspace> = Rc::default();
   game_world::create(&open(&manifest, None)?, &workspace, true)?;
   Ok(manifest)
}

/// Makes a folder and the ones above it.
pub(super) fn make_folder(folder: &Path) -> Outcome<()> {
   fs::create_dir_all(folder).map_err(|problem| StudioError::new(system_message(&problem, folder)))
}

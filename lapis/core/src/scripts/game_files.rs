//! What the game around a scripts manifest gives its compile: the code page and the bestiary.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::compilers::manifest_paths::resolved;
use crate::compilers::text_encoder::{CodePage, default_page};
use crate::error::Outcome;
use crate::json::{self, Json};
use crate::studio::GAME_FILES;
use crate::worlds::game_file::{PROJECT_SCHEMA, find_project};

/// A game's project manifest with the folder its paths count from.
fn project_of(path: &Path) -> Option<(Json, PathBuf)> {
   let file = find_project(path)?;
   let project = json::load(&file)
      .ok()
      .filter(|project| project.text("schema") == Some(PROJECT_SCHEMA))?;
   Some((project, file.parent()?.parent()?.to_path_buf()))
}

/// The code page of the game a file belongs to; the engine's own without a game, or when the game's cannot be read.
pub fn code_page_of(path: &Path) -> Outcome<Rc<CodePage>> {
   let own = project_of(path).and_then(|(project, folder)| {
      let texts = project.get("text")?;
      let language = texts.text("language").filter(|language| !language.is_empty())?;
      let page = texts.get("code_pages")?.text(language)?;
      CodePage::load(&resolved(&folder.join(page))).ok()
   });
   own.map_or_else(default_page, |page| Ok(Rc::new(page)))
}

/// The bestiary the build gives a scripts manifest: the game's, when its project names this manifest.
pub fn bestiary_of(manifest: &Path) -> Option<PathBuf> {
   let (project, folder) = project_of(manifest)?;
   let is_path =
      |value: Option<&Json>| value.is_none_or(|value| value.as_text().is_some_and(|text| !text.is_empty()));

   if !GAME_FILES.iter().all(|(key, _)| is_path(project.given(key))) {
      return None;
   }

   let named = |key: &str| project.text(key).map(|path| resolved(&folder.join(path)));
   named("bestiary").filter(|file| named("scripts") == Some(resolved(manifest)) && file.is_file())
}

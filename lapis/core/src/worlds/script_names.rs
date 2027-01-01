//! The scripts manifest of an open world and the names it gives.

use std::fs;
use std::path::{Path, PathBuf};

use super::compile::ReadFiles;
use super::{World, game_file};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::script_names::ScriptNames;
use crate::compilers::world::parts::{self, ScriptProblem};
use crate::error::{Outcome, StudioError};
use crate::json::Json;

/// The key of the scripts manifest in a world and in a project.
const SCRIPTS_KEY: &str = "scripts";

/// The scripts manifest events name things from: the world's own, or the one its game names.
pub fn manifest(world: &World) -> Option<PathBuf> {
   let file = world.file();
   let own = file
      .data()
      .text(SCRIPTS_KEY)
      .filter(|path| !path.is_empty())
      .map(|path| resolved(&file.folder().join(path)));
   own.or_else(|| named_by_game(world))
}

/// The scripts manifest the world's game names.
pub fn named_by_game(world: &World) -> Option<PathBuf> {
   let (game, folder) = game_file::game_of(world.file().path())?;
   let named = game.text(SCRIPTS_KEY).filter(|path| !path.is_empty())?;
   Some(resolved(&folder.join(named)))
}

/// The names of the world's scripts, flags and variables, or why there are none. The scripts are compiled again only
/// when a file of their folder, the world's or a map's was written.
pub fn of(world: &World) -> Outcome<ScriptNames> {
   let Some(manifest) = manifest(world) else {
      return Err(StudioError::new("the world names no scripts manifest"));
   };
   let files = files_read(world, &manifest);

   if let Some((known, names)) = world.compiles.script_names.borrow().as_ref()
      && *known == files
   {
      return names.clone();
   }

   let name = manifest.file_name().unwrap_or_default().display().to_string();
   let names = parts::names_of_scripts(&manifest).map_err(|problem| {
      StudioError::new(match problem {
         ScriptProblem::Unreadable(why) => format!("cannot read {name}: {why}"),
         ScriptProblem::Broken(error) => format!("{name} does not compile: {error}"),
      })
   });
   world.compiles.script_names.replace(Some((files, names.clone())));
   names
}

/// The variables, in the order of their numbers.
pub fn variables_in_order(names: &ScriptNames) -> Vec<String> {
   let mut listed: Vec<_> = names.variables.iter().collect();
   listed.sort_by_key(|(_, variable)| variable.id);
   listed.into_iter().map(|(name, _)| name.clone()).collect()
}

/// The names in the order of their numbers.
pub fn in_order(names: &std::collections::HashMap<String, i64>) -> Vec<String> {
   let mut listed: Vec<(&String, &i64)> = names.iter().collect();
   listed.sort_by_key(|(_, number)| **number);
   listed.into_iter().map(|(name, _)| name.clone()).collect()
}

/// The files the scripts' compile may read, with their times; the manifest's own first.
fn files_read(world: &World, manifest: &Path) -> ReadFiles {
   let time_of = |path: PathBuf| {
      let time = fs::metadata(&path).and_then(|found| found.modified()).ok();
      (path, time)
   };
   let maps: Vec<PathBuf> = {
      let data = world.file().data();
      let listed = data.get("maps").and_then(Json::as_object).into_iter().flatten();
      listed
         .filter_map(|(_, path)| Some(world.file().folder().join(path.as_text()?)))
         .collect()
   };
   let mut files = vec![
      time_of(manifest.to_path_buf()),
      time_of(world.file().path().to_path_buf()),
   ];
   files.extend(maps.into_iter().map(time_of));

   if let Some(folder) = manifest.parent() {
      let mut below = Vec::new();
      collect(folder, &mut below);
      below.sort();
      files.extend(below.into_iter().map(time_of));
   }

   files
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
   for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
      match entry.file_type() {
         Ok(kind) if kind.is_dir() => collect(&entry.path(), files),
         Ok(_) => files.push(entry.path()),
         Err(_) => {}
      }
   }
}

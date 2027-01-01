//! What a world's compile takes from the compilers of its scripts, its encounters, its locations and its battle data.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::compilers::field_placeholders::FieldPlaceholders;
use crate::compilers::manifest_paths::{is_absolute, resolved};
use crate::compilers::script::battle_data::{file_name, named_record_roles, names_of, read_battle};
use crate::compilers::script::surroundings::load;
use crate::compilers::script::{self};
use crate::compilers::script_names::{ScriptNames, VariableName};
use crate::compilers::text_encoder::default_page;
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::refuse;

/// The scripts manifest of a world: the one it names, or the one the game's project names. They must agree.
pub fn scripts_manifest(world: &Json, folder: &Path, project: Option<&Path>) -> Outcome<Option<PathBuf>> {
   let named = world.given("scripts");
   let Some(named) = named.map_or(Some(None), |path| path.as_text().map(Some)) else {
      refuse!("world: scripts names the scripts manifest by a relative path");
   };

   if named.is_some_and(is_absolute) {
      refuse!("world: scripts names the scripts manifest by a relative path");
   }

   let target = named
      .filter(|path| !path.is_empty())
      .map(|path| (path, resolved(&folder.join(path))));
   let Some(project) = project.map(resolved) else {
      return Ok(target.map(|(_, path)| path));
   };

   match target {
      Some((named, target)) if target != project => refuse!(
         "world: scripts names {named}, but the game's project.json names {} in another folder; they must be the \
          same file",
         project.file_name().unwrap_or_default().display()
      ),
      _ => Ok(Some(project)),
   }
}

/// Why scripts give no names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptProblem {
   /// The manifest cannot be read.
   Unreadable(String),
   /// They do not compile: the first error.
   Broken(String),
}

/// The names of the world's scripts, from their compile. Scripts that do not compile are refused.
pub fn script_names(manifest: Option<&Path>) -> Outcome<ScriptNames> {
   let Some(manifest) = manifest else {
      return Ok(ScriptNames::default());
   };
   names_of_scripts(manifest).map_err(|problem| {
      StudioError::new(match problem {
         ScriptProblem::Unreadable(why) => {
            format!("world scripts: cannot read {}: {why}", manifest.display())
         }
         ScriptProblem::Broken(error) => format!(
            "world scripts: {} does not compile ({error}); fix the scripts first",
            file_name(manifest)
         ),
      })
   })
}

/// The names a scripts manifest gives, from its compile.
pub fn names_of_scripts(manifest: &Path) -> Result<ScriptNames, ScriptProblem> {
   let compiled = default_page()
      .and_then(|page| script::compile_file(manifest, &HashMap::new(), page, None))
      .map_err(|e| ScriptProblem::Unreadable(e.message().to_string()))?;

   if let Some(error) = compiled.errors().next() {
      return Err(ScriptProblem::Broken(error.to_string()));
   }

   let bank = compiled.bank.unwrap_or_default();
   let declared = compiled.declarations;
   let variables = declared
      .variables
      .iter()
      .enumerate()
      .map(|(id, (name, variable))| {
         let name_of = VariableName {
            id: id as i64,
            lowest: variable.value.lowest,
            highest: variable.value.highest,
         };
         (name.clone(), name_of)
      });
   Ok(ScriptNames {
      scripts: Some(numbered(declared.scripts.keys())),
      flags: numbered(bank.flag_names.iter()),
      variables: variables.collect(),
      source: file_name(manifest),
      uses_self: bank.uses_self,
      waiting: bank.waiting,
   })
}

fn numbered<'a>(names: impl Iterator<Item = &'a String>) -> HashMap<String, i64> {
   names.zip(0..).map(|(name, id)| (name.clone(), id)).collect()
}

/// The placeholders and terms the scripts manifest declares for other texts of the field, or nothing without any.
pub fn field_placeholders(manifest: Option<&Path>) -> Outcome<Option<FieldPlaceholders>> {
   let Some(path) = manifest else {
      return Ok(None);
   };
   let about = |e: StudioError| StudioError::new(format!("world scripts: {}", e.message()));
   let manifest = load(path)
      .map_err(|e| StudioError::new(format!("cannot read {}: {}", path.display(), e.message())))
      .map_err(about)?;

   if !manifest.has("placeholders") {
      return Ok(None);
   }

   let folder = path.parent().unwrap_or(Path::new(""));
   let roles = named_record_roles(&manifest, folder).map_err(about)?;
   FieldPlaceholders::new(&manifest, default_page()?, roles)
      .map(Some)
      .map_err(about)
}

/// The items of the world's battle data in the order of their numbers, or nothing without one.
pub fn item_names(world: &Json, folder: &Path) -> Outcome<Option<Vec<Option<String>>>> {
   let Some(path) = world.text("battle") else {
      return Ok(None);
   };
   let path = folder.join(path);
   let (battle, _) = read_battle(&path).map_err(|e| {
      StudioError::new(format!(
         "world plots: cannot read battle manifest {}: {}",
         path.display(),
         e.message()
      ))
   })?;
   Ok(Some(names_of(&battle, "items")))
}

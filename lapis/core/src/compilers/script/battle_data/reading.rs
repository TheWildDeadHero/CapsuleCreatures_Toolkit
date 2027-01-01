//! Reads the two manifests of a battle: its content and the structure it names.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::super::manifest_paths::resolved;
use super::super::super::manifests::strip;
use super::super::super::text_encoder::system_reason;
use super::keys::{self, BATTLE_KEYS, BATTLE_SCHEMA, STRUCTURE_KEY, STRUCTURE_KEYS, STRUCTURE_SCHEMA};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json};
use crate::refuse;

/// The key of the plugins' data.
const EXTENSION_KEY: &str = "ext";

/// The lists of the content manifest whose entries may have plugins' data.
const EXTENDED_LISTS: [&str; 5] = ["species", "moves", "items", "parties", "presenters"];

/// The usual names of the two manifests.
const USUAL_FILES: (&str, &str) = ("battle.json", "structure.json");

/// The command that parts a manifest of the older form.
const MIGRATION_COMMAND: &str = "python3 tools/battle_split.py";

/// Reads a battle manifest and the structure it names into one object, without the plugins' data; the second value
/// is the structure's path.
pub fn read_battle(path: &Path) -> Outcome<(Json, PathBuf)> {
   let path = resolved(path);
   let at = file_name(&path);
   let battle = read(&path)?;

   if battle.text("schema") != Some(BATTLE_SCHEMA) {
      refuse!("{at}: schema must be {BATTLE_SCHEMA}");
   }

   refuse_retired(&battle, &at)?;
   let structure_path = structure_path(&battle, &path)?;
   let structure_file = file_name(&structure_path);
   let moved = present(&battle, &STRUCTURE_KEYS);

   if !moved.is_empty() {
      refuse!(
         "{at}: {} belong(s) in the structure manifest {} ({STRUCTURE_SCHEMA})",
         moved.join(", "),
         file_name(Path::new(battle.text(STRUCTURE_KEY).unwrap_or_default()))
      );
   }

   let mut merged = battle.clone();
   merged.remove(EXTENSION_KEY);
   keys::check(Some(&merged), &BATTLE_KEYS, &at)?;
   let structure = read(&structure_path)?;

   if structure.text("schema") != Some(STRUCTURE_SCHEMA) {
      refuse!("{structure_file}: schema must be {STRUCTURE_SCHEMA}");
   }

   refuse_retired(&structure, &structure_file)?;
   let content = present(&structure, &BATTLE_KEYS[1..]);

   if !content.is_empty() {
      refuse!(
         "{structure_file}: {} belong(s) in the battle manifest {at} ({BATTLE_SCHEMA})",
         content.join(", ")
      );
   }

   let allowed: Vec<&str> = STRUCTURE_KEYS.into_iter().chain(["schema"]).collect();
   keys::check(Some(&structure), &allowed, &structure_file)?;

   for (key, value) in structure.as_object().into_iter().flatten() {
      if key != "schema" {
         merged.set(key, value.clone());
      }
   }

   for list in EXTENDED_LISTS {
      for entry in merged.list_mut(list).into_iter().flatten() {
         entry.remove(EXTENSION_KEY);
      }
   }

   Ok((merged, structure_path))
}

/// The last part of a path.
pub fn file_name(path: &Path) -> String {
   path
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_default()
}

fn read(path: &Path) -> Outcome<Json> {
   let shown = path.display();
   let text = fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{shown}: cannot read ({})", system_reason(&e))))?;
   let data = json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: invalid JSON ({e})")))?;
   Ok(strip(&data))
}

fn present<'a>(manifest: &Json, keys: &[&'a str]) -> Vec<&'a str> {
   keys.iter().copied().filter(|key| manifest.has(key)).collect()
}

fn refuse_retired(manifest: &Json, at: &str) -> Outcome<()> {
   if manifest.has("stage_names") {
      refuse!(
         "{at}: stage_names is gone: each stage of \"stages\" has its \"label\" (and its name, kind, range and table)"
      );
   }

   Ok(())
}

fn structure_path(battle: &Json, path: &Path) -> Outcome<PathBuf> {
   let at = file_name(path);
   let named = battle.text(STRUCTURE_KEY).filter(|name| !name.is_empty());

   if let Some(name) = named {
      return Ok(resolved(&path.with_file_name("").join(name)));
   }

   let inline = present(battle, &STRUCTURE_KEYS);

   if battle.given(STRUCTURE_KEY).is_none() && !inline.is_empty() {
      let stem = path.file_stem().unwrap_or_default().to_string_lossy();
      let target = if at == USUAL_FILES.0 {
         USUAL_FILES.1.to_string()
      } else {
         format!("{stem}.{}", USUAL_FILES.1)
      };
      refuse!(
         "{at}: the battle structure ({}) moved to its own manifest, {STRUCTURE_SCHEMA}; split this file with \
          `{MIGRATION_COMMAND} {}` (it writes {target} and names it under \"{STRUCTURE_KEY}\")",
         inline.join(", "),
         path.display()
      );
   }

   refuse!("{at}: {STRUCTURE_KEY} must name a {STRUCTURE_SCHEMA} file")
}

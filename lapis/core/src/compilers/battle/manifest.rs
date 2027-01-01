//! The two manifests of a battle: the content (`capsule.battle/1`) names its structure (`capsule.structure/1`) and
//! its ruleset. The compilers see both as one.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::common::check_keys;
use crate::compilers::manifest_paths::resolved;
use crate::compilers::manifests::strip;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, JsonObject, repr};
use crate::refuse;

/// Schema of a battle's content.
pub const BATTLE_SCHEMA: &str = "capsule.battle/1";

/// Schema of a battle's structure.
pub const STRUCTURE_SCHEMA: &str = "capsule.structure/1";

/// The key that names the structure.
pub const STRUCTURE_KEY: &str = "structure";

/// The key that names the ruleset.
pub const RULESET_KEY: &str = "ruleset";

/// The structure's file when the battle has the usual name.
pub const DEFAULT_STRUCTURE_FILE: &str = "structure.json";

/// The usual name of a battle's file.
pub const DEFAULT_BATTLE_FILE: &str = "battle.json";

/// Ends the structure's name when the battle has another name.
pub const STRUCTURE_SUFFIX: &str = ".structure.json";

/// The key that states a manifest's schema.
const SCHEMA_KEY: &str = "schema";

/// The key of a battle's name.
const ID_KEY: &str = "id";

/// The key of plugins' connector blocks.
const EXTENSION_KEY: &str = "ext";

/// The lists whose entries can have connector blocks.
const EXTENDED_LISTS: [&str; 5] = ["species", "moves", "items", "parties", "presenters"];

/// Splits a battle of the old single form.
const MIGRATION_COMMAND: &str = "python3 tools/battle_split.py";

/// The keys of a structure manifest besides its schema.
pub const STRUCTURE_KEYS: [&str; 44] = [
   "monster_layout",
   "stats",
   "stages",
   "rules",
   "chart",
   "categories",
   "statuses",
   "volatiles",
   "weathers",
   "side_conditions",
   "field_conditions",
   "move_flags",
   "tags",
   "growth",
   "formats",
   "turn",
   "learn",
   "exp_policy",
   "generation",
   "terms",
   "resources",
   "category_by_type",
   "passive_slots",
   "species_fields",
   "hit_category_by_type",
   "pockets",
   "delayed_hits",
   "recruit",
   "storage",
   "transformation",
   "training",
   "weather_suppress_tag",
   "lead",
   "field_effects",
   "field_actions",
   "step_effects",
   "combine_methods",
   "eggs",
   "nursery",
   "nurseries",
   "calls",
   "transfer_eggs",
   "unowned_item_roll",
   "battle_context",
];

/// The keys of a battle manifest.
pub const BATTLE_KEYS: [&str; 18] = [
   SCHEMA_KEY,
   ID_KEY,
   RULESET_KEY,
   STRUCTURE_KEY,
   "types",
   "moves",
   "passives",
   "items",
   "traits",
   "species",
   "presenters",
   "parties",
   "messages",
   "effects",
   "texts",
   "cues",
   "shops",
   "ai_profiles",
];

/// Keys that are gone, with what to write now.
const RETIRED_KEYS: [(&str, &str); 1] = [(
   "stage_names",
   "stage_names is gone: each stage of \"stages\" has its \"label\" (and its name, kind, range and table)",
)];

/// Unsaved data that stands for files, by [`resolved`] path. A `.ceffect` file's is a text.
pub type Sources<'a> = HashMap<PathBuf, &'a Json>;

/// Both manifests of a battle, without editor data.
pub struct Parts {
   /// The battle manifest.
   pub battle: Json,
   /// The structure manifest.
   pub structure: Json,
   /// The structure's file.
   pub structure_path: PathBuf,
}

/// Whether a key belongs to the structure manifest.
pub fn is_structure_key(key: &str) -> bool {
   STRUCTURE_KEYS.contains(&key)
}

/// A file's name.
pub fn file_name(path: &Path) -> String {
   path
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_default()
}

/// The structure file a battle of a name gets.
pub fn structure_file_for(battle_name: &str) -> String {
   if battle_name == DEFAULT_BATTLE_FILE {
      return DEFAULT_STRUCTURE_FILE.to_string();
   }

   let stem = Path::new(battle_name).file_stem().unwrap_or_default();
   format!("{}{STRUCTURE_SUFFIX}", stem.to_string_lossy())
}

/// What the system says about a file it cannot read, without its error number.
pub fn system_reason(problem: &std::io::Error) -> String {
   let text = problem.to_string();
   text
      .split_once(" (os error")
      .map_or(text.as_str(), |(reason, _)| reason)
      .to_string()
}

/// Reads a manifest, or takes its unsaved data, without editor data.
pub fn read_json(path: &Path, sources: &Sources<'_>) -> Outcome<Json> {
   if let Some(unsaved) = sources.get(path) {
      return Ok(strip(unsaved));
   }

   read_file(path).map(|data| strip(&data))
}

/// Reads a manifest as it is.
fn read_file(path: &Path) -> Outcome<Json> {
   let shown = path.display();
   let text = fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{shown}: cannot read ({})", system_reason(&e))))?;
   json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: invalid JSON ({e})")))
}

fn check_retired(data: &Json, at: &str) -> Outcome<()> {
   match RETIRED_KEYS.iter().find(|(key, _)| data.has(key)) {
      Some((_, why)) => refuse!("{at}: {why}"),
      None => Ok(()),
   }
}

/// The keys of a list that a manifest has, with commas between them.
fn present(data: &Json, keys: &[&str]) -> String {
   let found: Vec<&str> = keys.iter().copied().filter(|key| data.has(key)).collect();
   found.join(", ")
}

/// The structure file a battle names.
pub fn structure_path_of(battle: &Json, battle_path: &Path) -> Outcome<PathBuf> {
   let at = file_name(battle_path);

   if let Some(name) = battle.text(STRUCTURE_KEY).filter(|name| !name.is_empty()) {
      let folder = battle_path.parent().unwrap_or(Path::new(""));
      return Ok(resolved(&folder.join(name)));
   }

   let inline = present(battle, &STRUCTURE_KEYS);

   if battle.given(STRUCTURE_KEY).is_none() && !inline.is_empty() {
      refuse!(
         "{at}: the battle structure ({inline}) moved to its own manifest, {STRUCTURE_SCHEMA}; split this file with \
          `{MIGRATION_COMMAND} {}` (it writes {} and names it under \"{STRUCTURE_KEY}\")",
         battle_path.display(),
         structure_file_for(&at)
      );
   }

   refuse!("{at}: {STRUCTURE_KEY} must name a {STRUCTURE_SCHEMA} file")
}

/// Reads both manifests and checks that each holds its own keys only.
pub fn read_parts(path: &Path, sources: &Sources<'_>) -> Outcome<Parts> {
   let path = resolved(path);
   let at = file_name(&path);
   let battle = read_json(&path, sources)?;

   if battle.text(SCHEMA_KEY) != Some(BATTLE_SCHEMA) {
      refuse!("{at}: schema must be {BATTLE_SCHEMA}");
   }

   check_retired(&battle, &at)?;
   let structure_path = structure_path_of(&battle, &path)?;
   let structure_name = file_name(&structure_path);
   let moved = present(&battle, &STRUCTURE_KEYS);

   if !moved.is_empty() {
      let named = Path::new(battle.text(STRUCTURE_KEY).unwrap_or_default());
      refuse!(
         "{at}: {moved} belong(s) in the structure manifest {} ({STRUCTURE_SCHEMA})",
         file_name(named)
      );
   }

   let mut known = BATTLE_KEYS.to_vec();
   known.push(EXTENSION_KEY);
   check_keys(&battle, &known, &at)?;
   let structure = read_json(&structure_path, sources)?;

   if structure.text(SCHEMA_KEY) != Some(STRUCTURE_SCHEMA) {
      refuse!("{structure_name}: schema must be {STRUCTURE_SCHEMA}");
   }

   check_retired(&structure, &structure_name)?;
   let content = present(&structure, &BATTLE_KEYS[1..]);

   if !content.is_empty() {
      refuse!("{structure_name}: {content} belong(s) in the battle manifest {at} ({BATTLE_SCHEMA})");
   }

   let mut allowed = vec![SCHEMA_KEY];
   allowed.extend(STRUCTURE_KEYS);
   check_keys(&structure, &allowed, &structure_name)?;
   Ok(Parts {
      battle,
      structure,
      structure_path,
   })
}

/// Both manifests as one: the battle's keys and the structure's.
pub fn merge(mut battle: Json, structure: Json) -> Json {
   if let Json::Object(entries) = structure {
      for (key, value) in entries.into_iter().filter(|(key, _)| key != SCHEMA_KEY) {
         battle.set(&key, value);
      }
   }

   battle
}

/// A battle without its plugins' connector blocks, which are checked on their own.
pub fn without_extensions(mut battle: Json) -> Json {
   battle.remove(EXTENSION_KEY);

   for list in EXTENDED_LISTS {
      for entry in battle.list_mut(list).into_iter().flatten() {
         entry.remove(EXTENSION_KEY);
      }
   }

   battle
}

/// Splits a battle of the old single form into its two manifests.
pub fn split_manifest(merged: &Json, structure_name: &str) -> Outcome<(Json, Json)> {
   let entries = match merged.as_object() {
      Some(entries) if merged.text(SCHEMA_KEY) == Some(BATTLE_SCHEMA) => entries,
      _ => refuse!("schema must be {BATTLE_SCHEMA}"),
   };

   if let Some(named) = merged.get(STRUCTURE_KEY) {
      refuse!("already split: it names the structure manifest {}", repr(named));
   }

   let mut battle = JsonObject::new();
   let mut structure = JsonObject::from([(SCHEMA_KEY.to_string(), STRUCTURE_SCHEMA.into())]);
   let after = [RULESET_KEY, ID_KEY].into_iter().find(|key| merged.has(key));

   for (key, value) in entries {
      if is_structure_key(key) {
         structure.insert(key.clone(), value.clone());
         continue;
      }

      battle.insert(key.clone(), value.clone());

      if after == Some(key.as_str()) {
         battle.insert(STRUCTURE_KEY.to_string(), structure_name.into());
      }
   }

   battle
      .entry(STRUCTURE_KEY.to_string())
      .or_insert_with(|| structure_name.into());
   Ok((Json::Object(battle), Json::Object(structure)))
}

/// A battle's saved data as one manifest, editor data included.
pub fn view_of(path: &Path) -> Outcome<Json> {
   let path = resolved(path);
   let battle = read_file(&path)?;
   let structure = read_file(&structure_path_of(&battle, &path)?)?;
   Ok(merge(battle, structure))
}

/// Takes one manifest apart again: the battle's data and the structure's, each with its file.
pub fn parts_of(path: &Path, view: &Json) -> Outcome<[(PathBuf, Json); 2]> {
   let path = resolved(path);
   let mut battle = JsonObject::new();
   let mut structure = JsonObject::from([(SCHEMA_KEY.to_string(), STRUCTURE_SCHEMA.into())]);

   for (key, value) in view.as_object().into_iter().flatten() {
      let part = if is_structure_key(key) {
         &mut structure
      } else {
         &mut battle
      };
      part.insert(key.clone(), value.clone());
   }

   let battle = Json::Object(battle);
   let structure_path = structure_path_of(&battle, &path)?;
   Ok([(path, battle), (structure_path, Json::Object(structure))])
}

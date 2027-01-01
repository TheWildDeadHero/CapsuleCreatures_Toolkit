//! The sounds a game has for its doors: sound assets, and constants of its scripts.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::documents::Document;
use crate::json::{self, Json, plain, repr};
use crate::worlds::door_bindings::nearby;
use crate::worlds::game_file::named_by_game;

/// What the keys of sounds begin with.
pub const SOUND_PREFIX: &str = "sound:";

/// The name of a world near an asset manifest that no project names.
const WORLD_FILE: &str = "world.json";

/// The word a script declares a constant with.
const CONSTANT_WORD: &str = "const";

/// The sounds of a game.
#[derive(Clone, Debug, Default)]
pub struct KnownSounds {
   /// Their keys.
   pub keys: BTreeSet<String>,
   /// The scripts manifest whose constants are among them.
   pub scripts: Option<PathBuf>,
}

/// The worlds an asset manifest's doors may stand in: its game's, or those near it.
pub fn worlds_near(document: &Document) -> Vec<PathBuf> {
   match named_by_game(document.path(), "maps") {
      Some(world) => vec![world],
      None => nearby(document.path(), WORLD_FILE),
   }
}

/// The scripts manifest of the game an asset manifest belongs to.
fn scripts_manifest(document: &Document) -> Option<PathBuf> {
   named_by_game(document.path(), "scripts").or_else(|| {
      worlds_near(document).into_iter().find_map(|world| {
         let data = json::load(&world).ok()?;
         let scripts = world.parent()?.join(data.text("scripts")?);
         scripts
            .is_file()
            .then(|| crate::compilers::manifest_paths::resolved(&scripts))
      })
   })
}

/// The names of the constants a script declares.
fn constants(script: &str) -> impl Iterator<Item = &str> {
   script.split('\n').filter_map(|line| {
      let is_space = |c: char| c == ' ' || c == '\t';
      let rest = line.trim_start_matches(is_space).strip_prefix(CONSTANT_WORD)?;
      let name = rest.trim_start_matches(is_space);
      let end = name
         .find(|c: char| !c.is_alphanumeric() && c != '_')
         .unwrap_or(name.len());
      let (name, after) = name.split_at(end);
      let begins_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
      let is_constant =
         rest.starts_with(is_space) && begins_well && after.trim_start_matches(is_space).starts_with('=');
      is_constant.then_some(name)
   })
}

/// The sounds of the game an asset manifest belongs to.
pub fn known_sounds(document: &Document) -> KnownSounds {
   let mut known = KnownSounds {
      keys: BTreeSet::new(),
      scripts: scripts_manifest(document),
   };

   for asset in document.data().entries("assets") {
      let key = asset.get("key").map(plain).unwrap_or_default();

      if key.starts_with(SOUND_PREFIX) {
         known.keys.insert(key);
      }
   }

   if let Some(manifest) = &known.scripts {
      let data = json::load(manifest).unwrap_or_default();

      for source in data.entries("sources") {
         let path = manifest.with_file_name("").join(plain(source));
         let script = std::fs::read_to_string(path).unwrap_or_default();
         known
            .keys
            .extend(constants(&script).map(|name| format!("{SOUND_PREFIX}{name}")));
      }
   }

   known
}

/// What is wrong with a door's sounds.
pub fn problems(door: &Json, known: &KnownSounds) -> Vec<String> {
   let sounds = door.get("sounds").and_then(Json::as_object);
   let key = plain(door.get("key").unwrap_or(&Json::Null));
   let looked = if known.scripts.is_some() {
      "a sound asset or a scripts constant"
   } else {
      "a sound asset (no scripts manifest found near the manifest)"
   };
   let mut sounds: Vec<(&String, &Json)> = sounds.into_iter().flatten().collect();
   sounds.sort_by_key(|(which, _)| *which);
   let problems = sounds.into_iter().filter_map(|(which, sound)| {
      let Some(name) = sound.as_text().filter(|name| name.starts_with(SOUND_PREFIX)) else {
         return Some(format!(
            "warning: {key} {which} sound {} is no sound key ({SOUND_PREFIX}NAME)",
            repr(sound)
         ));
      };
      let is_known = known.keys.contains(name);
      (!is_known)
         .then(|| format!("warning: {key} {which} sound {name}: the game has no such sound ({looked})"))
   });
   problems.collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn finds_the_constants_of_a_script() {
      let script = "const DOOR = 3\n  const\tBELL=4\n// const NO = 1\nconstant X = 2\nconst 1A = 2\nconst Y";
      assert_eq!(constants(script).collect::<Vec<_>>(), ["DOOR", "BELL"]);
   }
}

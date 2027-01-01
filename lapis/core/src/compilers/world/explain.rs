//! Where every map of a world with a tree is, and what its rules resolve to.

use std::path::Path;

use indexmap::IndexMap;

use super::tree::{self, ResolvedRules};
use super::{EXTENSION_KEY, Sources, listed_files};
use crate::compilers::manifest_paths::resolved;
use crate::error::Outcome;
use crate::json::repr_text;

/// A map's place in the tree, and its rules.
pub struct ExplainedMap {
   /// Its world.
   pub world: String,
   /// Its region.
   pub region: String,
   /// Its subregion.
   pub subregion: String,
   /// Every rule it resolves to, with where the value comes from.
   pub rules: ResolvedRules,
}

/// Every map of a world by name; nothing for a world without a tree.
pub fn explain(file: &Path, sources: &Sources) -> Outcome<Option<IndexMap<String, ExplainedMap>>> {
   let file = resolved(file);
   let mut world = (*sources.load(&file, "world")?).clone();
   world.remove(EXTENSION_KEY);
   let paths = listed_files(&world, "maps", file.parent().unwrap_or(Path::new("")))?;
   let names: Vec<String> = paths.keys().cloned().collect();
   let Some(tree) = tree::load(&world, &names)? else {
      return Ok(None);
   };
   let mut maps = IndexMap::new();

   for (name, path) in paths {
      let manifest = sources.load(&path, &format!("map {}", repr_text(&name)))?;
      let rules = tree.checked_rules(&name, &manifest)?;

      // With a checked tree every map is in a subregion.
      if let [subregion, region, world] = tree.chain(&name)[..] {
         let explained = ExplainedMap {
            world: world.name.clone(),
            region: region.name.clone(),
            subregion: subregion.name.clone(),
            rules,
         };
         maps.insert(name, explained);
      }
   }

   Ok(Some(maps))
}

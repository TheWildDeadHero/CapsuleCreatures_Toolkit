//! The random generators a bench can be built with: the engine's own, and the ones the reference repository declares.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::DEFAULT_GENERATOR;
use super::scenario_checks::is_generator_name;
use crate::battle::data_templates::reference_rules;
use crate::compilers::manifest_paths::resolved;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, plain, repr, repr_text};
use crate::refuse;

/// Schema of a manifest that declares generators.
const GENERATORS_SCHEMA: &str = "capsule.generators/1";

/// The reference repository's folder and file with its generators.
const COMPATIBILITY_FOLDER: &str = "compat";
const GENERATORS_FILE: &str = "generators.json";

/// The keys of the manifest and of a generator in it.
const MANIFEST_KEYS: [&str; 2] = ["schema", "generators"];
const GENERATOR_KEYS: [&str; 3] = ["name", "source", "description"];

/// A generator a bench can be built with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generator {
   /// Its name.
   pub name: String,
   /// Its source file; the engine's own has none.
   pub source: Option<PathBuf>,
}

/// The engine's own generator.
fn own_generator() -> Generator {
   Generator {
      name: DEFAULT_GENERATOR.to_string(),
      source: None,
   }
}

fn has_only(entry: &Json, keys: &[&str]) -> bool {
   entry
      .as_object()
      .is_some_and(|entries| entries.keys().all(|key| keys.contains(&key.as_str())))
}

/// Reads a manifest of generators.
pub fn load_generators(path: &Path) -> Outcome<Vec<Generator>> {
   let shown = path.display();
   let text = fs::read_to_string(path)
      .map_err(|e| StudioError::new(format!("{shown}: cannot read ({})", system_message(&e, path))))?;
   let data =
      json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: cannot read ({})", e.message())))?;
   let listed = match data.get("generators") {
      None => Some(&[][..]),
      Some(generators) => generators.as_array().map(Vec::as_slice),
   };
   let is_manifest = data.text("schema") == Some(GENERATORS_SCHEMA) && has_only(&data, &MANIFEST_KEYS);
   let Some(listed) = listed.filter(|_| is_manifest) else {
      refuse!("{shown}: a {GENERATORS_SCHEMA} manifest {{schema, generators}}");
   };
   let file = path.file_name().unwrap_or_default().to_string_lossy();
   let mut taken = BTreeSet::new();
   let mut found = Vec::new();

   for (index, entry) in listed.iter().enumerate() {
      let place = format!("{file}: generators[{index}]");
      let (Some(name), Some(source), true) = (
         entry.get("name"),
         entry.get("source"),
         has_only(entry, &GENERATOR_KEYS),
      ) else {
         refuse!("{place}: {{name, source, description}}");
      };
      let is_new =
         |name: &&str| is_generator_name(name) && *name != DEFAULT_GENERATOR && !taken.contains(*name);
      let Some(own) = name.as_text().filter(is_new) else {
         refuse!(
            "{place}.name: a new lower-case identifier (not {}), got {}",
            repr_text(DEFAULT_GENERATOR),
            repr(name)
         );
      };
      let code = resolved(&path.with_file_name("").join(plain(source)));

      if !code.is_file() {
         refuse!("{place}.source: {} does not exist", plain(source));
      }

      taken.insert(own.to_string());
      found.push(Generator {
         name: own.to_string(),
         source: Some(code),
      });
   }

   Ok(found)
}

/// Every generator a bench can be built with, the engine's own first.
pub fn generators() -> Outcome<Vec<Generator>> {
   let manifest = reference_rules().map(|rules| rules.join(COMPATIBILITY_FOLDER).join(GENERATORS_FILE));
   let mut found = vec![own_generator()];

   if let Some(manifest) = manifest.filter(|manifest| manifest.is_file()) {
      found.extend(load_generators(&manifest)?);
   }

   Ok(found)
}

/// Every generator, or only the engine's own and the problem when the reference repository's manifest is broken.
pub fn usable_generators() -> (Vec<Generator>, Option<String>) {
   match generators() {
      Ok(found) => (found, None),
      Err(problem) => (vec![own_generator()], Some(problem.message().to_string())),
   }
}

/// The generator with a name. The engine's own is found without the reference repository's manifest.
pub fn generator(name: &str) -> Outcome<Generator> {
   if name == DEFAULT_GENERATOR {
      return Ok(own_generator());
   }

   let found = generators()?;

   match found.iter().find(|own| own.name == name) {
      Some(generator) => Ok(generator.clone()),
      None => {
         let names: Vec<&str> = found.iter().map(|own| own.name.as_str()).collect();
         refuse!(
            "unknown generator {} (available: {}; the reference repo declares its generators in \
             {COMPATIBILITY_FOLDER}/{GENERATORS_FILE})",
            repr_text(name),
            names.join(", ")
         )
      }
   }
}

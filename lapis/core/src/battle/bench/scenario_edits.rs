//! Changes of a scenario: its former keys, the texts of effect logic, and the transcript it expects.

use std::fs;
use std::path::PathBuf;

use super::SCENARIO_SCHEMA;
use super::scenario_checks::{OWNER_TEXTS_KEY, RETIRED_POKE_KEYS};
use crate::battle::project::BattleProject;
use crate::battle::scenario_names::SCENARIO_SUFFIX;
use crate::documents::DocumentRef;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, JsonObject};
use crate::python_text::plain_line_ends;

/// How the name of an expected transcript ends.
const EXPECTED_SUFFIX: &str = ".expected.txt";

/// Key of the expected transcript's file.
const EXPECT_KEY: &str = "expect";

/// The label of the step that moves former keys to their new names.
pub const MIGRATE_LABEL: &str = "Migrate bench scenarios";

/// The former keys the pokes of a scenario still have, as "pokes[0].status_turns".
pub fn retired_keys(scenario: &Json) -> Vec<String> {
   let pokes = scenario.entries("pokes").iter().enumerate();
   pokes
      .flat_map(|(index, poke)| {
         let old = RETIRED_POKE_KEYS.iter().filter(|(old, _)| poke.has(old));
         old.map(move |(old, _)| format!("pokes[{index}].{old}"))
      })
      .collect()
}

/// Gives the former keys of a scenario's pokes their new names. A poke with both keeps the new one.
pub fn migrate_scenario(scenario: &mut Json) -> Vec<String> {
   let mut done = Vec::new();

   for (index, poke) in scenario.list_mut("pokes").into_iter().flatten().enumerate() {
      let Some(entries) = poke.as_object_mut() else {
         continue;
      };

      for (old, new) in RETIRED_POKE_KEYS {
         if !entries.contains_key(old) {
            continue;
         }

         let has_new = entries.contains_key(new);
         let renamed: JsonObject = std::mem::take(entries)
            .into_iter()
            .filter(|(key, _)| !has_new || key != old)
            .map(|(key, value)| (if key == old { new.to_string() } else { key }, value))
            .collect();
         *entries = renamed;
         done.push(format!("pokes[{index}].{old} -> {new}"));
      }
   }

   done
}

/// Whether a scenario's transcript shows the texts of effect logic.
pub fn shows_owner_texts(scenario: &Json) -> bool {
   scenario.get(OWNER_TEXTS_KEY) == Some(&Json::Bool(true))
}

/// Lets a scenario's transcript show the texts of effect logic, or not. Gives whether that changed something.
pub fn show_owner_texts(scenario: &mut Json, is_shown: bool) -> bool {
   if shows_owner_texts(scenario) == is_shown {
      return false;
   }

   if is_shown {
      scenario.set(OWNER_TEXTS_KEY, true);
   } else {
      scenario.remove(OWNER_TEXTS_KEY);
   }

   true
}

/// Replaces what a scenario says; its schema stays. Gives whether that changed something.
pub fn set_scenario(document: &DocumentRef, label: &str, mut data: Json) -> Outcome<bool> {
   data.set("schema", SCENARIO_SCHEMA);

   if data == *document.data() {
      return Ok(false);
   }

   document.edit(label, |own| {
      *own = data;
      Ok(true)
   })
}

/// The file of the transcript a scenario expects.
pub fn expected_path(scenario: &DocumentRef) -> Option<PathBuf> {
   let data = scenario.data();
   Some(scenario.path().parent()?.join(data.text(EXPECT_KEY)?))
}

/// The transcript a scenario expects; nothing when it names none or the file is missing.
pub fn expected_text(scenario: &DocumentRef) -> Outcome<Option<String>> {
   let Some(path) = expected_path(scenario).filter(|path| path.is_file()) else {
      return Ok(None);
   };
   let text = fs::read_to_string(&path).map_err(|e| StudioError::new(system_message(&e, &path)))?;
   Ok(Some(plain_line_ends(&text)))
}

/// Saves a transcript as the one a scenario expects: in the file it names, or beside it. The scenario is saved too.
pub fn save_expected(scenario: &DocumentRef, transcript: &str) -> Outcome<PathBuf> {
   let named = scenario.data().text(EXPECT_KEY).map(str::to_string);
   let file = named.clone().unwrap_or_else(|| {
      let name = scenario
         .path()
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();
      let stem = name.strip_suffix(SCENARIO_SUFFIX).unwrap_or(&name);
      format!("{stem}{EXPECTED_SUFFIX}")
   });
   let path = scenario.path().with_file_name(&file);
   let failed = |e: std::io::Error| StudioError::new(system_message(&e, &path));

   if let Some(folder) = path.parent() {
      fs::create_dir_all(folder).map_err(failed)?;
   }

   fs::write(&path, transcript).map_err(failed)?;

   if named.is_none() {
      scenario.edit("Save as expected", |data| {
         data.set(EXPECT_KEY, file.as_str());
         Ok(())
      })?;
   }

   if scenario.is_dirty() {
      scenario.save()?;
   }

   Ok(path)
}

impl BattleProject {
   /// The scenarios with former keys, by their names.
   pub fn scenarios_to_migrate(&self) -> Vec<String> {
      let scenarios = self.scenarios_where(|data| !retired_keys(data).is_empty());
      scenarios
         .iter()
         .map(|scenario| self.relative_name(scenario.path()))
         .collect()
   }

   /// Gives the former keys of every scenario their new names, as one step. Gives the places.
   pub fn migrate_scenarios(&self) -> Outcome<Vec<String>> {
      let scenarios = self.scenarios_where(|data| !retired_keys(data).is_empty());
      crate::documents::group(|| {
         let mut found = Vec::new();

         for scenario in scenarios {
            let name = self.relative_name(scenario.path());
            let places = scenario.edit(MIGRATE_LABEL, |data| Ok(migrate_scenario(data)))?;
            found.extend(places.into_iter().map(|place| format!("{name}: {place}")));
         }

         Ok(found)
      })
   }
}

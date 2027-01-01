//! The names a bench scenario takes from the battle: each has its place and the list it belongs to.

use std::fs;
use std::path::{Path, PathBuf};

use super::bench::SCENARIO_SCHEMA;
use super::game_files::game_folder;
use super::project::BattleProject;
use crate::compilers::manifest_paths::resolved;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{self, Json, JsonObject};

/// The folder of a game with its scenarios.
pub(super) const SCENARIO_FOLDER: &str = "bench";

/// How the names of scenario files end.
pub(super) const SCENARIO_SUFFIX: &str = ".json";

/// The lists scenarios take names from.
pub const SCENARIO_LISTS: [&str; 12] = [
   "formats",
   "weathers",
   "parties",
   "species",
   "moves",
   "traits",
   "items",
   "statuses",
   "resources",
   "volatiles",
   "stages",
   "ai_profiles",
];

/// Takes a name's place, its list and the name; gives a name to put there instead.
type Visitor<'a> = dyn FnMut(&str, &'static str, &str) -> Option<String> + 'a;

/// Looks at the text a key holds.
fn visit_value(value: Option<&mut Json>, place: &str, list: &'static str, visit: &mut Visitor<'_>) {
   let new = value
      .as_ref()
      .and_then(|value| visit(place, list, value.as_text()?));

   if let (Some(value), Some(new)) = (value, new) {
      *value = new.into();
   }
}

/// Looks at the keys of an object.
fn visit_keys(table: Option<&mut Json>, place: &str, list: &'static str, visit: &mut Visitor<'_>) {
   let Some(table) = table.and_then(Json::as_object_mut) else {
      return;
   };
   let mut is_changed = false;
   let mut renamed = JsonObject::new();

   for (key, value) in table.iter() {
      let new = visit(&format!("{place}.{key}"), list, key);
      is_changed |= new.is_some();
      renamed.insert(new.unwrap_or_else(|| key.clone()), value.clone());
   }

   if is_changed {
      *table = renamed;
   }
}

/// The objects of a list with their places in it.
fn numbered<'a>(data: &'a mut Json, key: &str) -> impl Iterator<Item = (usize, &'a mut Json)> {
   let entries = data.list_mut(key).into_iter().flatten().enumerate();
   entries.filter(|(_, entry)| entry.as_object().is_some())
}

fn visit_texts(data: &mut Json, key: &str, place: &str, list: &'static str, visit: &mut Visitor<'_>) {
   for (index, value) in data.list_mut(key).into_iter().flatten().enumerate() {
      visit_value(Some(value), &format!("{place}.{key}[{index}]"), list, visit);
   }
}

fn visit_member(member: &mut Json, place: &str, visit: &mut Visitor<'_>) {
   for (key, list) in [
      ("species", "species"),
      ("trait", "traits"),
      ("item", "items"),
      ("status", "statuses"),
   ] {
      visit_value(member.get_mut(key), &format!("{place}.{key}"), list, visit);
   }

   visit_texts(member, "moves", place, "moves", visit);
   visit_keys(
      member.get_mut("resources"),
      &format!("{place}.resources"),
      "resources",
      visit,
   );
}

fn visit_poke(poke: &mut Json, place: &str, visit: &mut Visitor<'_>) {
   for (key, list) in [("status", "statuses"), ("item", "items")] {
      visit_value(poke.get_mut(key), &format!("{place}.{key}"), list, visit);
   }

   visit_texts(poke, "volatiles", place, "volatiles", visit);

   for (key, list) in [
      ("counters", "volatiles"),
      ("stages", "stages"),
      ("resources", "resources"),
   ] {
      visit_keys(poke.get_mut(key), &format!("{place}.{key}"), list, visit);
   }
}

/// Goes through the names of a scenario in order.
pub fn visit_names(scenario: &mut Json, visit: &mut Visitor<'_>) {
   visit_value(scenario.get_mut("format"), "format", "formats", visit);
   let weather = scenario
      .get_mut("field")
      .and_then(|field| field.get_mut("weather"));
   visit_value(weather, "field.weather", "weathers", visit);

   for (index, party) in numbered(scenario, "parties") {
      let place = format!("parties[{index}]");
      visit_value(party.get_mut("data"), &format!("{place}.data"), "parties", visit);
      visit_value(party.get_mut("ai"), &format!("{place}.ai"), "ai_profiles", visit);

      for (index, member) in numbered(party, "members") {
         visit_member(member, &format!("{place}.members[{index}]"), visit);
      }
   }

   for (index, poke) in numbered(scenario, "pokes") {
      visit_poke(poke, &format!("pokes[{index}]"), visit);
   }

   for (turn, choice) in scenario.list_mut("choices").into_iter().flatten().enumerate() {
      let place = format!("choices[{turn}]");

      match choice {
         Json::Array(picks) => {
            for (index, pick) in picks.iter_mut().enumerate() {
               visit_value(
                  pick.get_mut("move"),
                  &format!("{place}[{index}].move"),
                  "moves",
                  visit,
               );
            }
         }
         pick => visit_value(pick.get_mut("move"), &format!("{place}.move"), "moves", visit),
      }
   }
}

/// The scenario files of a battle's game, in the order of their names; a file that cannot be read is one too.
pub fn scenario_files(battle: &Path) -> Vec<PathBuf> {
   let folder = game_folder(battle).join(SCENARIO_FOLDER);
   let is_named = |path: &PathBuf| {
      let name = path
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned();
      name.ends_with(SCENARIO_SUFFIX)
   };
   let is_scenario = |path: &PathBuf| {
      let data = fs::read_to_string(path)
         .ok()
         .and_then(|text| json::parse(&text).ok());
      data.is_none_or(|data| data.text("schema") == Some(SCENARIO_SCHEMA))
   };
   let files = fs::read_dir(folder).into_iter().flatten().flatten();
   let mut files: Vec<PathBuf> = files
      .map(|file| file.path())
      .filter(is_named)
      .filter(is_scenario)
      .collect();
   files.sort();
   files
}

impl BattleProject {
   /// A file's path from the game's folder, or its full path outside it.
   pub fn relative_name(&self, path: &Path) -> String {
      let file = resolved(path);
      let folder = resolved(&game_folder(self.battle().path()));
      file
         .strip_prefix(&folder)
         .unwrap_or(&file)
         .to_string_lossy()
         .into_owned()
   }

   /// The scenarios of the game whose data fits; they are opened.
   pub(super) fn scenarios_where(&self, fits: impl Fn(&Json) -> bool) -> Vec<DocumentRef> {
      let mut paths = scenario_files(self.battle().path());

      for open in self.open_scenarios() {
         if !paths.iter().any(|path| path == open.path()) {
            paths.push(open.path().to_path_buf());
         }
      }

      let mut files = Vec::new();

      for path in paths {
         let file = resolved(&path);
         let open = self.open_scenarios().into_iter().find(|open| open.path() == file);
         let is_wanted = match open {
            Some(open) => fits(&open.data()),
            None => json::load(&file).is_ok_and(|data| fits(&data)),
         };

         if is_wanted && !files.contains(&file) {
            files.push(file);
         }
      }

      files.iter().filter_map(|file| self.scenario(file).ok()).collect()
   }

   /// Lets the game's scenarios follow a rename in a list of the battle, inside a step of it. Gives the places.
   pub fn follow_in_scenarios(&self, list: &str, old: &str, new: &str, label: &str) -> Outcome<Vec<String>> {
      if !SCENARIO_LISTS.contains(&list) || old == new {
         return Ok(Vec::new());
      }

      let names_it = |data: &Json| {
         let mut is_found = false;
         visit_names(&mut data.clone(), &mut |_, own, name| {
            is_found |= own == list && name == old;
            None
         });
         is_found
      };
      let mut found = Vec::new();

      for document in self.scenarios_where(names_it) {
         let file = self.relative_name(document.path());
         document.edit(label, |data| {
            visit_names(data, &mut |place, own, name| {
               let is_meant = own == list && name == old;

               if is_meant {
                  found.push(format!("{file}: {place}"));
               }

               is_meant.then(|| new.to_string())
            });
            Ok(())
         })?;
      }

      Ok(found)
   }
}

//! The names scripts may give what a bestiary declares: its entries, parameters, functions, areas and dexes, and the
//! constants of its generated header.

use std::path::Path;

use indexmap::IndexMap;

use super::super::bestiary;
use super::super::bestiary::functions::{FIRST_FUNCTION, HABITAT_KIND, RESEARCH_KIND, functions, of_kind};
use super::super::bestiary::outline::{areas, dexes, entries};
use super::super::bestiary::parameters::parameters;
use super::super::manifest_paths::resolved;
use super::super::world::Sources;
use super::battle_data::file_name;
use crate::error::Outcome;
use crate::json::{plain, repr_text};
use crate::refuse;

/// The names of a bestiary with their numbers.
#[derive(Clone, Debug, Default)]
pub struct BestiaryNames {
   /// The entries, counted from 1.
   pub entries: IndexMap<String, i64>,
   /// The parameters.
   pub parameters: IndexMap<String, i64>,
   /// The parameters that change during the game.
   pub save_parameters: IndexMap<String, i64>,
   /// The functions.
   pub functions: IndexMap<String, i64>,
   /// The areas.
   pub areas: IndexMap<String, i64>,
   /// The dexes.
   pub dexes: IndexMap<String, i64>,
   /// The constants of the generated header.
   pub constants: IndexMap<String, i64>,
}

impl BestiaryNames {
   /// Reads the outline of a bestiary manifest.
   pub fn load(path: &Path) -> Outcome<Self> {
      let path = resolved(path);
      let file = file_name(&path);
      let bestiary = bestiary::load(&path, &Sources::default())?;
      let listed = entries(&bestiary, &file)?;
      let parameters = parameters(&bestiary, &file)?;
      let functions = functions(&bestiary, &file)?;
      let dexes: Vec<String> = dexes(&bestiary, &listed, &file)?
         .into_iter()
         .map(|dex| dex.name)
         .collect();
      let areas: Vec<String> = areas(&bestiary, &file, None)?
         .into_iter()
         .map(|area| area.name)
         .collect();
      let entries: Vec<String> = listed.into_iter().map(|entry| entry.key).collect();

      let mut constants = Constants {
         file: &file,
         values: IndexMap::new(),
         owners: IndexMap::new(),
      };

      for (k, parameter) in parameters.iter().enumerate() {
         let what = format!("parameter {}", repr_text(&parameter.name));
         constants.add(&["PARAM", &parameter.name], k, what)?;
      }

      constants.count("PARAMS", parameters.len());

      for parameter in &parameters {
         let name = &parameter.name;

         for (prefix, what, words) in [
            ("CHOICE", "choice", &parameter.choices),
            ("FLAG", "flag", &parameter.flags),
         ] {
            for (k, word) in words.iter().enumerate() {
               constants.add(&[prefix, name, word], k, format!("{what} {name}.{word}"))?;
            }
         }
      }

      constants.add_all("DEX", "dex", &dexes, 0)?;
      constants.count("DEXES", dexes.len());
      constants.add_all("AREA", "area", &areas, 0)?;
      constants.count("AREAS", areas.len());
      constants.add_all("ENTRY", "entry", &entries, 1)?;
      constants.count("ENTRIES", entries.len());
      let names: Vec<String> = functions.iter().map(|function| function.name.clone()).collect();
      constants.add_all("FUNCTION", "function", &names, FIRST_FUNCTION)?;
      let mut tiers = 0;

      if let Some(habitat) = of_kind(&functions, HABITAT_KIND) {
         tiers = habitat.tiers.len();

         for (k, tier) in habitat.tiers.iter().enumerate() {
            let (name, tier) = (&habitat.name, &tier.name);
            constants.add(&["TIER", name, tier], k, format!("tier {name}.{tier}"))?;
         }
      }

      constants.count("TIERS", tiers);
      let research = of_kind(&functions, RESEARCH_KIND).map(|research| &research.given);
      let tasks = research.map_or(&[][..], |research| research.entries("tasks"));
      let tasks: Vec<String> = tasks
         .iter()
         .filter(|task| task.as_object().is_some())
         .map(|task| task.get("name").map_or("None".to_string(), plain))
         .collect();
      constants.add_all("TASK", "task", &tasks, 0)?;
      constants.count("TASKS", tasks.len());
      constants.count(
         "RESEARCH_LEVELS",
         research.map_or(0, |research| research.entries("levels").len()),
      );

      let numbered = |names: &[String], first: i64| -> IndexMap<String, i64> {
         names.iter().cloned().zip(first..).collect()
      };
      let parameter_names: Vec<String> = parameters
         .iter()
         .map(|parameter| parameter.name.clone())
         .collect();
      let changing = parameters
         .iter()
         .zip(0..)
         .filter(|(parameter, _)| parameter.is_saved);
      Ok(Self {
         entries: numbered(&entries, 1),
         parameters: numbered(&parameter_names, 0),
         save_parameters: changing
            .map(|(parameter, k)| (parameter.name.clone(), k))
            .collect(),
         functions: numbered(&names, FIRST_FUNCTION as i64),
         areas: numbered(&areas, 0),
         dexes: numbered(&dexes, 0),
         constants: constants.values,
      })
   }
}

/// The end of an identifier made from a name: capitals, with "_" for everything else.
pub fn identifier(name: &str) -> String {
   let parts: Vec<&str> = name
      .split(|c: char| !c.is_ascii_alphanumeric())
      .filter(|part| !part.is_empty())
      .collect();
   let joined = parts.join("_").to_ascii_uppercase();

   if joined.starts_with(|c: char| !c.is_ascii_digit()) {
      joined
   } else {
      format!("N{joined}")
   }
}

/// The constants of the generated header; two names giving one are refused.
struct Constants<'a> {
   file: &'a str,
   values: IndexMap<String, i64>,
   owners: IndexMap<String, String>,
}

impl Constants<'_> {
   fn add(&mut self, parts: &[&str], value: usize, owner: String) -> Outcome<()> {
      let mut name = format!("BESTIARY_{}", parts[0]);

      for part in &parts[1..] {
         name += &format!("_{}", identifier(part));
      }

      if let Some(other) = self.owners.get(&name) {
         refuse!(
            "{}: {owner} and {other} both give the identifier {name}",
            self.file
         );
      }

      self.values.insert(name.clone(), value as i64);
      self.owners.insert(name, owner);
      Ok(())
   }

   fn add_all(&mut self, prefix: &str, what: &str, names: &[String], first: usize) -> Outcome<()> {
      for (k, name) in names.iter().enumerate() {
         self.add(&[prefix, name], first + k, format!("{what} {}", repr_text(name)))?;
      }

      Ok(())
   }

   fn count(&mut self, what: &str, count: usize) {
      self.values.insert(format!("NUM_BESTIARY_{what}"), count as i64);
   }
}

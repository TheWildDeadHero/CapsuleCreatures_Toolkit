//! The scenarios of a game: where they are, new ones, and what is wrong with the names they use.

use std::path::{Path, PathBuf};

use super::SCENARIO_SCHEMA;
use super::scenario_checks::{BYTE_MAX, CONTROLLERS, check_shape, is_whole, shape_problems};
use crate::battle::game_files::game_folder;
use crate::battle::project::BattleProject;
use crate::battle::scenario_names::{SCENARIO_FOLDER, SCENARIO_SUFFIX, scenario_files, visit_names};
use crate::battle::{Kind, scenario_names};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::conditions::NO_SLOT;
use crate::compilers::manifest_paths::resolved;
use crate::documents::{Document, DocumentRef};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The seed of a new scenario.
pub const DEFAULT_SEED: i64 = 1;

/// The sides of a new scenario.
const PLAYER_SIDE: usize = 0;
const FOE_SIDE: usize = 1;

/// Who decides for the player in a new scenario.
const PLAYER_CONTROLLER: &str = "human";

/// Marks a lone creature nobody owns.
const UNOWNED_FLAG: &str = "unowned";

/// Key of a member's passive slot.
const PASSIVE_SLOT_KEY: &str = "passive_slot";

/// What messages call an entry of each list.
fn entry_word(list: &str) -> &'static str {
   match list {
      "formats" => "format",
      "weathers" => "weather",
      "parties" => "party",
      "species" => "species",
      "moves" => "move",
      "traits" => "trait",
      "items" => "item",
      "statuses" => "status",
      "resources" => "resource",
      "volatiles" => "volatile",
      "stages" => "stage",
      _ => "AI profile",
   }
}

/// Names for a message; "none" without any.
fn or_none<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> String {
   let names: Vec<String> = names.into_iter().map(|name| name.as_ref().to_string()).collect();

   if names.is_empty() {
      "none".to_string()
   } else {
      names.join(", ")
   }
}

/// What a new scenario starts with.
#[derive(Clone, Debug, Default)]
pub struct NewScenario {
   /// A format; without one the first of the battle.
   pub format: Option<String>,
   /// The player's party and the foe's; without a list the first two of the battle.
   pub parties: Option<Vec<String>>,
   /// The seed; without one [`DEFAULT_SEED`].
   pub seed: Option<i64>,
}

/// The problems of a scenario's names a compiled battle tells: the ones of bags, resources and pokes.
struct NameChecks<'a> {
   compiled: &'a CompiledBattle,
   problems: Vec<String>,
}

impl NameChecks<'_> {
   fn add(&mut self, place: &str, message: &str) {
      self.problems.push(format!("{place}: {message}"));
   }

   /// The entries with a name, as they have under a key.
   fn names<'a>(entries: &'a [Json], key: &str) -> Vec<&'a str> {
      entries.iter().filter_map(|entry| entry.text(key)).collect()
   }

   /// Checks resources: known ones, a list for the ones moves have, and only the ones that are kept for a record.
   fn resources(&mut self, place: &str, values: &Json, is_record: bool) {
      let compiled = self.compiled;

      for (name, value) in values.as_object().into_iter().flatten() {
         let at = format!("{place}.{name}");
         let known = compiled.resources.iter();
         let Some(resource) = known.clone().find(|own| own.text("name") == Some(name)) else {
            let names = or_none(Self::names(&compiled.resources, "name"));
            self.add(&at, &format!("unknown resource {} ({names})", repr_text(name)));
            continue;
         };
         let is_of_moves = resource.text("scope_name") == Some("move");
         let is_too_large =
            |value: &Json| is_whole(value) && value.as_integer().is_none_or(|number| number > BYTE_MAX);

         if is_of_moves != value.as_array().is_some() {
            self.add(
               &at,
               if is_of_moves {
                  "a list, one value per move slot"
               } else {
                  "a number"
               },
            );
         } else if value
            .as_array()
            .is_some_and(|values| values.iter().any(is_too_large))
         {
            self.add(&at, &format!("0 to {BYTE_MAX} (a move pool is 8 bits)"));
         }

         if is_record && resource.given("persist_name").is_none() {
            self.add(
               &at,
               "refilled every battle (no persist role); poke it with pokes[].resources",
            );
         }
      }
   }

   fn parties(&mut self, scenario: &Json) {
      let compiled = self.compiled;
      let items = compiled.names.entries("items");

      for (index, party) in scenario.entries("parties").iter().enumerate() {
         let place = format!("parties[{index}]");
         let bag = party.get("bag").and_then(Json::as_object);

         for name in bag.into_iter().flat_map(|bag| bag.keys()) {
            if !items.iter().any(|item| item.as_text() == Some(name)) {
               self.add(
                  &format!("{place}.bag.{name}"),
                  &format!("unknown item {}", repr_text(name)),
               );
            }
         }

         for (index, member) in party.entries("members").iter().enumerate() {
            if let Some(resources) = member.get("resources") {
               self.resources(&format!("{place}.members[{index}].resources"), resources, true);
            }
         }
      }
   }

   fn poke(&mut self, place: &str, poke: &Json) {
      let compiled = self.compiled;

      if let Some(resources) = poke.get("resources") {
         self.resources(&format!("{place}.resources"), resources, false);
      }

      for (key, list) in [("status", "statuses"), ("item", "items")] {
         if let Some(named) = poke.given(key)
            && !compiled.names.entries(list).contains(named)
         {
            self.add(
               &format!("{place}.{key}"),
               &format!("unknown {key} {}", repr(named)),
            );
         }
      }

      let volatiles = compiled.volatiles.iter();
      let volatile = |name: &str| {
         volatiles
            .clone()
            .find(|own| own.text("source_name") == Some(name))
      };

      for (index, name) in poke.entries("volatiles").iter().enumerate() {
         if name.as_text().and_then(volatile).is_none() {
            self.add(
               &format!("{place}.volatiles[{index}]"),
               &format!("unknown volatile {}", repr(name)),
            );
         }
      }

      let counters = poke.get("counters").and_then(Json::as_object);

      for name in counters.into_iter().flat_map(|counters| counters.keys()) {
         let at = format!("{place}.counters.{name}");

         match volatile(name) {
            None => self.add(&at, &format!("unknown volatile {}", repr_text(name))),
            Some(own) if own.integer("counter") == Some(NO_SLOT) => {
               self.add(&at, &format!("the volatile {name} has no counter"));
            }
            Some(_) => {}
         }
      }

      for (name, value) in poke.get("stages").and_then(Json::as_object).into_iter().flatten() {
         let at = format!("{place}.stages.{name}");
         let Some(stage) = compiled.stages.iter().find(|own| own.text("name") == Some(name)) else {
            let names = or_none(Self::names(&compiled.stages, "name"));
            self.add(&at, &format!("unknown stage {} ({names})", repr_text(name)));
            continue;
         };
         let bounds: Vec<i64> = stage
            .entries("range")
            .iter()
            .filter_map(Json::as_integer)
            .collect();

         if let [lowest, highest] = bounds[..]
            && value
               .as_integer()
               .is_some_and(|value| !(lowest..=highest).contains(&value))
         {
            self.add(&at, &format!("{lowest} to {highest} (the stage's range)"));
         }
      }
   }
}

/// The problems of a well formed scenario's bags, resources and pokes in a compiled battle.
fn compiled_name_problems(scenario: &Json, compiled: &CompiledBattle) -> Vec<String> {
   let mut checks = NameChecks {
      compiled,
      problems: Vec::new(),
   };
   checks.parties(scenario);

   for (index, poke) in scenario.entries("pokes").iter().enumerate() {
      checks.poke(&format!("pokes[{index}]"), poke);
   }

   checks.problems
}

impl BattleProject {
   /// The folder of the game's scenarios.
   pub fn scenario_folder(&self) -> PathBuf {
      game_folder(self.battle().path()).join(SCENARIO_FOLDER)
   }

   /// The files of the game's scenarios, in the order of their names.
   pub fn scenario_paths(&self) -> Vec<PathBuf> {
      scenario_files(self.battle().path())
   }

   /// The scenario a user names: by its path from the game's folder, its name in the scenarios' folder with or
   /// without ".json", or a path.
   pub fn find_scenario(&self, name: &str) -> Outcome<PathBuf> {
      let folder = self.scenario_folder();
      let places = [
         game_folder(self.battle().path()).join(name),
         folder.join(name),
         folder.join(format!("{name}{SCENARIO_SUFFIX}")),
         PathBuf::from(name),
      ];

      if let Some(found) = places.iter().find(|place| place.is_file()) {
         return Ok(resolved(found));
      }

      let known = or_none(self.scenario_paths().iter().map(|path| self.relative_name(path)));
      refuse!("no scenario {} (scenarios: {known})", repr_text(name))
   }

   /// A new scenario: the player's side and the foe's, each a party of the battle. When the battle has too few
   /// parties, a side is one creature of the first species.
   pub fn new_scenario(&self, name: &str, options: &NewScenario) -> Outcome<Json> {
      let formats = self.names(Kind::Formats);
      let known = self.names(Kind::Parties);

      if let Some(format) = options.format.as_ref().filter(|format| !formats.contains(format)) {
         refuse!("no format {} (formats: {})", repr_text(format), or_none(formats));
      }

      let picked = match &options.parties {
         Some(parties) => parties.clone(),
         None => known.iter().take(FOE_SIDE + 1).cloned().collect(),
      };

      if let Some(party) = picked.iter().find(|party| !known.contains(party)) {
         refuse!(
            "no party {} in the battle data (parties: {})",
            repr_text(party),
            or_none(known)
         );
      }

      if picked.len() > FOE_SIDE + 1 {
         refuse!("a new scenario takes at most two parties: the player's and the foe's");
      }

      let mut parties = Vec::new();

      for (side, controller) in [(PLAYER_SIDE, PLAYER_CONTROLLER), (FOE_SIDE, CONTROLLERS[0])] {
         let mut party = Json::object([("side", (side as i64).into()), ("controller", controller.into())]);

         if let Some(name) = picked.get(side) {
            party.set("data", name.as_str());
         } else {
            let Some(species) = self.names(Kind::Species).into_iter().next() else {
               refuse!("the battle data has no species to put in a scenario");
            };

            if side == FOE_SIDE {
               party.set("flags", Json::array([UNOWNED_FLAG]));
            }

            let level = self.new_member_level(None, None);
            let member = Json::object([("species", species.into()), ("level", level.into())]);
            party.set("members", Json::array([member]));
         }

         parties.push(party);
      }

      let mut scenario = Json::object([("schema", SCENARIO_SCHEMA.into()), ("name", name.into())]);

      if let Some(format) = &options.format {
         scenario.set("format", format.as_str());
      }

      scenario.set("seed", options.seed.unwrap_or(DEFAULT_SEED));
      scenario.set("parties", Json::Array(parties));
      check_shape(&scenario)?;

      Ok(scenario)
   }

   /// Writes a new scenario to the scenarios' folder.
   pub fn create_scenario(&self, name: &str, options: &NewScenario) -> Outcome<DocumentRef> {
      let stem = stripped(name);
      let is_plain = Path::new(stem)
         .file_name()
         .is_some_and(|own| own.to_string_lossy() == stem);

      if !is_plain || stem.starts_with('.') {
         refuse!(
            "{}: a scenario name is a plain file name (no folders)",
            repr_text(name)
         );
      }

      let stem = stem.strip_suffix(SCENARIO_SUFFIX).unwrap_or(stem);
      let path = self.scenario_folder().join(format!("{stem}{SCENARIO_SUFFIX}"));

      if path.exists() {
         refuse!("{} already exists", self.relative_name(&path));
      }

      let document = Document::new(self.new_scenario(stem, options)?, &path, SCENARIO_SCHEMA)?;
      document.save()?;
      Ok(self.keep_scenario(document))
   }

   /// The level of a member to add: the one of the last member of its party, else of the first member of the battle's
   /// first party, else the highest.
   pub fn new_member_level(&self, scenario: Option<&Json>, party: Option<usize>) -> i64 {
      let most = self.level_max();
      let level = |member: &Json| member.integer("level");
      let of_party = scenario.zip(party).and_then(|(scenario, party)| {
         let members = scenario.entries("parties").get(party)?.entries("members");
         members.iter().rev().find_map(level)
      });
      let of_first = || {
         let parties = self.list(Kind::Parties.key());
         let first = parties.iter().find(|party| party.as_object().is_some())?;
         first.entries("members").iter().find_map(level)
      };
      of_party.or_else(of_first).unwrap_or(most).min(most).max(1)
   }

   /// The names a scenario uses that the battle does not have: place and message.
   fn unknown_scenario_names(&self, scenario: &Json) -> Vec<(String, String)> {
      let lists = self.logic_name_lists();
      let known = |list: &str| match Kind::from_key(list) {
         Some(kind) => self.names(kind),
         None => lists.get(list).cloned().unwrap_or_default(),
      };
      let known: Vec<(&str, Vec<String>)> = scenario_names::SCENARIO_LISTS
         .into_iter()
         .map(|list| (list, known(list)))
         .collect();
      let mut found = Vec::new();
      visit_names(&mut scenario.clone(), &mut |place, list, name| {
         let names = known.iter().find(|(own, _)| *own == list);

         if names.is_none_or(|(_, names)| !names.iter().any(|own| own == name)) {
            let message = format!("unknown {} {}", entry_word(list), repr_text(name));
            found.push((place.to_string(), message));
         }

         None
      });
      found
   }

   fn passive_slot_problems(&self, scenario: &Json) -> Vec<String> {
      let names = self.passive_slot_names();
      let last = names.len() as i64 - 1;
      let mut problems = Vec::new();

      for (party, entry) in scenario.entries("parties").iter().enumerate() {
         for (member, record) in entry.entries("members").iter().enumerate() {
            if record
               .integer(PASSIVE_SLOT_KEY)
               .is_some_and(|slot| !(0..=last).contains(&slot))
            {
               problems.push(format!(
                  "parties[{party}].members[{member}].{PASSIVE_SLOT_KEY}: 0 to {last} (the passive slots {})",
                  names.join(", ")
               ));
            }
         }
      }

      problems
   }

   /// What is wrong with a scenario, as "PLACE: MESSAGE": its shape, or the names it uses.
   pub fn scenario_problems(&self, scenario: &Json) -> Vec<String> {
      let problems = shape_problems(scenario);

      if !problems.is_empty() {
         return problems;
      }

      let mut found = self
         .compile(None)
         .map(|compiled| compiled_name_problems(scenario, &compiled))
         .unwrap_or_default();

      for (place, message) in self.unknown_scenario_names(scenario) {
         let is_told = |problem: &String| {
            let rest = problem.strip_prefix(&place);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ':']))
         };

         if !found.iter().any(is_told) {
            found.push(format!("{place}: {message}"));
         }
      }

      found.extend(self.passive_slot_problems(scenario));
      found
   }
}

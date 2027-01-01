//! Edits of the rules for eggs and of the nurseries. A battle with one nursery states it alone; with several they
//! have names, and scripts say which one they mean.

use std::path::{Path, PathBuf};

use super::followers::nurseries_of;
use super::nurseries::input_counts;
use super::{listed, moved_place, set_or_remove, swap};
use crate::battle::project::BattleProject;
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::combine::{COMBINE_KEY, COMBINE_VALUE_MAX, SlotInput};
use crate::compilers::battle::common::{NONE16, U16_MAX, is_lower_name, name_of, number, part};
use crate::compilers::battle::limits::{PLATFORMS, PlatformLimits, platform_limits};
use crate::compilers::battle::nursery::{
   DEFAULT_EGG_NAME, DEFAULT_NURSERY_NAME, DEFAULT_ODDS_SCALE, EGG_KEYS, EGGS_KEY, MAX_EGG_NAME_CHARS,
   MAX_NURSERY_NAME, NURSERIES_KEY, NURSERY_KEY, NURSERY_KIND, STAY_PARTS, STAY_RECORD,
};
use crate::compilers::ruleset::{Roll, run_pipeline};
use crate::compilers::script::Language;
use crate::compilers::script::language::{NURSERY_IN_WORD, NURSERY_WAITING};
use crate::error::Outcome;
use crate::json::{Json, JsonArray, plain, repr, repr_text};
use crate::python_text::{is_space, lines};
use crate::refuse;
use crate::scripts::project::SOURCE_SUFFIX;
use crate::scripts::renames::{StatementName, follow_rename};

/// The keys the rules for eggs need.
pub const EGG_REQUIRED: [&str; 4] = ["role", "counter", "cycles_field", "step_effect"];

/// What can be set of a nursery, in the order pages show it.
pub const NURSERY_FIELDS: [&str; 6] = ["slots", "method", "check", "odds_scale", GAIN_KEY, FEE_KEY];

/// The experience creatures gain in a nursery: yes, no, or an expression.
pub const GAIN_KEY: &str = "gain";

/// What taking a creature back costs: yes, no, or an expression.
pub const FEE_KEY: &str = "fee";

/// The key of an own expression.
const VALUE_KEY: &str = "value";

/// The first word of the script statements about nurseries.
const SCRIPT_WORD: &str = "nursery";

/// A nursery with its defaults filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct NurseryRow {
   /// Its name.
   pub name: String,
   /// The creatures it takes.
   pub slots: Json,
   /// Its combination method.
   pub method: String,
   /// The step effect its checks run on.
   pub check: String,
   /// The scale of the odds.
   pub odds_scale: Json,
   /// The experience gained: whether there is any, and its own expression.
   pub gain: OwnValue,
   /// The fee: whether there is one, and its own expression.
   pub fee: OwnValue,
}

/// A part of a nursery that is off, on, or an expression of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnValue {
   /// Whether it is on.
   pub is_on: bool,
   /// Its expression; empty for the ruleset's pipeline.
   pub expression: String,
}

impl OwnValue {
   fn of(nursery: &Json, key: &str) -> Self {
      let given = part(nursery, key);
      let is_own = given.as_object().is_some();
      Self {
         is_on: is_own || given.as_bool() == Some(true),
         expression: given.get(VALUE_KEY).map_or(String::new(), plain),
      }
   }

   /// The expression, or whether it is on.
   pub fn text(&self) -> String {
      if self.expression.is_empty() {
         self.is_on.to_string()
      } else {
         self.expression.clone()
      }
   }
}

/// What a creature that stays is, for a preview.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stay<'a> {
   /// Its level.
   pub level: i64,
   /// The levels it gained.
   pub levels_gained: i64,
   /// The creatures that stay.
   pub count: i64,
   /// Its slot.
   pub slot: i64,
   /// Its species, which own expressions read.
   pub species: Option<&'a str>,
}

/// The lowest of a limit on every platform.
fn lowest_limit(limit: impl Fn(PlatformLimits) -> i64) -> i64 {
   let limits = PLATFORMS
      .iter()
      .filter_map(|platform| platform_limits(Some(platform)).ok());
   limits.map(limit).min().unwrap_or_default()
}

/// The most nurseries every platform takes.
pub fn most_nurseries() -> i64 {
   lowest_limit(|limits| limits.nurseries)
}

/// The most slots of a nursery every platform takes.
pub fn most_nursery_slots() -> i64 {
   lowest_limit(|limits| limits.nursery_slots)
}

/// The first name with one of some words in it, else the first that is not taken.
fn pick(names: &[String], hints: &[&str], taken: Option<&str>, what: &str) -> Outcome<String> {
   let free: Vec<&String> = names.iter().filter(|name| Some(name.as_str()) != taken).collect();
   let hinted = hints
      .iter()
      .find_map(|hint| free.iter().find(|name| name.contains(hint)));

   match hinted.or(free.first()) {
      Some(name) => Ok((*name).clone()),
      None => refuse!("eggs and the nursery need {what}"),
   }
}

/// The words after "nursery" of the statements that can say which one they mean.
fn statement_kinds() -> Outcome<Vec<String>> {
   let kinds = Language::current()?.words("NurseryOp").to_vec();
   Ok(kinds
      .into_iter()
      .filter(|kind| !NURSERY_WAITING.contains(&kind.as_str()))
      .collect())
}

/// Splits the word a text starts with off.
pub(super) fn first_word(text: &str) -> (&str, &str) {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';
   text.split_at(text.find(|c| !is_word(c)).unwrap_or(text.len()))
}

/// Whether a line of a script has a statement about a nursery with a name.
fn names_nursery(line: &str, kinds: &[String], name: &str) -> bool {
   let says_so = |statement: &str| {
      let is_space_before = |at: usize| statement[..at].ends_with(is_space);
      let mut marks = statement.match_indices(NURSERY_IN_WORD);
      marks.any(|(at, mark)| {
         let after = &statement[at + mark.len()..];
         let trimmed = after.trim_start_matches(is_space);
         is_space_before(at) && trimmed.len() < after.len() && first_word(trimmed).0 == name
      })
   };
   line.match_indices(SCRIPT_WORD).any(|(at, word)| {
      let before = line[..at].chars().next_back();
      let after = &line[at + word.len()..];
      let trimmed = after.trim_start_matches(is_space);
      let (kind, rest) = first_word(trimmed);
      let is_statement = !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
         && trimmed.len() < after.len()
         && kinds.iter().any(|own| own == kind);
      is_statement && says_so(rest.split(';').next().unwrap_or_default())
   })
}

/// The script sources in a folder and those inside it.
pub(super) fn scripts_in(folder: &Path) -> Vec<PathBuf> {
   let mut found = Vec::new();

   for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
      let path = entry.path();

      if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
         found.extend(scripts_in(&path));
      } else if entry.file_name().to_string_lossy().ends_with(SOURCE_SUFFIX) {
         found.push(path);
      }
   }

   found.sort();
   found
}

/// The list of nurseries to change. The only one of a structure without a list becomes its first.
fn nursery_list(structure: &mut Json) -> &mut JsonArray {
   if structure.list(NURSERIES_KEY).is_none() {
      let only = structure
         .remove(NURSERY_KEY)
         .filter(|only| only.as_object().is_some());
      let first = only.map(|only| {
         let mut first = Json::object([("name", DEFAULT_NURSERY_NAME.into())]);

         for (key, value) in only.as_object().into_iter().flatten() {
            first.set(key, value.clone());
         }

         first
      });
      structure.set(NURSERIES_KEY, Json::array(first));
   }

   structure.list_or_new(NURSERIES_KEY)
}

impl CompiledBattle {
   /// What a nursery's own expression gives for a creature that stays, up to the most it may.
   fn stay_value(&self, expression: i64, stay: &Stay<'_>, most: i64) -> Outcome<i64> {
      let record = stay
         .species
         .map(|species| Json::object([("species", species.into()), ("level", stay.level.into())]));
      let slots = [(STAY_RECORD, SlotInput::Record(record.as_ref()))];
      let mut values = self.input_values(&slots, &Json::Null, &Default::default())?;
      let parts = [stay.level, stay.levels_gained, stay.count, stay.slot];
      values.extend(STAY_PARTS.map(str::to_string).into_iter().zip(parts));
      Ok(self.combine_value(expression, &values)?.clamp(0, most))
   }

   fn nursery_pipeline(&self, name: &str, inputs: &[(&str, i64)], output: &str) -> Outcome<i64> {
      let inputs = inputs
         .iter()
         .map(|(name, value)| ((*name).to_string(), *value))
         .collect();
      let run = run_pipeline(&self.pipelines, name, &inputs, None, Roll::Fixed(0), None)?;
      Ok(run.outputs.get(output).copied().unwrap_or_default())
   }

   fn nursery_of(&self, name: Option<&str>) -> Option<&Json> {
      let nurseries = &self.combine.nurseries;
      match name {
         Some(name) => nurseries.iter().find(|own| name_of(own) == name),
         None => nurseries.first(),
      }
   }

   /// What taking a creature back from a nursery costs; without a name the first one.
   pub fn nursery_fee(&self, name: Option<&str>, stay: &Stay<'_>) -> Outcome<i64> {
      let Some(nursery) = self
         .nursery_of(name)
         .filter(|own| part(own, FEE_KEY).as_bool() == Some(true))
      else {
         return Ok(0);
      };

      match number(nursery, "fee_expr") {
         NONE16 => {
            let inputs = [
               ("levels_gained", stay.levels_gained),
               ("level", stay.level),
               ("count", stay.count),
            ];
            self.nursery_pipeline("nursery_fee", &inputs, "fee")
         }
         expression => self.stay_value(expression, &Stay { slot: 0, ..*stay }, COMBINE_VALUE_MAX),
      }
   }

   /// The experience a creature in a nursery gains with each step; without a name the first one.
   pub fn nursery_gain(&self, name: Option<&str>, stay: &Stay<'_>) -> Outcome<i64> {
      let Some(nursery) = self
         .nursery_of(name)
         .filter(|own| part(own, GAIN_KEY).as_bool() == Some(true))
      else {
         return Ok(0);
      };

      match number(nursery, "gain_expr") {
         NONE16 => {
            let inputs = [("level", stay.level), ("slot", stay.slot)];
            self.nursery_pipeline("nursery_gain", &inputs, "gain")
         }
         expression => {
            let stay = Stay {
               levels_gained: 0,
               ..*stay
            };
            self.stay_value(expression, &stay, U16_MAX)
         }
      }
   }
}

impl BattleProject {
   /// The roles that can mark an egg or count its steps: the game's own with one element that records store.
   pub fn egg_role_choices(&self) -> Vec<String> {
      let mut names = self.role_names();
      names.retain(|name| self.is_single_custom_role(name));
      names
   }

   /// The combination methods a nursery can have.
   pub fn nursery_method_choices(&self) -> Vec<String> {
      let methods = self.list(COMBINE_KEY);
      let methods = methods
         .iter()
         .filter(|method| method.text("kind") == Some(NURSERY_KIND));
      methods
         .filter_map(|method| method.text("name").map(str::to_string))
         .collect()
   }

   /// A role, a counter, a species field and a step effect for new rules for eggs, by names that suggest them.
   pub fn egg_defaults(&self) -> Outcome<[String; 4]> {
      let roles = self.egg_role_choices();
      let role = pick(
         &roles,
         &["egg"],
         None,
         "a custom role of one element for the egg role (Structure > Record)",
      )?;
      let counter = pick(
         &roles,
         &["hatch", "counter"],
         Some(&role),
         "a second custom role for the hatch counter",
      )?;
      let cycles = pick(
         &self.species_field_names(),
         &["hatch", "cycle"],
         None,
         "a species field for the hatch cycles",
      )?;
      let step = pick(
         &self.step_effect_names(),
         &["egg", "hatch"],
         None,
         "a step effect for the egg cycles (Structure > Step effects)",
      )?;
      Ok([role, counter, cycles, step])
   }

   /// A method and a step effect for a new nursery.
   pub fn nursery_defaults(&self) -> Outcome<[String; 2]> {
      let method = pick(
         &self.nursery_method_choices(),
         &[],
         None,
         "a combination method of kind nursery (Structure > Combination)",
      )?;
      let check = pick(
         &self.step_effect_names(),
         &["check", "nursery"],
         None,
         "a step effect for the nursery's checks",
      )?;
      Ok([method, check])
   }

   /// What a key of the rules for eggs can name; nothing for one with a text of its own.
   pub fn egg_choices(&self, key: &str) -> Option<Vec<String>> {
      match key {
         "role" | "counter" => Some(self.egg_role_choices()),
         "cycles_field" | "sprite_field" => Some(self.species_field_names()),
         "step_effect" => Some(self.step_effect_names()),
         "hatch_script" => Some(self.game_script_names().scripts.clone()),
         _ => None,
      }
   }

   fn check_egg_choice(&self, key: &str, value: &str) -> Outcome<()> {
      match self.egg_choices(key) {
         Some(names) if !names.iter().any(|name| name == value) => {
            refuse!("eggs {key}: one of {} (got {})", listed(&names), repr_text(value))
         }
         _ => Ok(()),
      }
   }

   /// Writes the rules for eggs: the values of [`EGG_REQUIRED`], in its order.
   pub fn enable_eggs(&self, values: &[&str; 4]) -> Outcome<()> {
      if self.eggs().is_some() {
         refuse!("the structure states eggs already");
      }

      let mut eggs = Json::object([]);

      for (key, value) in EGG_REQUIRED.into_iter().zip(values) {
         self.check_egg_choice(key, value)?;
         eggs.set(key, *value);
      }

      self.guarded(|| {
         self.amend(EGGS_KEY, |data| data.set(EGGS_KEY, eggs));
         Ok(())
      })
   }

   /// Removes the rules for eggs, unless a combination method gives eggs.
   pub fn disable_eggs(&self) -> Outcome<()> {
      if self.eggs().is_none() {
         return Ok(());
      }

      if let Some((method, _)) = self.egg_methods().first() {
         refuse!(
            "combination method {} delivers eggs: change its delivery first",
            repr_text(method)
         );
      }

      self.guarded(|| {
         self.amend(EGGS_KEY, |data| data.remove(EGGS_KEY));
         Ok(())
      })
   }

   /// Sets a key of the rules for eggs; an empty text leaves it out when it is not needed.
   pub fn set_egg(&self, key: &str, value: &str) -> Outcome<()> {
      if self.eggs().is_none() {
         refuse!("the structure states no eggs");
      }

      if !EGG_KEYS.contains(&key) {
         refuse!("eggs: one of {} (got {})", EGG_KEYS.join(", "), repr_text(key));
      }

      let value = Some(value.trim()).filter(|value| !value.is_empty());

      if value.is_none() && EGG_REQUIRED.contains(&key) {
         refuse!("eggs {key}: the engine needs it");
      }

      if key == "name" && value.is_some_and(|value| value.chars().count() > MAX_EGG_NAME_CHARS) {
         refuse!("an egg's name is at most {MAX_EGG_NAME_CHARS} letters");
      }

      if let Some(value) = value {
         self.check_egg_choice(key, value)?;
      }

      let value = value.filter(|value| key != "name" || *value != DEFAULT_EGG_NAME);
      self.guarded(|| {
         self.amend(EGGS_KEY, |data| {
            if let Some(eggs) = data.get_mut(EGGS_KEY) {
               set_or_remove(eggs, key, value.map(Json::from));
            }
         });
         Ok(())
      })
   }

   /// A nursery with its defaults; the first without a name.
   pub fn nursery_row(&self, name: Option<&str>) -> Option<NurseryRow> {
      let nursery = self.nursery(name)?;
      let word = |key: &str| nursery.get(key).map_or(String::new(), plain);
      let methods = self.list(COMBINE_KEY);
      let method = methods
         .iter()
         .find(|method| method.get("name") == nursery.get("method"));
      let most = method.map_or(0, |method| input_counts(method).1);
      let or = |key: &str, default: i64| nursery.get(key).cloned().unwrap_or(default.into());
      Some(NurseryRow {
         name: nursery
            .get("name")
            .map_or(DEFAULT_NURSERY_NAME.to_string(), plain),
         slots: or("slots", most),
         method: word("method"),
         check: word("check"),
         odds_scale: or("odds_scale", DEFAULT_ODDS_SCALE),
         gain: OwnValue::of(&nursery, GAIN_KEY),
         fee: OwnValue::of(&nursery, FEE_KEY),
      })
   }

   fn nursery_place(&self, name: Option<&str>) -> Outcome<usize> {
      let names = self.nursery_names();
      let place = match name {
         Some(name) => names.iter().position(|own| own == name),
         None => (!names.is_empty()).then_some(0),
      };
      let shown = name.map_or(String::new(), |name| format!(" {}", repr_text(name)));
      match place {
         Some(place) => Ok(place),
         None => refuse!("the structure states no nursery{shown}"),
      }
   }

   fn check_nursery_value(&self, key: &str, value: &Json) -> Outcome<()> {
      let one_of = |names: Vec<String>, none: &str| {
         if value
            .as_text()
            .is_some_and(|value| names.iter().any(|name| name == value))
         {
            return Ok(());
         }

         let names = if names.is_empty() {
            none.to_string()
         } else {
            names.join(", ")
         };
         refuse!("nursery {key}: one of {names}")
      };

      match key {
         GAIN_KEY | FEE_KEY if value.as_bool().is_none() && value.as_text().is_none() => refuse!(
            "nursery {key}: true, false or an expression (got {})",
            repr(value)
         ),
         "slots" | "odds_scale" if value.as_integer().is_none_or(|value| value < 1) => {
            refuse!("nursery {key}: a whole number 1 or more (got {})", repr(value))
         }
         "method" => one_of(self.nursery_method_choices(), "none of kind nursery"),
         "check" => one_of(self.step_effect_names(), "no step effects"),
         _ => Ok(()),
      }
   }

   /// Writes the only nursery, with as many slots as its method takes.
   pub fn enable_nursery(&self, method: &str, check: &str) -> Outcome<()> {
      if !self.nurseries().is_empty() {
         refuse!("the structure states a nursery already");
      }

      self.check_nursery_value("method", &method.into())?;
      self.check_nursery_value("check", &check.into())?;
      self.guarded(|| {
         let nursery = Json::object([("method", method.into()), ("check", check.into())]);
         self.amend(NURSERY_KEY, |data| data.set(NURSERY_KEY, nursery));
         Ok(())
      })
   }

   /// Removes every nursery.
   pub fn disable_nurseries(&self) -> Outcome<()> {
      if self.nurseries().is_empty() {
         return Ok(());
      }

      self.guarded(|| {
         self.structure().amend(|structure| {
            structure.remove(NURSERY_KEY);
            structure.remove(NURSERIES_KEY);
         });
         Ok(())
      })
   }

   fn check_nursery_name(&self, name: &str, current: Option<&str>) -> Outcome<()> {
      if name.len() > MAX_NURSERY_NAME || !is_lower_name(name) {
         refuse!(
            "a nursery's name: 1 to {MAX_NURSERY_NAME} lower-case letters, digits and _ (a letter first)"
         );
      }

      if Some(name) != current && self.nursery_names().iter().any(|own| own == name) {
         refuse!("there is already a nursery {}", repr_text(name));
      }

      Ok(())
   }

   /// A free name for a new nursery.
   pub fn new_nursery_name(&self) -> String {
      let names = self.nursery_names();
      let mut number = names.len() + 1;

      loop {
         let name = format!("{DEFAULT_NURSERY_NAME}_{number}");

         if !names.contains(&name) {
            return name;
         }

         number += 1;
      }
   }

   fn change_nurseries(&self, change: impl FnOnce(&mut JsonArray)) -> Outcome<()> {
      self.guarded(|| {
         self
            .structure()
            .amend(|structure| change(nursery_list(structure)));
         Ok(())
      })
   }

   /// Adds a nursery after the others.
   pub fn add_nursery(&self, name: &str, method: &str, check: &str) -> Outcome<()> {
      self.check_nursery_name(name, None)?;

      if self.nurseries().len() as i64 >= most_nurseries() {
         refuse!("at most {} nurseries", most_nurseries());
      }

      self.check_nursery_value("method", &method.into())?;
      self.check_nursery_value("check", &check.into())?;
      self.change_nurseries(|nurseries| {
         nurseries.push(Json::object([
            ("name", name.into()),
            ("method", method.into()),
            ("check", check.into()),
         ]));
      })
   }

   /// Removes a nursery no script names.
   pub fn remove_nursery(&self, name: &str) -> Outcome<()> {
      let place = self.nursery_place(Some(name))?;
      let users = self.scripts_with_nursery(name)?;

      if !users.is_empty() {
         refuse!("nursery {} is used by {}", repr_text(name), users.join(", "));
      }

      if self.nurseries().len() == 1 {
         return self.disable_nurseries();
      }

      self.change_nurseries(|nurseries| {
         nurseries.remove(place);
      })
   }

   /// Renames a nursery; the scripts follow with [`BattleProject::follow_nursery_in_scripts`].
   pub fn rename_nursery(&self, old: &str, new: &str) -> Outcome<()> {
      let place = self.nursery_place(Some(old))?;
      self.check_nursery_name(new, Some(old))?;
      self.change_nurseries(|nurseries| nurseries[place].set("name", new))
   }

   /// Renames a nursery in the game's scripts, which are saved at once. Gives the places.
   pub fn follow_nursery_in_scripts(&self, old: &str, new: &str) -> Outcome<Vec<String>> {
      let kinds = statement_kinds()?;
      let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
      let name = StatementName {
         word: SCRIPT_WORD,
         kinds: &kinds,
         mark: Some(NURSERY_IN_WORD),
         implicit: Vec::new(),
      };
      let places = follow_rename(self.scripts_manifest().as_deref(), &name, old, new);
      Ok(places.iter().map(|place| format!("scripts: {place}")).collect())
   }

   /// The lines of the game's scripts that name a nursery.
   pub fn scripts_with_nursery(&self, name: &str) -> Outcome<Vec<String>> {
      let manifest = self.scripts_manifest();
      let Some(folder) = manifest.as_deref().and_then(Path::parent) else {
         return Ok(Vec::new());
      };
      let kinds = statement_kinds()?;
      let mut found = Vec::new();

      for path in scripts_in(folder) {
         let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
         };
         let file = path.strip_prefix(folder).unwrap_or(&path).to_string_lossy();
         let file = file.replace(std::path::MAIN_SEPARATOR, "/");
         let lines = lines(&text).into_iter().zip(1..);
         let named = lines.filter(|(line, _)| names_nursery(line, &kinds, name));
         found.extend(named.map(|(_, number)| format!("{file}: line {number}")));
      }

      Ok(found)
   }

   /// Moves a nursery up or down. Scripts that name none mean the first.
   pub fn move_nursery(&self, name: &str, distance: isize) -> Outcome<()> {
      let from = self.nursery_place(Some(name))?;
      let Some(to) = moved_place(from, distance, self.nurseries().len()) else {
         return Ok(());
      };
      self.change_nurseries(|nurseries| swap(nurseries, from, to))
   }

   /// Sets a key of a nursery, the first without a name: a number, a name, or for [`GAIN_KEY`] and [`FEE_KEY`] a
   /// switch or an expression, where an empty one means the ruleset's pipeline. A default leaves the key out.
   pub fn set_nursery(&self, name: Option<&str>, key: &str, value: Json) -> Outcome<()> {
      let place = self.nursery_place(name)?;

      if !NURSERY_FIELDS.contains(&key) {
         refuse!(
            "nursery: one of {} (got {})",
            NURSERY_FIELDS.join(", "),
            repr_text(key)
         );
      }

      self.check_nursery_value(key, &value)?;
      let value = match key {
         GAIN_KEY | FEE_KEY => match value.as_text().map(str::trim) {
            Some("") => true.into(),
            Some(expression) => Json::object([(VALUE_KEY, expression.into())]),
            None => value,
         },
         _ => value,
      };
      let is_default = match key {
         GAIN_KEY | FEE_KEY => value == Json::Bool(false),
         "odds_scale" => value == DEFAULT_ODDS_SCALE.into(),
         _ => false,
      };
      self.guarded(|| {
         self.structure().amend(|structure| {
            if let Some((_, nursery)) = nurseries_of(structure).into_iter().nth(place) {
               set_or_remove(nursery, key, (!is_default).then_some(value));
            }
         });
         Ok(())
      })
   }
}

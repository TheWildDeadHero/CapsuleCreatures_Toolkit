//! The ruleset's formulas: the engine's, the stats' and the game's own.

use indexmap::IndexMap;

use super::project::BattleProject;
use super::renames::REFERENCES_SHOWN;
use crate::compilers::manifests::strip;
use crate::compilers::ruleset::contract::{FORMULA_SLOTS, STAT_INPUTS, is_slot};
use crate::compilers::ruleset::{Range, Ruleset, is_formula_name, load};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, JsonObject, repr_text};
use crate::refuse;

/// Values of a formula's inputs.
pub type InputValues = IndexMap<String, i64>;

/// The ruleset's key of the formulas.
const FORMULAS_KEY: &str = "formulas";

/// The ruleset's key of the stats' formulas.
const STAT_FORMULAS_KEY: &str = "stat_formulas";

/// A formula as the ruleset compiler sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaRow {
   /// Its name.
   pub name: String,
   /// What its expression can give.
   pub bounds: Range,
   /// What it is clamped to.
   pub range: Range,
   /// Whether the clamp can change a value.
   pub clamp_active: bool,
   /// Its expression.
   pub text: String,
}

/// Changes to a formula; nothing keeps what it has.
#[derive(Clone, Debug, Default)]
pub struct FormulaChange {
   /// The expression.
   pub expression: Option<String>,
   /// The lowest value.
   pub lowest: Option<i64>,
   /// The highest value.
   pub highest: Option<i64>,
   /// The arguments of a formula of the game's own.
   pub arguments: Option<Vec<String>>,
}

/// The names of the stats' formulas of a ruleset.
pub fn stat_formulas(ruleset: &Json) -> Vec<String> {
   let given = ruleset.get(STAT_FORMULAS_KEY).and_then(Json::as_object);
   given.into_iter().flat_map(JsonObject::keys).cloned().collect()
}

/// The names of the game's own formulas: those with arguments.
pub fn named_formulas(ruleset: &Json) -> Vec<String> {
   let given = ruleset.get(FORMULAS_KEY).and_then(Json::as_object);
   let own = given
      .into_iter()
      .flatten()
      .filter(|(_, formula)| formula.has("args"));
   own.map(|(name, _)| name.clone()).collect()
}

/// The list of a ruleset a formula is in.
fn section_of(ruleset: &Json, name: &str) -> &'static str {
   let is_stat = ruleset
      .get(STAT_FORMULAS_KEY)
      .is_some_and(|formulas| formulas.has(name));
   if is_stat { STAT_FORMULAS_KEY } else { FORMULAS_KEY }
}

/// A formula as the ruleset writes it.
pub fn formula_entry(ruleset: &Json, name: &str) -> Option<Json> {
   let entry = ruleset.get(section_of(ruleset, name))?.get(name)?;
   entry.as_object().is_some().then(|| entry.clone())
}

/// What is wrong with an input's name.
pub fn input_name_error(name: &str) -> Option<String> {
   let is_fine = crate::compilers::ruleset::is_input_name(name);
   (!is_fine).then(|| {
      format!(
         "input {}: must be an identifier (letters, digits, _)",
         repr_text(name)
      )
   })
}

/// Whether an expression calls a formula.
fn calls(expression: &str, name: &str) -> bool {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';
   expression.match_indices(name).any(|(at, _)| {
      let is_start = !expression[..at].chars().next_back().is_some_and(is_word);
      is_start && expression[at + name.len()..].trim_start().starts_with('(')
   })
}

/// Changes a formula of a ruleset, or adds one of the game's own.
pub fn set_formula(ruleset: &mut Json, name: &str, change: &FormulaChange) -> Outcome<()> {
   if let Some(problem) = change
      .arguments
      .iter()
      .flatten()
      .find_map(|argument| input_name_error(argument))
   {
      refuse!("{name}: {problem}");
   }

   let section = section_of(ruleset, name);
   let is_stat = section == STAT_FORMULAS_KEY;

   if change.arguments.is_some() && (is_stat || is_slot(name)) {
      refuse!("{name}: only a named formula takes arguments (its inputs are the engine's)");
   }

   if !is_stat && !is_slot(name) && !is_formula_name(name) {
      refuse!("{}: a formula name is a lower-case identifier", repr_text(name));
   }

   let formulas = ruleset.object_or_new(section);

   if !formulas.has(name) {
      let range = Json::array([0, 0]);
      formulas.set(name, Json::object([("expr", "0".into()), ("range", range)]));
   }

   let formula = formulas.object_or_new(name);

   if !is_stat && !is_slot(name) && !formula.has("args") {
      formula.set("args", Json::Array(Vec::new()));
   }

   if let Some(arguments) = &change.arguments {
      formula.set("args", Json::array(arguments.iter().map(String::as_str)));
   }

   if let Some(expression) = &change.expression {
      formula.set("expr", expression.as_str());
   }

   let mut range = formula.list("range").cloned().unwrap_or(vec![0.into(), 0.into()]);
   range.resize(range.len().max(2), 0.into());

   for (bound, value) in [change.lowest, change.highest].into_iter().enumerate() {
      if let Some(value) = value {
         range[bound] = value.into();
      }
   }

   formula.set("range", range);
   Ok(())
}

impl BattleProject {
   /// The ruleset compiled on its own.
   pub fn compile_ruleset(&self) -> Outcome<Ruleset> {
      let name = self.ruleset().path().file_name().unwrap_or_default();
      load(&strip(&self.ruleset().data()), &name.to_string_lossy())
   }

   /// Every formula with the values it can give.
   pub fn formula_report(&self) -> Outcome<Vec<FormulaRow>> {
      let ruleset = self.compile_ruleset()?;
      let formulas = ruleset.formulas.iter().chain(&ruleset.stat_formulas);
      Ok(formulas
         .map(|(name, formula)| FormulaRow {
            name: name.clone(),
            bounds: formula.bounds,
            range: formula.range,
            clamp_active: formula.clamp_active,
            text: formula.text.clone(),
         })
         .collect())
   }

   /// The names of the formulas: the engine's, the game's own, the stats'.
   pub fn formula_names(&self) -> Vec<String> {
      let ruleset = self.ruleset().data();
      let mut names: Vec<String> = FORMULA_SLOTS.iter().map(|(name, _)| name.to_string()).collect();
      names.extend(named_formulas(&ruleset));

      for name in stat_formulas(&ruleset) {
         if !names.contains(&name) {
            names.push(name);
         }
      }

      names
   }

   /// The names of a formula's inputs; nothing for an unknown formula.
   fn input_names(&self, name: &str) -> Option<Vec<String>> {
      let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();

      if let Some((_, inputs)) = FORMULA_SLOTS.iter().find(|(slot, _)| *slot == name) {
         return Some(owned(inputs));
      }

      let ruleset = self.ruleset().data();

      if named_formulas(&ruleset).iter().any(|own| own == name) {
         let entry = formula_entry(&ruleset, name).unwrap_or_default();
         let arguments = entry.entries("args").iter();
         return Some(
            arguments
               .filter_map(|name| name.as_text().map(str::to_string))
               .collect(),
         );
      }

      stat_formulas(&ruleset)
         .iter()
         .any(|own| own == name)
         .then(|| owned(&STAT_INPUTS))
   }

   /// A formula's inputs with the range the ruleset gives each.
   pub fn formula_inputs(&self, name: &str) -> Vec<(String, Option<Json>)> {
      let ruleset = self.ruleset().data();
      let ranges = ruleset.get("inputs");
      let names = self.input_names(name).unwrap_or_default().into_iter();
      names
         .map(|input| {
            let range = ranges.and_then(|ranges| ranges.get(&input)).cloned();
            (input, range)
         })
         .collect()
   }

   /// A formula's value for some inputs.
   pub fn formula(&self, name: &str, inputs: &InputValues) -> Outcome<i64> {
      let ruleset = self.compile_ruleset()?;
      let unknown = || StudioError::new(format!("unknown formula {}", repr_text(name)));
      let missing: Vec<String> = self
         .input_names(name)
         .ok_or_else(unknown)?
         .into_iter()
         .filter(|input| !inputs.contains_key(input))
         .collect();

      if !missing.is_empty() {
         refuse!("{name} needs {}", missing.join(", "));
      }

      ruleset.formula(name).ok_or_else(unknown)?.run(inputs)
   }

   /// What calls or names a formula of the game's own.
   pub fn formula_users(&self, name: &str) -> Vec<String> {
      let mut found = Vec::new();
      let ruleset = self.ruleset().data();
      let of = |key: &str| ruleset.get(key).and_then(Json::as_object).into_iter().flatten();

      for (pipeline, steps) in of("pipelines") {
         for (index, step) in steps.as_array().into_iter().flatten().enumerate() {
            let texts = ["expr", "span"].map(|key| step.get(key).map_or(String::new(), json::plain));

            if step.as_object().is_some() && calls(&texts.join(" "), name) {
               found.push(format!("pipeline {pipeline} step {index}"));
            }
         }
      }

      for (other, formula) in of(FORMULAS_KEY) {
         let text = formula.get("expr").map_or(String::new(), json::plain);

         if other != name && calls(&text, name) {
            found.push(format!("formula {other}"));
         }
      }

      let shown = |entry: &Json| entry.get("name").map_or("None".to_string(), json::plain);

      for resource in self.list("resources").iter() {
         for key in ["max", "regen"] {
            if resource.text(key) == Some(name) {
               found.push(format!("resource {} {key}", shown(resource)));
            }
         }
      }

      for entry in self.list("moves").iter() {
         let costs = entry.get("cost").and_then(Json::as_object).into_iter().flatten();

         for (resource, amount) in costs {
            if amount.as_text() == Some(name) {
               found.push(format!("move {} cost {resource}", shown(entry)));
            }
         }
      }

      if self
         .value("training")
         .is_some_and(|training| training.text("gain") == Some(name))
      {
         found.push("training gain".to_string());
      }

      found
   }

   /// Removes a formula of the game's own that nothing uses, inside a step of the ruleset.
   pub fn remove_formula(&self, name: &str) -> Outcome<()> {
      let known = named_formulas(&self.ruleset().data());

      if !known.iter().any(|own| own == name) {
         let known = if known.is_empty() {
            "none".to_string()
         } else {
            known.join(", ")
         };
         refuse!("no named formula {} (named formulas: {known})", repr_text(name));
      }

      let users = self.formula_users(name);

      if !users.is_empty() {
         let shown = &users[..users.len().min(REFERENCES_SHOWN)];
         refuse!(
            "formula {} is still called by: {}",
            repr_text(name),
            shown.join(", ")
         );
      }

      self.ruleset().amend(|ruleset| {
         ruleset.object_or_new(FORMULAS_KEY).remove(name);
      });
      Ok(())
   }
}

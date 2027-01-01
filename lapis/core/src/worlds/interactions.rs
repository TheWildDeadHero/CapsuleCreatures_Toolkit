//! The world's cell interactions: which script runs when the player faces a cell of a behavior and presses A, when
//! no object and no sign answers. The first rule that holds counts.

use std::collections::HashMap;

use super::field::modes;
use super::format::DEFAULT_BEHAVIOR;
use super::{World, script_names};
use crate::compilers::script_names::ScriptNames;
use crate::compilers::world::rules::{is_truthy, plain_text};
use crate::compilers::world::settings;
use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr};
use crate::refuse;

const RULES_KEY: &str = "interactions";

/// The fields a rule needs.
pub const REQUIRED: [&str; 2] = ["behavior", "script"];

/// The conditions that name something.
pub const NAMED_CONDITIONS: [&str; 3] = ["facing", "vehicle", "flag"];

/// The conditions that are on or off.
pub const SWITCHES: [&str; 2] = ["same_level", "after_actions"];

/// The behaviors a rule can name.
pub fn behavior_names(world: &Json) -> Vec<String> {
   let Some(behaviors) = world.list("behaviors") else {
      return vec![DEFAULT_BEHAVIOR.to_string()];
   };
   let names = behaviors.iter().filter_map(|behavior| behavior.get("name"));
   names
      .filter(|name| is_truthy(Some(name)))
      .map(plain_text)
      .collect()
}

/// The movement modes a rule can name.
pub fn mode_names(world: &Json) -> Vec<String> {
   let mut names = modes::names(world);
   names.retain(|name| !name.is_empty());
   names
}

/// The rules, in the order they are tried.
pub fn rules(world: &Json) -> &[Json] {
   world.entries(RULES_KEY)
}

fn compile(world: &Json, rules: &[Json], names: &ScriptNames) -> Outcome<()> {
   let holder = Json::object([(RULES_KEY, Json::Array(rules.to_vec()))]);
   settings::read_interactions(&holder, &behavior_names(world), &mode_names(world), names)?;
   Ok(())
}

/// A name that stands in for a missing one while the rest of a rule is checked.
const STAND_IN: &str = "?";

/// Checks rules while they are written: every name of a script or a flag counts as one.
fn check(world: &Json, rules: &[Json]) -> Outcome<()> {
   let named = |key: &str| -> HashMap<String, i64> {
      let names = rules.iter().filter_map(|rule| rule.text(key)).chain([STAND_IN]);
      names.zip(0..).map(|(name, id)| (name.to_string(), id)).collect()
   };
   let any = ScriptNames {
      scripts: Some(named("script")),
      flags: named("flag"),
      ..ScriptNames::default()
   };
   let is_named = |name: Option<&Json>| name.and_then(Json::as_text).is_some_and(|name| !name.is_empty());

   for (i, rule) in rules.iter().enumerate() {
      let (key, problem) = if !is_named(rule.get("script")) {
         ("script", "a rule names its script")
      } else if rule.given("flag").is_some() && !is_named(rule.get("flag")) {
         ("flag", "flag names a flag")
      } else {
         continue;
      };

      // What is wrong before it is said first.
      let mut until = rules[..=i].to_vec();
      until[i].set(key, STAND_IN);
      compile(world, &until, &any)?;
      refuse!("world interaction {i}: {problem}");
   }

   compile(world, rules, &any)
}

/// A rule in the manifest's order, without the conditions that ask for nothing.
fn cleaned(rule: &Json) -> Json {
   let mut out = JsonObject::new();

   for key in REQUIRED.into_iter().chain(NAMED_CONDITIONS) {
      if let Some(value) = rule.given(key).filter(|value| value.as_text() != Some("")) {
         out.insert(key.to_string(), value.clone());
      }
   }

   for key in SWITCHES {
      let is_off = |value: &&Json| matches!(value, Json::Bool(false) | Json::Integer(0));

      if let Some(value) = rule.given(key).filter(|value| !is_off(value)) {
         out.insert(key.to_string(), value.clone());
      }
   }

   Json::Object(out)
}

fn store(world: &mut Json, rules: Vec<Json>) -> Outcome<()> {
   check(world, &rules)?;

   if rules.is_empty() {
      world.remove(RULES_KEY);
   } else {
      world.set(RULES_KEY, Json::Array(rules));
   }

   Ok(())
}

/// Adds a rule with some fields, at a place in the order or last. Gives its place.
pub fn add(world: &mut Json, fields: &[(&str, Json)], place: Option<i64>) -> Outcome<usize> {
   let mut listed = rules(world).to_vec();
   let last = listed.len();
   let place = place.map_or(last, |place| usize::try_from(place).unwrap_or(0).min(last));
   listed.insert(place, cleaned(&Json::object([]).with(fields)));
   store(world, listed)?;
   Ok(place)
}

fn known(rules: &[Json], index: i64) -> Outcome<usize> {
   match usize::try_from(index).ok().filter(|index| *index < rules.len()) {
      Some(index) => Ok(index),
      None => refuse!("no interaction rule {index}"),
   }
}

/// Changes fields of a rule; null, "" and false take a condition away.
pub fn set(world: &mut Json, index: i64, fields: &[(&str, Json)]) -> Outcome<()> {
   let mut listed = rules(world).to_vec();
   let index = known(&listed, index)?;
   listed[index] = cleaned(&listed[index].clone().with(fields));
   store(world, listed)
}

/// Removes a rule.
pub fn remove(world: &mut Json, index: i64) -> Outcome<()> {
   let mut listed = rules(world).to_vec();
   listed.remove(known(&listed, index)?);
   store(world, listed)
}

/// Moves a rule earlier (-1) or later (1). Gives its new place.
pub fn shift(world: &mut Json, index: i64, by: isize) -> Outcome<usize> {
   let mut listed = rules(world).to_vec();
   let index = known(&listed, index)?;
   let place = index.saturating_add_signed(by).min(listed.len() - 1);
   let rule = listed.remove(index);
   listed.insert(place, rule);
   store(world, listed)?;
   Ok(place)
}

/// What the build refuses in the rules ("error: ..."), and rules that never run ("warning: ...").
pub fn problems(world: &World) -> Vec<String> {
   let file = world.file().data();
   let rules = rules(&file);
   let mut found = Vec::new();

   if rules.is_empty() {
      return found;
   }

   let compiled = match script_names::of(world) {
      Ok(names) => compile(&file, rules, &names),
      Err(_) if script_names::manifest(world).is_none() => compile(&file, rules, &ScriptNames::default()),
      Err(problem) => {
         found.push(format!("warning: scripts and flags not checked: {problem}"));
         check(&file, rules)
      }
   };

   if let Err(problem) = compiled {
      found.push(format!("error: {problem}"));
      return found;
   }

   for (i, rule) in rules.iter().enumerate() {
      if let Some(earlier) = rules[..i].iter().position(|earlier| covers(earlier, rule)) {
         let part = |key: &str| rule.get(key).map_or("None".to_string(), plain_text);
         found.push(format!(
            "warning: rule {i} ({} -> {}) never runs: rule {earlier} is tried first and holds whenever it does",
            part("behavior"),
            part("script")
         ));
      }
   }

   found
}

/// Whether an earlier rule holds whenever a later one does.
fn covers(earlier: &Json, later: &Json) -> bool {
   let is_on = |rule: &Json, key: &str| is_truthy(rule.get(key));
   let is_as_wide = |key: &&str| {
      let asked = earlier.given(key);
      asked.is_none() || asked == later.given(key)
   };
   earlier.get("behavior") == later.get("behavior")
      && is_on(earlier, "after_actions") == is_on(later, "after_actions")
      && NAMED_CONDITIONS.iter().all(is_as_wide)
      && (!is_on(earlier, "same_level") || is_on(later, "same_level"))
}

/// A rule as a line of text.
pub fn describe(rule: &Json) -> String {
   let behavior = rule.get("behavior").map_or("None".to_string(), repr);
   let mut parts = vec![format!("facing a {behavior} cell")];
   let given = |key: &str| {
      let value = rule.get(key).filter(|value| is_truthy(Some(value)));
      value.map(plain_text)
   };

   if let Some(facing) = given("facing") {
      parts.push(format!("facing {facing}"));
   }

   if let Some(vehicle) = given("vehicle") {
      parts.push(format!("as {vehicle}"));
   }

   if let Some(flag) = given("flag") {
      parts.push(format!("flag {flag} set"));
   }

   if given("same_level").is_some() {
      parts.push("same level".to_string());
   }

   if given("after_actions").is_some() {
      parts.push("after the field actions".to_string());
   }

   let script = rule.get("script").map_or("None".to_string(), plain_text);
   format!("{} -> {script}", parts.join(", "))
}

/// The rules as lines of text.
pub fn lines(world: &Json) -> Vec<String> {
   let rules = rules(world).iter().enumerate();
   rules
      .map(|(i, rule)| format!("{i}: {}", describe(rule)))
      .collect()
}

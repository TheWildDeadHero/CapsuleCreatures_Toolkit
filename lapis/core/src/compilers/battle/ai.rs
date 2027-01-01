//! How a battle's parties decide what to do.

use super::common::{I16_MAX, U8_MAX, check_keys, integer, joined, name_of, position};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The lowest number of two bytes with a sign.
const I16_MIN: i64 = -I16_MAX - 1;

/// The rules that score moves.
pub const RULES: [&str; 8] = [
   "noise",
   "damage",
   "avoid_useless",
   "status",
   "status_move",
   "save_resources",
   "pipeline",
   "hook",
];

/// The rules that decide to switch.
pub const SWITCH_RULES: [&str; 2] = ["below", "hook"];

/// The rules that decide to use an item.
pub const ITEM_RULES: [&str; 2] = ["below_hp", "hook"];

/// The key that names an item rule's item.
pub const ITEM_KEY: &str = "item";

/// A number of a rule.
#[derive(Clone, Copy, Debug)]
pub struct RuleArgument {
   /// Its key.
   pub key: &'static str,
   /// Lowest and highest.
   pub range: (i64, i64),
   /// What it is when the rule does not say; nothing for a veto that is off.
   pub default: Option<i64>,
}

/// The kinds of a list of rules, with the numbers each takes.
type RuleKinds = &'static [(&'static str, &'static [RuleArgument])];

const fn argument(key: &'static str, lowest: i64, highest: i64, default: Option<i64>) -> RuleArgument {
   RuleArgument {
      key,
      range: (lowest, highest),
      default,
   }
}

/// The numbers of the rules that score moves, in the order they are stored.
pub const RULE_ARGUMENTS: [(&str, &[RuleArgument]); 8] = [
   ("noise", &[argument("max", 1, I16_MAX, Some(16))]),
   (
      "damage",
      &[
         argument("weight", 0, U8_MAX, Some(4)),
         argument("ko_bonus", 0, I16_MAX, Some(40)),
      ],
   ),
   ("avoid_useless", &[]),
   ("status", &[argument("score", I16_MIN, I16_MAX, Some(60))]),
   ("status_move", &[argument("score", I16_MIN, I16_MAX, Some(8))]),
   ("save_resources", &[argument("whole_pool", 0, I16_MAX, Some(40))]),
   ("pipeline", &[argument("veto_below", I16_MIN + 1, I16_MAX, None)]),
   ("hook", &[]),
];

/// The numbers of the rules that decide to switch.
pub const SWITCH_ARGUMENTS: [(&str, &[RuleArgument]); 2] = [
   ("below", &[argument("score", I16_MIN, I16_MAX, Some(0))]),
   ("hook", &[]),
];

/// The numbers of the rules that decide to use an item.
pub const ITEM_ARGUMENTS: [(&str, &[RuleArgument]); 2] = [
   ("below_hp", &[argument("percent", 1, 100, Some(25))]),
   ("hook", &[argument("margin", I16_MIN, I16_MAX, Some(0))]),
];

/// The number of a veto that is off.
pub const NO_VETO: i64 = I16_MIN;

/// Most profiles.
pub const MAX_AI_PROFILES: usize = 32;

/// Most rules of a profile's list.
pub const MAX_AI_RULES: usize = 16;

/// The pipeline a pipeline rule runs.
pub const AI_PIPELINE: &str = "ai_score";

/// The name of the profile a battle without profiles has.
const DEFAULT_PROFILE: &str = "default";

/// The rules every migrated profile has.
const ALWAYS_RULES: [&str; 2] = ["noise", "status_move"];

/// The old flags of a party, each now a rule of the same name.
pub const FLAG_RULES: [&str; 4] = ["damage", "avoid_useless", "status", "save_resources"];

/// The order of a migrated profile's rules.
const FLAG_ORDER: [&str; 6] = [
   "noise",
   "damage",
   "avoid_useless",
   "status",
   "status_move",
   "save_resources",
];

/// Said for a party that still has flags.
const MIGRATION: &str = "party AI flags are a profile now: run tools/battle_ai.py BATTLE.json";

/// The keys of a profile.
const PROFILE_KEYS: [&str; 5] = ["name", "default", "rules", "switching", "items"];

/// The keys of a rule.
const RULE_KEYS: [&str; 10] = [
   "rule",
   "max",
   "weight",
   "ko_bonus",
   "score",
   "whole_pool",
   "veto_below",
   "percent",
   "margin",
   ITEM_KEY,
];

/// The rules some old flags stand for.
pub fn flag_rules(flags: &[&str]) -> Outcome<Json> {
   if let Some(flag) = flags.iter().find(|flag| !FLAG_RULES.contains(flag)) {
      refuse!(
         "unknown AI flag {} (flags: {})",
         repr_text(flag),
         FLAG_RULES.join(", ")
      );
   }

   let wanted = FLAG_ORDER
      .into_iter()
      .filter(|rule| ALWAYS_RULES.contains(rule) || flags.contains(rule));
   Ok(Json::array(
      wanted.map(|rule| Json::object([("rule", rule.into())])),
   ))
}

/// The profiles of a battle that has none.
pub fn default_profiles() -> Json {
   Json::array([Json::object([
      ("name", DEFAULT_PROFILE.into()),
      (
         "rules",
         Json::array(ALWAYS_RULES.map(|rule| Json::object([("rule", rule.into())]))),
      ),
   ])])
}

/// A compiled rule: its kind and two numbers.
fn compile_rule(entry: &Json, kinds: RuleKinds, first: usize, is_item: bool, at: &str) -> Outcome<[i64; 3]> {
   check_keys(entry, &RULE_KEYS, at)?;
   let names: Vec<&str> = kinds.iter().map(|(name, _)| *name).collect();
   let Some(kind) = position(&names, entry.get("rule")) else {
      refuse!("{at}.rule: one of {}", names.join(", "));
   };
   let (name, arguments) = kinds[kind];

   if entry.has(ITEM_KEY) && !is_item {
      refuse!("{at}: only an item-use rule names an {}", repr_text(ITEM_KEY));
   }

   let mut given: Vec<&str> = entry
      .as_object()
      .into_iter()
      .flatten()
      .map(|(key, _)| key.as_str())
      .filter(|key| !["rule", ITEM_KEY].contains(key))
      .collect();
   given.sort_unstable();

   if let Some(key) = given
      .into_iter()
      .find(|key| arguments.iter().all(|own| own.key != *key))
   {
      refuse!(
         "{at}: a {name} rule takes {} (not {})",
         joined(arguments.iter().map(|own| own.key), "no numbers"),
         repr_text(key)
      );
   }

   let mut compiled = [(first + kind) as i64, 0, 0];

   for (own, slot) in arguments.iter().zip(&mut compiled[1..]) {
      *slot = match entry.get(own.key) {
         Some(value) => integer(value, own.range.0, own.range.1, &format!("{at}.{}", own.key))?,
         None => own.default.unwrap_or(NO_VETO),
      };
   }

   Ok(compiled)
}

fn rule_list<'a>(entry: &'a Json, key: &str, at: &str) -> Outcome<&'a [Json]> {
   match entry.get(key) {
      None => Ok(&[]),
      Some(Json::Array(rules)) if rules.len() <= MAX_AI_RULES => Ok(rules),
      Some(_) => refuse!("{at}.{key}: a list of at most {MAX_AI_RULES} rules"),
   }
}

fn compile_profile(entry: &Json, name: &str, at: &str, pipelines: &[&str], items: &[&str]) -> Outcome<Json> {
   let mut profile = Json::object([("name", name.into())]);
   let lists: [(&str, RuleKinds, usize); 2] = [
      ("rules", &RULE_ARGUMENTS, 0),
      ("switching", &SWITCH_ARGUMENTS, RULES.len()),
   ];

   for (key, kinds, first) in lists {
      let rules = rule_list(entry, key, at)?;
      let mut compiled = Vec::new();

      for (index, rule) in rules.iter().enumerate() {
         let place = format!("{at}.{key}[{index}]");
         compiled.push(Json::array(compile_rule(rule, kinds, first, false, &place)?));
      }

      let runs_pipeline = rules.iter().any(|rule| rule.text("rule") == Some("pipeline"));

      if runs_pipeline && !pipelines.contains(&AI_PIPELINE) {
         refuse!(
            "{at}.rules: a pipeline rule runs the ruleset's {AI_PIPELINE} pipeline; the ruleset has none"
         );
      }

      profile.set(key, Json::Array(compiled));
   }

   let mut compiled = Vec::new();

   for (index, rule) in rule_list(entry, "items", at)?.iter().enumerate() {
      let place = format!("{at}.items[{index}]");
      let first = RULES.len() + SWITCH_RULES.len();
      let [kind, argument, _] = compile_rule(rule, &ITEM_ARGUMENTS, first, true, &place)?;
      let given = rule.get(ITEM_KEY);
      let Some(item) = position(items, given) else {
         refuse!(
            "{place}.{ITEM_KEY}: an item of the battle ({}), got {}",
            joined(items, "none"),
            repr(given.unwrap_or(&Json::Null))
         );
      };
      compiled.push(Json::array([kind, argument, item as i64 + 1]));
   }

   profile.set("items", Json::Array(compiled));
   Ok(profile)
}

/// Compiles the profiles.
pub fn compile_ai_profiles(
   entries: Option<&Json>,
   at: &str,
   pipelines: &[&str],
   items: &[&str],
) -> Outcome<Json> {
   let usual = default_profiles();
   let given = entries.filter(|entries| !entries.is_null());
   let entries = given.unwrap_or(&usual).as_array();
   let Some(entries) = entries.filter(|list| (1..=MAX_AI_PROFILES).contains(&list.len())) else {
      refuse!("{at}: ai_profiles must be a list of 1 to {MAX_AI_PROFILES} profiles");
   };
   let mut profiles: Vec<Json> = Vec::new();
   let mut default = None;

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: ai_profiles[{index}]");
      check_keys(entry, &PROFILE_KEYS, &place)?;
      let is_free = |name: &&str| !name.is_empty() && profiles.iter().all(|own| name_of(own) != *name);
      let Some(name) = entry.text("name").filter(is_free) else {
         refuse!("{place}: needs a name of its own");
      };
      let is_default = entry.get("default").map_or(Some(false), Json::as_bool);
      let Some(is_default) = is_default else {
         refuse!("{place}.default: true or false");
      };

      if is_default {
         if let Some::<usize>(other) = default {
            refuse!(
               "{place}.default: only one profile is the default ({} is)",
               repr_text(name_of(&profiles[other]))
            );
         }

         default = Some(index);
      }

      profiles.push(compile_profile(entry, name, &place, pipelines, items)?);
   }

   Ok(Json::object([
      ("names", Json::array(profiles.iter().map(name_of))),
      ("profiles", Json::Array(profiles)),
      ("default", default.unwrap_or_default().into()),
      ("given", given.is_some().into()),
   ]))
}

/// The number of the profile a party names.
pub fn party_profile(name: Option<&Json>, profiles: &Json, at: &str) -> Outcome<usize> {
   let name = match name {
      None | Some(Json::Null) => {
         return Ok(profiles.integer("default").unwrap_or_default() as usize);
      }
      Some(Json::Array(_)) => refuse!("{at}.ai: {MIGRATION}"),
      Some(name) => name,
   };
   let names = profiles.entries("names");
   names.iter().position(|own| own == name).ok_or_else(|| {
      let known = joined(names.iter().filter_map(Json::as_text), "");
      StudioError::new(format!(
         "{at}.ai: unknown AI profile {} (ai_profiles: {known})",
         repr(name)
      ))
   })
}

/// Checks that the items profiles use can be used in battle, and score themselves when a rule asks them to.
pub fn check_ai_items(
   profiles: &Json,
   items: &[Json],
   hooks: &[Vec<&str>],
   item_names: &[String],
   at: &str,
) -> Outcome<()> {
   let hook_kind = (RULES.len() + SWITCH_RULES.len() + 1) as i64;

   for profile in profiles.entries("profiles") {
      for (index, rule) in profile.entries("items").iter().enumerate() {
         let at = format!("{at}: ai_profiles {} items[{index}]", repr_text(name_of(profile)));
         let number = |index: usize| rule.as_array().and_then(|rule| rule[index].as_integer());
         let (kind, item) = (number(0), number(2).unwrap_or_default() as usize);
         let shown = repr_text(&item_names[item - 1]);

         if !matches!(items[item].text("use"), Some("battle" | "both")) {
            refuse!("{at}: {shown} is not used in battle (its use is battle or both)");
         }

         if kind == Some(hook_kind) && !hooks[item].contains(&"ai_score") {
            refuse!("{at}: a hook rule runs {shown}'s own ai_score handler; it has none");
         }
      }
   }

   Ok(())
}

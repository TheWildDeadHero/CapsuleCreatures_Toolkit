//! The structure's field rules: timed effects, field actions and what happens every few steps.

use super::super::language::index_in;
use super::{is_short, keys, label, own_name, records, word};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

use super::super::super::manifests::shown;

/// What a [`FieldEffect`] counts, in the engine's order.
pub const UNITS: [&str; 2] = ["steps", "minutes"];

/// What starting a running [`FieldEffect`] does, in the engine's order.
pub const STACKS: [&str; 3] = ["refresh", "add", "refuse"];

/// What a [`FieldAction`] may be about, in the engine's order.
pub const TARGETS: [&str; 4] = ["none", "behavior", "object", "tag"];

/// What a step effect does to a member without hit points, in the engine's order.
pub const DAMAGE_RULES: [&str; 2] = ["faint", "survive"];

/// The moments a step effect may show a message at.
pub const STEP_MOMENTS: [&str; 3] = ["hurt", "survived", "fainted"];

/// The highest value of a step effect's outcome variable.
pub const LAST_OUTCOME: usize = STEP_MOMENTS.len();

/// The most a timed effect counts.
pub const MAX_AMOUNT: i64 = 0xFFFF;

/// Most timed effects, and most field actions.
const MAX_RECORDS: usize = 32;

/// Most step effects.
const MAX_STEP_EFFECTS: usize = 16;

/// Most steps between two runs of a step effect.
const MAX_EVERY: i64 = 0xFFFF;

/// Longest label.
const MAX_LABEL: usize = 16;

/// Longest message of an effect's end.
const MAX_EXPIRY: usize = 200;

/// Longest question of an action.
const MAX_PROMPT: usize = 120;

/// The message number that names none.
const NO_MESSAGE: u8 = 0xFF;

/// Names a step effect cannot take: the variables of all of them have these.
const RESERVED_STEP_NAMES: [&str; 2] = ["member", "outcome"];

/// The engine's own messages in the order of their numbers.
const MESSAGES: [&str; 48] = [
   "appeared",
   "party_challenge",
   "send_out",
   "party_sends",
   "come_back",
   "used_move",
   "missed",
   "no_effect",
   "super_effective",
   "not_very_effective",
   "critical",
   "hit_count",
   "fainted",
   "stat_up",
   "stat_up2",
   "stat_down",
   "stat_down2",
   "stat_max",
   "stat_min",
   "confused",
   "confusion_hit",
   "confusion_end",
   "became_confused",
   "already_confused",
   "flinched",
   "protected",
   "protect_start",
   "recoil",
   "drained",
   "healed",
   "hp_full",
   "failed",
   "no_target",
   "passive",
   "item_used",
   "absorbed",
   "exp_gained",
   "level_up",
   "learned",
   "not_learned",
   "got_away",
   "cant_escape",
   "escape_blocked",
   "party_defeated",
   "reward",
   "out_of_creatures",
   "no_usable_move",
   "blocked",
];

/// The messages a battle may leave out.
const OPTIONAL_MESSAGES: [&str; 15] = [
   "super_effective",
   "not_very_effective",
   "hit_count",
   "confused",
   "confusion_hit",
   "confusion_end",
   "became_confused",
   "already_confused",
   "flinched",
   "protected",
   "protect_start",
   "recoil",
   "drained",
   "healed",
   "hp_full",
];

/// A message that is gone.
const RETIRED_MESSAGE: &str = "no_pp";

/// Something that lasts a number of steps or minutes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldEffect {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// The place of its unit in [`UNITS`].
   pub unit: usize,
   /// The place of its rule in [`STACKS`].
   pub stack: usize,
   /// What is shown when it ends.
   pub expiry: Option<String>,
   /// Whether it survives a save.
   pub persists: bool,
}

/// Something a party member does in the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldAction {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// Who can do it.
   pub requires: Option<String>,
   /// The place of its target's kind in [`TARGETS`].
   pub target: usize,
   /// The target's name.
   pub target_name: String,
   /// Whether it asks first.
   pub asks: bool,
   /// Its own question.
   pub prompt: Option<String>,
   /// The script it runs.
   pub script: String,
}

/// Something that happens every few steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepEffect {
   /// Its name.
   pub name: String,
   /// What menus show.
   pub label: String,
   /// The steps between two runs.
   pub every: i64,
   /// The place of its rule in [`DAMAGE_RULES`].
   pub damage: usize,
   /// The numbers of its messages, by [`STEP_MOMENTS`].
   pub messages: [u8; STEP_MOMENTS.len()],
   /// The script it runs.
   pub script: Option<String>,
}

impl FieldAction {
   /// The question it asks.
   pub fn question(&self) -> String {
      self
         .prompt
         .clone()
         .unwrap_or_else(|| format!("Use {}?", self.label))
   }
}

/// Reads the timed effects of a structure manifest.
pub fn field_effects(value: Option<&Json>, file: &str) -> Outcome<Vec<FieldEffect>> {
   let at = format!("{file}: field_effects");
   let list = records(
      value,
      MAX_RECORDS,
      &format!("{at} must be a list of at most {MAX_RECORDS} records"),
   )?;
   let allowed = ["name", "label", "unit", "stack", "expiry", "persists"];
   let mut names = Vec::new();
   let mut found = Vec::new();

   for (i, record) in list.iter().enumerate() {
      let at = format!("{at}[{i}]");
      keys::check(Some(record), &allowed, &at)?;
      let name = own_name(record, &names, &at)?;
      names.push(name.clone());
      let label = label(record, &name, MAX_LABEL, &at)?;
      let unit = word(record, "unit", &UNITS, None, &at)?;
      let stack = word(record, "stack", &STACKS, Some(STACKS[0]), &at)?;
      let expiry = is_short(record.given("expiry"), MAX_EXPIRY).map(str::to_string);

      if expiry.is_none() && record.given("expiry").is_some() {
         refuse!("{at}.expiry: a message of 1 to {MAX_EXPIRY} letters");
      }

      let Some(persists) = record.get("persists").map_or(Some(true), Json::as_bool) else {
         refuse!("{at}.persists: true or false");
      };
      found.push(FieldEffect {
         name,
         label,
         unit,
         stack,
         expiry,
         persists,
      });
   }

   Ok(found)
}

/// Reads the field actions of a structure manifest.
pub fn field_actions(value: Option<&Json>, file: &str) -> Outcome<Vec<FieldAction>> {
   let at = format!("{file}: field_actions");
   let list = records(
      value,
      MAX_RECORDS,
      &format!("{at} must be a list of at most {MAX_RECORDS} records"),
   )?;
   let allowed = [
      "name",
      "label",
      "requires",
      "target",
      "ask",
      "prompt",
      "script",
      "allow_eggs",
   ];
   let mut names = Vec::new();
   let mut found = Vec::new();

   for (i, record) in list.iter().enumerate() {
      let at = format!("{at}[{i}]");
      keys::check(Some(record), &allowed, &at)?;
      let name = own_name(record, &names, &at)?;
      names.push(name.clone());
      let label = label(record, &name, MAX_LABEL, &at)?;
      let requires = record
         .text("requires")
         .filter(|text| !text.trim().is_empty())
         .map(str::to_string);

      if requires.is_none() && record.given("requires").is_some() {
         refuse!("{at}.requires: an expression over a party member and the game state");
      }

      let (target, target_name) = action_target(record.given("target"), &at)?;
      let Some(asks) = record.get("ask").map_or(Some(true), Json::as_bool) else {
         refuse!("{at}.ask: true or false");
      };
      let prompt = is_short(record.given("prompt"), MAX_PROMPT).map(str::to_string);

      if prompt.is_none() && record.given("prompt").is_some() {
         refuse!("{at}.prompt: a question of 1 to {MAX_PROMPT} letters");
      }

      let Some(script) = record.text("script").filter(|script| !script.is_empty()) else {
         refuse!("{at}.script: the script it runs");
      };
      found.push(FieldAction {
         name,
         label,
         requires,
         target,
         target_name,
         asks,
         prompt,
         script: script.to_string(),
      });
   }

   Ok(found)
}

fn action_target(value: Option<&Json>, at: &str) -> Outcome<(usize, String)> {
   let Some(value) = value else {
      return Ok((0, String::new()));
   };
   let kinds = &TARGETS[1..];
   keys::check(Some(value), kinds, &format!("{at}.target"))?;
   let entries = value.as_object();
   let named = entries
      .filter(|entries| entries.len() == 1)
      .and_then(|entries| entries.first())
      .and_then(|(kind, name)| Some((index_in(&TARGETS, kind)?, name.as_text()?)))
      .filter(|(_, name)| !name.is_empty());

   match named {
      Some((kind, name)) => Ok((kind, name.to_string())),
      None => refuse!(
         "{at}.target: one of {{{}: NAME}}, or null (a menu action)",
         kinds.join(", ")
      ),
   }
}

/// The messages a battle can name; the place of one is its number.
fn declared_messages(battle: &Json) -> Vec<&str> {
   let given = battle.get("messages");
   let is_given = |key: &str| given.is_some_and(|given| given.has(key));
   let engine = MESSAGES.iter().map(|&key| {
      if OPTIONAL_MESSAGES.contains(&key) && !is_given(key) {
         ""
      } else {
         key
      }
   });
   let own = given
      .and_then(Json::as_object)
      .into_iter()
      .flat_map(|given| given.keys().map(String::as_str))
      .filter(|key| !MESSAGES.contains(key) && *key != RETIRED_MESSAGE);
   engine.chain(own).collect()
}

/// Reads the step effects of a battle.
pub fn step_effects(battle: &Json, file: &str) -> Outcome<Vec<StepEffect>> {
   let messages = declared_messages(battle);
   let at = format!("{file}: step_effects");
   let list = records(
      battle.given("step_effects"),
      MAX_STEP_EFFECTS,
      &format!("{at} must be a list of at most {MAX_STEP_EFFECTS} records"),
   )?;
   let allowed = [
      "name",
      "label",
      "every",
      "damage",
      "messages",
      "script",
      "allow_eggs",
   ];
   let mut names = Vec::new();
   let mut found = Vec::new();

   for (i, record) in list.iter().enumerate() {
      let at = format!("{at}[{i}]");
      keys::check(Some(record), &allowed, &at)?;
      let name = own_name(record, &names, &at)?;

      if RESERVED_STEP_NAMES.contains(&name.as_str()) {
         refuse!(
            "{at}: '{name}' is taken (the implicit variable {} is the step effects' own)",
            super::super::implicit::step_variable(&name)
         );
      }

      names.push(name.clone());
      let label = label(record, &name, MAX_LABEL, &at)?;
      let Some(every) = record
         .integer("every")
         .filter(|every| (1..=MAX_EVERY).contains(every))
      else {
         refuse!("{at}.every: the steps between two runs, 1 to {MAX_EVERY}");
      };
      let damage = word(record, "damage", &DAMAGE_RULES, Some(DAMAGE_RULES[0]), &at)?;
      let script = record
         .text("script")
         .filter(|script| !script.is_empty())
         .map(str::to_string);
      let numbers = step_messages(record, &messages, &at)?;

      if script.is_none() && record.given("script").is_some() {
         refuse!("{at}.script: the name of a game script (or leave it out)");
      }

      found.push(StepEffect {
         name,
         label,
         every,
         damage,
         messages: numbers,
         script,
      });
   }

   Ok(found)
}

fn step_messages(record: &Json, known: &[&str], at: &str) -> Outcome<[u8; STEP_MOMENTS.len()]> {
   let mut numbers = [NO_MESSAGE; STEP_MOMENTS.len()];

   if !record.has("messages") {
      return Ok(numbers);
   }

   let given = record.get("messages");
   keys::check(given, &STEP_MOMENTS, &format!("{at}.messages"))?;

   for (moment, number) in STEP_MOMENTS.iter().zip(&mut numbers) {
      let Some(key) = given.and_then(|given| given.given(moment)) else {
         continue;
      };
      let place = key
         .as_text()
         .filter(|key| !key.is_empty())
         .and_then(|key| index_in(known, key));

      match place {
         Some(place) => *number = place as u8,
         None => refuse!(
            "{at}.messages.{moment}: {} is not one of the battle's messages",
            shown(Some(key))
         ),
      }
   }

   Ok(numbers)
}

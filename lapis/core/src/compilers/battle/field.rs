//! What a battle's data does outside of battles: the lead, field effects, field actions and step effects.

use indexmap::IndexMap;

use super::common::{
   NONE8, NONE16, check_keys, constant_name, flag_or, is_lower_name, name_of, part, position,
};
use super::growth::{Growth, InputSource, WhenScope, compile_rule};
use super::texts::{MessageNames, message_position};
use crate::compilers::ruleset::Range;
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The structure's rules for the creature that leads.
pub const LEAD_KEY: &str = "lead";

/// The lead's rule for the hooks of encounters.
pub const HOOK_WHEN_KEY: &str = "hook_when";

/// The structure's field effects.
pub const FIELD_EFFECTS_KEY: &str = "field_effects";

/// What a field effect counts down in.
pub const UNITS: [&str; 2] = ["steps", "minutes"];

/// What starting a running field effect does.
pub const STACKS: [&str; 3] = ["refresh", "add", "refuse"];

/// Most field effects.
pub const MAX_FIELD_EFFECTS: usize = 32;

/// Longest label.
pub const MAX_LABEL_CHARS: usize = 16;

/// Longest message for the end of a field effect.
pub const MAX_EXPIRY_CHARS: usize = 200;

/// Most a field effect counts.
pub const MAX_AMOUNT: i64 = 0xFFFF;

/// The flag of a field effect that saves keep.
const PERSISTS: i64 = 1;

/// The trigger of the lead's and field actions' rules.
pub const LEAD_TRIGGER: &str = "script";

/// No rule for the lead or field actions.
pub const NO_RULE: i64 = NONE16;

/// The structure's field actions.
pub const FIELD_ACTIONS_KEY: &str = "field_actions";

/// What a field action aims at.
pub const TARGET_KINDS: [&str; 4] = ["none", "behavior", "object", "tag"];

/// The keys of a field action's target.
const TARGET_KEYS: [&str; 3] = ["behavior", "object", "tag"];

/// Most field actions.
pub const MAX_FIELD_ACTIONS: usize = 32;

/// Most flags and variables that rules read.
const MAX_GAME_REFERENCES: usize = 64;

/// Longest question before a field action.
pub const MAX_PROMPT_CHARS: usize = 120;

/// The question before a field action that has none; it holds the action's label.
pub const DEFAULT_PROMPT: &str = "Use {label}?";

/// The variable with the member that does a field action.
pub const ACTION_MEMBER_VARIABLE: &str = "field_action_member";

/// Before the words for the moves a creature knows.
pub const KNOWS_PREFIX: &str = "knows.";

/// The input that is a creature's passive.
pub const PASSIVE_INPUT: &str = "passive";

/// Before the words for passives.
const PASSIVE_PREFIX: &str = "passive.";

/// The kinds of game state a rule can read.
pub const GAME_REFERENCE_KINDS: [&str; 2] = ["flag", "var"];

/// The values of a flag and of a yes or no.
pub(super) const FLAG_RANGE: Range = (0, 1);

/// The values of a variable.
const VARIABLE_RANGE: Range = (0, 0x7FFF_FFFF);

/// The structure's step effects.
pub const STEP_EFFECTS_KEY: &str = "step_effects";

/// Most step effects.
pub const MAX_STEP_EFFECTS: usize = 16;

/// Most steps between two runs of a step effect.
pub const MAX_EVERY: i64 = 0xFFFF;

/// What a step effect's damage does at the last hit point.
pub const DAMAGE_RULES: [&str; 2] = ["faint", "survive"];

/// When a step effect shows a message.
pub const STEP_MOMENTS: [&str; 3] = ["hurt", "survived", "fainted"];

/// What a step effect did.
pub const STEP_OUTCOMES: [&str; 4] = ["none", "hurt", "survived", "fainted"];

/// Before a step effect's name in its variable.
pub const STEP_VARIABLE_PREFIX: &str = "step_effect_";

/// The variable with the member a step effect ran for.
pub const STEP_MEMBER_VARIABLE: &str = "step_effect_member";

/// The variable with what a step effect did.
pub const STEP_OUTCOME_VARIABLE: &str = "step_effect_outcome";

/// The names that would take the step effects' own variables.
pub const RESERVED_STEP_NAMES: [&str; 2] = ["member", "outcome"];

/// The keys of a field effect.
const EFFECT_KEYS: [&str; 6] = ["name", "label", "unit", "stack", "expiry", "persists"];

/// The keys of the lead.
const LEAD_KEYS: [&str; 3] = ["when", HOOK_WHEN_KEY, "allow_eggs"];

/// The keys of a field action.
const ACTION_KEYS: [&str; 8] = [
   "name",
   "label",
   "requires",
   "target",
   "ask",
   "prompt",
   "script",
   "allow_eggs",
];

/// The keys of a step effect.
const STEP_KEYS: [&str; 7] = [
   "name",
   "label",
   "every",
   "damage",
   "messages",
   "script",
   "allow_eggs",
];

/// The variable of a field effect.
pub fn effect_variable(name: &str) -> String {
   format!("field_effect_{name}")
}

/// The script that runs when a field effect ends.
pub fn end_script(name: &str) -> String {
   format!("field_effect_end_{name}")
}

/// The variable of a step effect.
pub fn step_variable(name: &str) -> String {
   format!("{STEP_VARIABLE_PREFIX}{name}")
}

/// The script that asks before a field action.
pub fn ask_script(name: &str) -> String {
   format!("field_action_ask_{name}")
}

/// The question before a compiled field action.
pub fn prompt_text(action: &Json) -> String {
   match action.text("prompt") {
      Some(prompt) => prompt.to_string(),
      None => DEFAULT_PROMPT.replace("{label}", action.text("label").unwrap_or_default()),
   }
}

/// The word for knowing a move.
pub fn move_word(name: &str) -> String {
   format!("{KNOWS_PREFIX}{}", constant_name(name).to_lowercase())
}

/// The word for a passive.
pub fn passive_word(name: &str) -> String {
   format!("{PASSIVE_PREFIX}{}", constant_name(name).to_lowercase())
}

/// Whether a value is a text of 1 to some letters.
pub(super) fn is_text_up_to(value: &Json, most: usize) -> bool {
   value
      .as_text()
      .is_some_and(|text| (1..=most).contains(&text.chars().count()))
}

/// The entries of a list of records; none when there is no list.
fn records<'a>(source: Option<&'a Json>, key: &str, most: usize, at: &str) -> Outcome<&'a [Json]> {
   match source {
      None | Some(Json::Null) => Ok(&[]),
      Some(Json::Array(entries)) if entries.len() <= most => Ok(entries),
      _ => refuse!("{at}: {key} must be a list of at most {most} records"),
   }
}

/// The name of a record, which no earlier one may have.
fn own_name<'a>(entry: &'a Json, earlier: &[Json], at: &str) -> Outcome<&'a str> {
   let name = entry.text("name").filter(|name| is_lower_name(name));
   match name.filter(|name| !earlier.iter().any(|other| name_of(other) == *name)) {
      Some(name) => Ok(name),
      None => refuse!("{at}: needs a name of its own (a lower-case identifier)"),
   }
}

/// The label of a record: its name when it has none.
fn label_of(entry: &Json, name: &str, at: &str) -> Outcome<Json> {
   let label = entry.get("label").cloned().unwrap_or_else(|| name.into());

   if !is_text_up_to(&label, MAX_LABEL_CHARS) {
      refuse!("{at}.label: 1 to {MAX_LABEL_CHARS} letters");
   }

   Ok(label)
}

/// The position of a choice. A missing key means the default; without one it is refused.
fn choice(entry: &Json, key: &str, missing: Option<usize>, options: &[&str], at: &str) -> Outcome<usize> {
   let given = entry.get(key);
   let found = if given.is_none() {
      missing
   } else {
      position(options, given)
   };

   match found {
      Some(index) => Ok(index),
      None => refuse!("{at}.{key}: one of {}", options.join(", ")),
   }
}

/// Compiles the field effects.
pub fn compile_field_effects(source: Option<&Json>, at: &str) -> Outcome<Vec<Json>> {
   let mut effects: Vec<Json> = Vec::new();
   let entries = records(source, FIELD_EFFECTS_KEY, MAX_FIELD_EFFECTS, at)?;

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: {FIELD_EFFECTS_KEY}[{index}]");
      check_keys(entry, &EFFECT_KEYS, &at)?;
      let name = own_name(entry, &effects, &at)?;
      let label = label_of(entry, name, &at)?;
      let unit = choice(entry, "unit", None, &UNITS, &at)?;
      let stack = choice(entry, "stack", Some(0), &STACKS, &at)?;
      let expiry = part(entry, "expiry");

      if !expiry.is_null() && !is_text_up_to(expiry, MAX_EXPIRY_CHARS) {
         refuse!("{at}.expiry: a message of 1 to {MAX_EXPIRY_CHARS} letters");
      }

      let persists = flag_or(entry, "persists", true, &at)?;
      effects.push(Json::object([
         ("name", name.into()),
         ("label", label),
         ("unit", UNITS[unit].into()),
         ("stack", STACKS[stack].into()),
         ("expiry", expiry.clone()),
         ("persists", persists.into()),
         ("unit_id", unit.into()),
         ("stack_id", stack.into()),
         ("flags", if persists { PERSISTS } else { 0 }.into()),
      ]));
   }

   Ok(effects)
}

/// Compiles the step effects.
pub fn compile_step_effects(source: Option<&Json>, messages: &MessageNames, at: &str) -> Outcome<Vec<Json>> {
   let mut effects: Vec<Json> = Vec::new();
   let entries = records(source, STEP_EFFECTS_KEY, MAX_STEP_EFFECTS, at)?;

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: {STEP_EFFECTS_KEY}[{index}]");
      check_keys(entry, &STEP_KEYS, &at)?;
      let name = own_name(entry, &effects, &at)?;

      if RESERVED_STEP_NAMES.contains(&name) {
         refuse!(
            "{at}: {} is taken (the implicit variable {} is the step effects' own)",
            repr_text(name),
            step_variable(name)
         );
      }

      let label = label_of(entry, name, &at)?;
      let every = entry
         .integer("every")
         .filter(|every| (1..=MAX_EVERY).contains(every));
      let Some(every) = every else {
         refuse!("{at}.every: the steps between two runs, 1 to {MAX_EVERY}");
      };
      let damage = choice(entry, "damage", Some(0), &DAMAGE_RULES, &at)?;
      let empty = Json::Object(Default::default());
      let shown = entry.get("messages").unwrap_or(&empty);
      let place = format!("{at}.messages");
      check_keys(shown, &STEP_MOMENTS, &place)?;
      let numbers = message_numbers(shown, &STEP_MOMENTS, messages, &place)?;
      let script = part(entry, "script");

      if !script.is_null() && script.as_text().is_none_or(str::is_empty) {
         refuse!("{at}.script: the name of a game script (or leave it out)");
      }

      effects.push(Json::object([
         ("name", name.into()),
         ("label", label),
         ("every", every.into()),
         ("damage", DAMAGE_RULES[damage].into()),
         ("messages", shown.clone()),
         ("script", script.clone()),
         ("damage_id", damage.into()),
         ("message_ids", Json::array(numbers)),
      ]));
   }

   Ok(effects)
}

/// The number of the message shown at each moment.
pub(super) fn message_numbers(
   shown: &Json,
   moments: &[&str],
   messages: &MessageNames,
   at: &str,
) -> Outcome<Vec<i64>> {
   let number = |moment: &&str| {
      let Some(key) = shown.given(moment) else {
         return Ok(NONE8);
      };

      match message_position(messages, Some(key)) {
         Some(number) => Ok(number),
         None => refuse!("{at}.{moment}: {} is not one of the battle's messages", repr(key)),
      }
   };
   moments.iter().map(number).collect()
}

/// The only trigger of the lead's and field actions' rules, as a rule's list.
pub(super) fn lead_triggers() -> Json {
   Json::array([LEAD_TRIGGER])
}

/// Adds a rule for the lead and returns its number.
fn add_lead_rule(text: &Json, growth: &mut Growth, at: &str) -> Outcome<i64> {
   let rule = compile_rule(text, Some(&lead_triggers()), LEAD_KEY, &growth.scope, at)?;
   growth.rules.push(rule);
   Ok(growth.rules.len() as i64 - 1)
}

/// Whether a value is a text that says something.
pub(super) fn is_written(value: &Json) -> bool {
   value.as_text().is_some_and(|text| !stripped(text).is_empty())
}

/// Compiles which party member leads; the number of its rule.
pub fn compile_lead(source: Option<&Json>, growth: &mut Growth, at: &str) -> Outcome<i64> {
   let Some(source) = source.filter(|source| !source.is_null()) else {
      return Ok(NO_RULE);
   };
   let at = format!("{at}: {LEAD_KEY}");
   check_keys(source, &LEAD_KEYS, &at)?;
   let text = part(source, "when");

   if text.is_null() && (source.given(HOOK_WHEN_KEY).is_some() || source.has("allow_eggs")) {
      return Ok(NO_RULE);
   }

   if !is_written(text) {
      refuse!("{at}.when: an expression over a party member (the first one it holds for leads)");
   }

   add_lead_rule(text, growth, &at)
}

/// Compiles which party member's passive and item take part in encounters; the number of its rule.
pub fn compile_hook_lead(source: Option<&Json>, growth: &mut Growth, at: &str) -> Outcome<i64> {
   let Some(text) = source.and_then(|source| source.given(HOOK_WHEN_KEY)) else {
      return Ok(NO_RULE);
   };
   let at = format!("{at}: {LEAD_KEY}.{HOOK_WHEN_KEY}");

   if !is_written(text) {
      refuse!(
         "{at}: an expression over a party member (the first one it holds for runs the encounter hooks of its passive \
          and held item)"
      );
   }

   add_lead_rule(text, growth, &at)
}

/// Checks the field actions, without their expressions.
pub fn compile_field_action_records(source: Option<&Json>, at: &str) -> Outcome<Vec<Json>> {
   let mut actions: Vec<Json> = Vec::new();
   let entries = records(source, FIELD_ACTIONS_KEY, MAX_FIELD_ACTIONS, at)?;

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: {FIELD_ACTIONS_KEY}[{index}]");
      check_keys(entry, &ACTION_KEYS, &at)?;
      let name = own_name(entry, &actions, &at)?;
      let label = label_of(entry, name, &at)?;
      let requires = part(entry, "requires");

      if !requires.is_null() && !is_written(requires) {
         refuse!("{at}.requires: an expression over a party member and the game state");
      }

      let mut target = (TARGET_KINDS[0], Json::Null);

      if let Some(given) = entry.given("target") {
         check_keys(given, &TARGET_KEYS, &format!("{at}.target"))?;
         let named = given.as_object().filter(|given| given.len() == 1);
         let named = named.and_then(|given| given.iter().next());
         let Some((kind, name)) =
            named.filter(|(_, name)| name.as_text().is_some_and(|name| !name.is_empty()))
         else {
            refuse!(
               "{at}.target: one of {{{}: NAME}}, or null (a menu action)",
               TARGET_KEYS.join(", ")
            );
         };
         let kind = TARGET_KEYS.into_iter().find(|own| own == kind);
         target = (kind.unwrap_or_default(), name.clone());
      }

      let asks = flag_or(entry, "ask", true, &at)?;
      let prompt = part(entry, "prompt");

      if !prompt.is_null() && !is_text_up_to(prompt, MAX_PROMPT_CHARS) {
         refuse!("{at}.prompt: a question of 1 to {MAX_PROMPT_CHARS} letters");
      }

      let Some(script) = entry.text("script").filter(|script| !script.is_empty()) else {
         refuse!("{at}.script: the script it runs");
      };
      actions.push(Json::object([
         ("name", name.into()),
         ("label", label),
         ("requires", requires.clone()),
         ("target", target.0.into()),
         ("target_name", target.1),
         ("ask", asks.into()),
         ("prompt", prompt.clone()),
         ("script", script.into()),
      ]));
   }

   Ok(actions)
}

/// A flag or variable of the game that rules read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameReference {
   /// "flag" or "var".
   pub kind: &'static str,
   /// Its name.
   pub name: String,
}

impl GameReference {
   /// The input that reads it.
   pub fn input(&self) -> String {
      format!("{}.{}", self.kind, self.name)
   }

   /// The values it can have.
   pub fn range(&self) -> Range {
      if self.kind == GAME_REFERENCE_KINDS[0] {
         FLAG_RANGE
      } else {
         VARIABLE_RANGE
      }
   }

   /// The reference as a value.
   pub fn to_json(&self) -> Json {
      Json::array([self.kind, self.name.as_str()])
   }
}

/// The flags and variables in an expression's text.
fn references_in(text: &str, found: &mut Vec<GameReference>) {
   let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';

   for (start, _) in text.char_indices() {
      let before = text[..start].chars().next_back();

      if before.is_some_and(|c| is_word(c) || c == '.') {
         continue;
      }

      let kinds = GAME_REFERENCE_KINDS.into_iter();
      let named = kinds.filter_map(|kind| Some((kind, text[start..].strip_prefix(kind)?.strip_prefix('.')?)));

      for (kind, rest) in named {
         let name = &rest[..rest.find(|c| !is_word(c)).unwrap_or(rest.len())];
         let reference = GameReference {
            kind,
            name: name.to_string(),
         };

         if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && !found.contains(&reference) {
            found.push(reference);
         }
      }
   }
}

/// The flags and variables that compiled actions and other texts read, each once.
pub fn game_references<'a>(actions: &[Json], texts: impl IntoIterator<Item = &'a str>) -> Vec<GameReference> {
   let mut found = Vec::new();

   for action in actions {
      references_in(action.text("requires").unwrap_or_default(), &mut found);
   }

   for text in texts {
      references_in(text, &mut found);
   }

   found
}

/// Adds the moves a creature knows, its passive and the game's state to what rules can name.
fn extend_scope(
   scope: &mut WhenScope,
   moves: &[String],
   passives: &[String],
   references: &[GameReference],
   at: &str,
) -> Outcome<()> {
   for name in moves {
      let word = move_word(name);

      if !scope.ranges.contains_key(&word) {
         scope.add(&word, FLAG_RANGE, InputSource::KnownMove);
      }
   }

   if scope.ranges.contains_key(PASSIVE_INPUT) {
      refuse!(
         "{at}: a role or input named {} hides the field actions' passive input; rename it",
         repr_text(PASSIVE_INPUT)
      );
   }

   scope.add(PASSIVE_INPUT, (0, passives.len() as i64), InputSource::Passive);

   for (number, name) in (1..).zip(passives) {
      scope.constants.entry(passive_word(name)).or_insert(number);
   }

   for reference in references {
      scope.add(&reference.input(), reference.range(), InputSource::GameState);
   }

   Ok(())
}

/// The compiled field actions.
#[derive(Clone, Debug, Default)]
pub struct FieldActions {
   /// The actions.
   pub actions: Vec<Json>,
   /// The rule of the first one, or [`NO_RULE`].
   pub first_rule: i64,
   /// The flags and variables rules and combinations read.
   pub references: Vec<GameReference>,
}

/// Compiles the field actions. `texts` are other expressions that read flags and variables.
pub fn compile_field_actions(
   source: Option<&Json>,
   growth: &mut Growth,
   moves: &[String],
   passives: &[String],
   texts: &[&str],
   at: &str,
) -> Outcome<FieldActions> {
   let mut actions = compile_field_action_records(source, at)?;
   let references = game_references(&actions, texts.iter().copied());

   if references.len() > MAX_GAME_REFERENCES {
      refuse!(
         "{at}: {FIELD_ACTIONS_KEY} and combine_methods read {} flags and variables (at most {MAX_GAME_REFERENCES})",
         references.len()
      );
   }

   if actions.is_empty() {
      return Ok(FieldActions {
         actions,
         first_rule: NO_RULE,
         references,
      });
   }

   extend_scope(&mut growth.scope, moves, passives, &references, at)?;
   let first_rule = growth.rules.len() as i64;

   for (index, action) in actions.iter_mut().enumerate() {
      let always = "1".into();
      let text = action.given("requires").unwrap_or(&always);
      let owner = format!("{FIELD_ACTIONS_KEY}:{}", name_of(action));
      let at = format!("{at}: {FIELD_ACTIONS_KEY}[{index}].requires");
      let rule = compile_rule(text, Some(&lead_triggers()), &owner, &growth.scope, &at)?;
      action.set("rule", growth.rules.len());
      growth.rules.push(rule);
   }

   Ok(FieldActions {
      actions,
      first_rule,
      references,
   })
}

/// What a battle's data does outside of battles.
#[derive(Clone, Debug, Default)]
pub struct Field {
   /// The rule of the lead, or [`NO_RULE`].
   pub lead_rule: i64,
   /// The rule of the lead in encounters, or [`NO_RULE`].
   pub hook_lead_rule: i64,
   /// The field effects.
   pub effects: Vec<Json>,
   /// The step effects.
   pub steps: Vec<Json>,
   /// The field actions.
   pub actions: FieldActions,
}

impl Field {
   /// The data as a value.
   pub fn to_json(&self) -> Json {
      let actions = &self.actions;
      Json::object([
         ("lead_rule", self.lead_rule.into()),
         ("effects", Json::array(self.effects.iter().cloned())),
         ("steps", Json::array(self.steps.iter().cloned())),
         ("hook_lead_rule", self.hook_lead_rule.into()),
         (
            "actions",
            Json::object([
               ("actions", Json::array(actions.actions.iter().cloned())),
               ("first_rule", actions.first_rule.into()),
               (
                  "refs",
                  Json::array(actions.references.iter().map(GameReference::to_json)),
               ),
            ]),
         ),
      ])
   }
}

/// The game's state by input name, as previews are given it.
pub type GameState = IndexMap<String, i64>;

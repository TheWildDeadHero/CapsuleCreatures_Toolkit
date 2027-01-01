//! How a creature is recruited in battle.

use super::common::{
   NONE8, U8_MAX, check_keys, integer, integer_or, joined, names_of, number, pair, part, position,
};
use super::conditions::name_list;
use super::layout::Layout;
use super::texts::{MessageArguments, MessageNames, message_position};
use crate::error::Outcome;
use crate::json::{Json, JsonObject, repr};
use crate::refuse;

/// The structure's key.
pub const RECRUIT_KEY: &str = "recruit";

/// Most checks of an attempt.
pub const MAX_CHECKS: i64 = 8;

/// Most messages for a creature that breaks free.
pub const MAX_BREAK_FREE: usize = 8;

/// The moments of an attempt.
pub const MOMENTS: [&str; 8] = [
   "check",
   "recruited",
   BREAK_FREE_MOMENT,
   "refused",
   "blocked",
   "no_room",
   "to_party",
   "to_storage",
];

/// The moment whose messages are a list of their own.
pub const BREAK_FREE_MOMENT: &str = "broke_free";

/// The moments with one message.
pub const MESSAGE_MOMENTS: [&str; 7] = [
   "check",
   "recruited",
   "refused",
   "blocked",
   "no_room",
   "to_party",
   "to_storage",
];

/// What a recruited creature keeps.
pub const KEEPS: [&str; 3] = ["hp", "status", "resources"];

/// What happens to a creature that has an owner.
pub const OWNED: [&str; 2] = ["refuse", "allow"];

/// The refusals that can use up the item, with the bit of each.
pub const REFUSALS: [(&str, i64); 3] = [("refused", 1), ("blocked", 2), ("no_room", 3)];

/// The status bonus of a creature without a status.
pub const NO_STATUS: &str = "none";

/// Highest status bonus.
pub const MAX_STATUS_BONUS: i64 = U8_MAX;

/// The pipeline that decides an attempt.
pub const RECRUIT_PIPELINE: &str = "recruit_odds";

/// What a recruiting message can say besides who.
const VALUE_PLACEHOLDER: &str = "value";

/// The keys of the recruiting rules.
const KEYS: [&str; 10] = [
   "checks",
   "rate",
   "status_bonus",
   "owned",
   "refusal_consumes",
   "keep",
   "item_role",
   "messages",
   "break_free",
   "allow_eggs",
];

/// What the recruiting rules are compiled with.
pub struct RecruitScope<'a> {
   /// The structure's statuses.
   pub statuses: &'a [Json],
   /// The compiled species fields.
   pub species_fields: &'a [Json],
   /// The layout.
   pub layout: &'a Layout,
   /// The number of items, "none" included.
   pub item_count: i64,
   /// The battle's messages.
   pub messages: &'a MessageNames,
   /// The ruleset's pipelines.
   pub pipelines: &'a [&'a str],
}

fn message_id(name: &Json, messages: &MessageNames, at: &str) -> Outcome<i64> {
   match message_position(messages, Some(name)) {
      Some(id) => Ok(id),
      None => refuse!("{at}: {} is not one of the battle's messages", repr(name)),
   }
}

/// The bonus of every status; the first is of none.
fn status_bonus(source: Option<&Json>, statuses: &[Json], at: &str) -> Outcome<Vec<i64>> {
   let empty = Json::Object(JsonObject::new());
   let source = source.unwrap_or(&empty);
   let Some(given) = source.as_object() else {
      refuse!("{at}: an object of status name -> bonus");
   };
   let names = names_of(statuses);

   if let Some(key) = given
      .keys()
      .find(|key| *key != NO_STATUS && !names.contains(&key.as_str()))
   {
      refuse!(
         "{at}: {} is not a status (or {})",
         repr(&key.as_str().into()),
         repr(&NO_STATUS.into())
      );
   }

   let of = |name: &str, missing: i64| {
      integer_or(
         source,
         name,
         missing,
         (0, MAX_STATUS_BONUS),
         &format!("{at}.{name}"),
      )
   };
   let none = of(NO_STATUS, 0)?;
   let mut bonus = vec![none];

   for name in names {
      bonus.push(of(name, none)?);
   }

   Ok(bonus)
}

/// The role that keeps which item recruited a creature.
fn item_role(name: Option<&Json>, scope: &RecruitScope<'_>, at: &str) -> Outcome<i64> {
   let Some(name) = name else {
      return Ok(NONE8);
   };
   let at = format!("{at}.item_role");
   let text = name.as_text().unwrap_or_default();
   let Some(role) = scope.layout.role(text) else {
      refuse!("{at}: {} is not a role the layout stores", repr(name));
   };
   let top = scope.layout.highest_value(text);

   if top < scope.item_count - 1 {
      refuse!(
         "{at}: {} holds values up to {top}; the items need {}",
         repr(name),
         scope.item_count - 1
      );
   }

   Ok(role.id)
}

/// Compiles the recruiting rules; `null` when the structure has none.
pub fn compile_recruit(source: Option<&Json>, scope: &RecruitScope<'_>, at: &str) -> Outcome<Json> {
   let source = match source {
      None | Some(Json::Null) => return Ok(Json::Null),
      Some(source) => source,
   };
   let at = format!("{at}: {RECRUIT_KEY}");
   check_keys(source, &KEYS, &at)?;

   if !scope.pipelines.contains(&RECRUIT_PIPELINE) {
      refuse!(
         "{at}: the checks draw against the ruleset's {RECRUIT_PIPELINE} pipeline; the ruleset has none"
      );
   }

   let checks = integer(part(source, "checks"), 1, MAX_CHECKS, &format!("{at}.checks"))?;
   let rate = source.given("rate");
   let fields = names_of(scope.species_fields);
   let rate_field = position(&fields, rate);

   if let Some(rate) = rate.filter(|_| rate_field.is_none()) {
      refuse!(
         "{at}.rate: {} is not a species field (species_fields: {})",
         repr(rate),
         joined(fields, "none")
      );
   }

   let rate_top = rate_field.map_or(0, |field| number(&scope.species_fields[field], "max"));
   let bonus = status_bonus(
      source.get("status_bonus"),
      scope.statuses,
      &format!("{at}.status_bonus"),
   )?;
   let owned = match source.get("owned") {
      None => Some(0),
      given => position(&OWNED, given),
   };
   let Some(owned) = owned else {
      refuse!("{at}.owned: one of {}", OWNED.join(", "));
   };
   let refusals = REFUSALS.map(|(name, _)| name);
   let consumes = names_from(source.get("refusal_consumes"), &refusals);
   let Some(consumes) = consumes else {
      refuse!(
         "{at}.refusal_consumes: a list of {} (each once)",
         refusals.join(", ")
      );
   };
   let consumed: i64 = REFUSALS
      .iter()
      .filter(|(name, _)| consumes.iter().any(|own| own == name))
      .map(|(_, bit)| 1 << bit)
      .sum();
   let kept = match source.get("keep") {
      None => Some(KEEPS.map(str::to_string).to_vec()),
      given => names_from(given, &KEEPS),
   };
   let Some(kept) = kept else {
      refuse!("{at}.keep: a list of {} (each once)", KEEPS.join(", "));
   };
   let keep: i64 = (0..)
      .zip(KEEPS)
      .filter(|(_, name)| kept.iter().any(|own| own == name))
      .map(|(bit, _)| 1 << bit)
      .sum();
   let item_role_name = source.given("item_role");
   let item_role = item_role(item_role_name, scope, &at)?;
   let (messages, message_keys) = moment_messages(source.get("messages"), scope.messages, &at)?;
   let (break_free, break_free_keys) = break_free_messages(source.get("break_free"), scope.messages, &at)?;
   let range = (
      bonus.iter().copied().min().unwrap_or_default(),
      bonus.iter().copied().max().unwrap_or_default(),
   );
   Ok(Json::object([
      ("checks", checks.into()),
      (
         "rate_field",
         rate_field.map_or(NONE8, |field| field as i64).into(),
      ),
      ("rate_name", rate.cloned().unwrap_or_default()),
      ("rate_range", pair((0, rate_top))),
      ("status_bonus", Json::array(bonus)),
      ("bonus_range", pair(range)),
      ("flags", (owned as i64 | consumed).into()),
      ("owned", OWNED[owned].into()),
      ("refusal_consumes", Json::array(consumes)),
      ("keep", keep.into()),
      ("keep_names", Json::array(kept)),
      ("item_role", item_role.into()),
      ("item_role_name", item_role_name.cloned().unwrap_or_default()),
      ("messages", messages),
      ("message_keys", message_keys),
      ("break_free", break_free),
      ("break_free_keys", break_free_keys),
   ]))
}

/// The names of a list, when each is one of some words and none is there twice.
fn names_from(value: Option<&Json>, words: &[&str]) -> Option<Vec<String>> {
   let names = name_list(value, "").ok()?;
   names
      .iter()
      .all(|name| words.contains(&name.as_str()))
      .then_some(names)
}

/// The message of each moment, by id and by name.
fn moment_messages(source: Option<&Json>, messages: &MessageNames, at: &str) -> Outcome<(Json, Json)> {
   let at = format!("{at}.messages");
   let empty = Json::Object(JsonObject::new());
   let source = source.unwrap_or(&empty);
   check_keys(source, &MESSAGE_MOMENTS, &at)?;
   let mut ids = Vec::new();
   let mut names = JsonObject::new();

   for moment in MOMENTS {
      ids.push(match source.get(moment) {
         Some(name) => {
            names.insert(moment.to_string(), name.clone());
            message_id(name, messages, &format!("{at}.{moment}"))?
         }
         None => NONE8,
      });
   }

   Ok((Json::array(ids), Json::Object(names)))
}

/// The messages for a creature that breaks free, by id and by name.
fn break_free_messages(source: Option<&Json>, messages: &MessageNames, at: &str) -> Outcome<(Json, Json)> {
   let at = format!("{at}.break_free");
   let names = match source {
      None => Vec::new(),
      Some(name @ Json::Text(_)) => vec![name.clone()],
      Some(Json::Array(names)) if names.len() <= MAX_BREAK_FREE => names.clone(),
      Some(_) => refuse!("{at}: a message key or a list of at most {MAX_BREAK_FREE}"),
   };
   let mut ids = Vec::new();

   for (index, name) in names.iter().enumerate() {
      ids.push(message_id(name, messages, &format!("{at}[{index}]"))?);
   }

   Ok((Json::array(ids), Json::Array(names)))
}

/// The placeholders the recruiting messages can use besides the engine's.
pub fn message_arguments(recruit: &Json) -> MessageArguments {
   let of_moments = part(recruit, "message_keys").as_object();
   let of_moments = of_moments.into_iter().flatten().map(|(_, name)| name);
   of_moments
      .chain(recruit.entries("break_free_keys"))
      .filter_map(Json::as_text)
      .map(|name| (name.to_string(), vec![VALUE_PLACEHOLDER]))
      .collect()
}

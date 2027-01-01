//! A battle's statuses, weathers, volatile statuses, side and field conditions.

use super::chart::check_types;
use super::common::{
   Lookups, Texts, U8_MAX, check_keys, codes, integer, integer_or, is_filled, joined, number, odds_up_to,
   pair, part, position, q8_within,
};
use super::texts::{MessageNames, message_list, message_position};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, repr_text};
use crate::refuse;

/// Most statuses.
pub const MAX_STATUSES: usize = 63;

/// Most volatile statuses.
pub const MAX_VOLATILES: usize = 32;

/// Most volatile statuses with a counter.
pub const MAX_COUNTERS: i64 = 8;

/// Most volatile statuses with a word.
pub const MAX_WORDS: i64 = 4;

/// Most volatile statuses bound to who caused them.
pub const MAX_BOUND: i64 = 4;

/// Most side conditions.
pub const MAX_SIDE_CONDITIONS: usize = 16;

/// Most field conditions.
pub const MAX_FIELD_CONDITIONS: usize = 16;

/// Most flags of moves.
pub const MAX_MOVE_FLAGS: usize = 16;

/// Most turns of a status.
pub const MAX_TURNS: i64 = U8_MAX;

/// The most times a growing damage grows, when a status does not say.
pub const DEFAULT_ESCALATION_CAP: i64 = U8_MAX;

/// Most steps of a chain.
pub const MAX_CHAIN_CAP: i64 = 8;

/// Highest denominator of a chain's odds.
pub const MAX_CHAIN_ODDS: i64 = 0x7FFF_FFFF;

/// Lowest denominator of a chain.
pub const MIN_CHAIN_DENOMINATOR: i64 = 2;

/// The texts of a status.
pub const STATUS_TEXTS: [&str; 5] = ["inflicted", "residual", "skip", "cured", "already"];

/// The texts every status needs.
const REQUIRED_STATUS_TEXTS: [&str; 3] = ["inflicted", "cured", "already"];

/// The texts of a weather.
pub const WEATHER_TEXTS: [&str; 4] = ["started", "continues", "ended", "hurts"];

/// The texts every weather needs.
const REQUIRED_WEATHER_TEXTS: [&str; 3] = ["started", "continues", "ended"];

/// Id of the first text of the conditions themselves.
pub const CONDITION_TEXT: i64 = 0x8000;

/// The placeholders of a status's texts.
pub const STATUS_PLACEHOLDERS: [&str; 2] = ["user", "status"];

/// The placeholders of a weather's texts.
pub const WEATHER_PLACEHOLDERS: [&str; 1] = ["user"];

/// The placeholders of the other conditions' texts.
pub const CONDITION_PLACEHOLDERS: [&str; 2] = ["user", "target"];

/// Flag of a volatile status that lasts one turn.
pub const VOLATILE_TURN: i64 = 1;

/// Flag of a volatile status that switching out ends.
pub const VOLATILE_SWITCH_OUT: i64 = 2;

/// Flag of a volatile status that fainting ends.
pub const VOLATILE_FAINT: i64 = 4;

/// Flag of a volatile status that is passed on.
pub const VOLATILE_PASSES: i64 = 8;

/// Flag of a volatile status that the battle's boxes show.
pub const VOLATILE_HUD: i64 = 16;

/// Flag of a volatile status that ends with who caused it.
pub const VOLATILE_BOUND: i64 = 32;

/// Whom a volatile status can be bound to.
pub const BOUND_TO: [&str; 1] = ["source"];

/// What ends a volatile status, with its flag.
pub const CLEARS_ON: [(&str, i64); 2] = [("switch_out", VOLATILE_SWITCH_OUT), ("faint", VOLATILE_FAINT)];

/// The durations with a name.
pub const DURATIONS: [&str; 2] = ["turn", "until_switch"];

/// When a rolled duration counts down.
pub const COUNTS: [&str; 2] = ["before_move", "end_of_turn"];

/// A volatile status without a counter, word or source.
pub const NO_SLOT: i64 = 0xFF;

/// The keys of a status.
const STATUS_KEYS: [&str; 14] = [
   "name",
   "texts",
   "residual",
   "skip",
   "cure",
   "turns",
   "immune_types",
   "escalating",
   "thawed_by_move",
   "thawed_by_hit",
   "cured_on_switch",
   "color",
   "handlers",
   "tags",
];

/// The keys of a weather.
const WEATHER_KEYS: [&str; 7] = [
   "name",
   "texts",
   "residual",
   "immune_types",
   "turns",
   "handlers",
   "tags",
];

/// The keys of a volatile status.
const VOLATILE_KEYS: [&str; 13] = [
   "name",
   "duration",
   "counts",
   "counter",
   "word",
   "clears_on",
   "passes",
   "skip",
   "chain",
   "texts",
   "hud",
   "tags",
   "bound_to",
];

/// The keys of a chain.
const CHAIN_KEYS: [&str; 3] = ["den", "cap", "kept_by"];

/// The keys of a side condition.
const SIDE_KEYS: [&str; 5] = ["name", "turns", "layers", "texts", "tags"];

/// The keys of a field condition.
const FIELD_KEYS: [&str; 4] = ["name", "turns", "texts", "tags"];

/// A list of names, each once.
pub fn name_list(value: Option<&Json>, at: &str) -> Outcome<Vec<String>> {
   let Some(value) = value else {
      return Ok(Vec::new());
   };
   let names = distinct_names(value);
   names.ok_or_else(|| StudioError::new(format!("{at} must be a list of distinct names")))
}

/// The texts of a list, when all are texts and none is there twice.
pub fn distinct_names(value: &Json) -> Option<Vec<String>> {
   let mut names: Vec<String> = Vec::new();
   let mut seen = std::collections::HashSet::new();

   for name in value.as_array()? {
      let name = name.as_text()?;

      if !seen.insert(name) {
         return None;
      }

      names.push(name.to_string());
   }

   Some(names)
}

/// Compiles the flags a move can have.
pub fn compile_move_flags(battle: &Json, at: &str) -> Outcome<Vec<String>> {
   let flags = name_list(battle.get("move_flags"), &format!("{at}: move_flags"))?;

   if flags.len() > MAX_MOVE_FLAGS {
      refuse!("{at}: at most {MAX_MOVE_FLAGS} move_flags (MoveData::flags is 16 bits)");
   }

   Ok(flags)
}

/// A record's texts by slot; `null` for one that is missing.
fn slot_texts(given: &Json, slots: &[&str], at: &str, texts: &Texts, placeholders: &[&str]) -> Outcome<Json> {
   let mut compiled = JsonObject::new();

   for slot in slots {
      let own = match given.get(slot) {
         Some(text) => codes(&texts.encode_with_terms(text, &format!("{at}.texts.{slot}"), placeholders)?),
         None => Json::Null,
      };
      compiled.insert(slot.to_string(), own);
   }

   Ok(Json::Object(compiled))
}

/// Odds, or `(0, 0)` for none.
fn chance(entry: &Json, key: &str, at: &str) -> Outcome<(i64, i64)> {
   match entry.get(key).filter(|value| is_filled(Some(value))) {
      Some(value) => odds_up_to(value, &format!("{at}.{key}"), U8_MAX),
      None => Ok((0, 0)),
   }
}

/// The item of a list.
fn item(value: Option<&Json>, index: usize) -> &Json {
   let list = value.and_then(Json::as_array);
   list.and_then(|list| list.get(index)).unwrap_or(&Json::Null)
}

/// Compiles the statuses; the first is none.
pub fn compile_statuses(
   entries: &[Json],
   lookups: &Lookups,
   at: &str,
   texts: &Texts,
   move_flags: &[String],
) -> Outcome<Vec<Json>> {
   if entries.len() > MAX_STATUSES {
      refuse!("{at}: at most {MAX_STATUSES} statuses");
   }

   let mut statuses = vec![Json::Null];

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: statuses[{index}]");
      statuses.push(compile_status(entry, lookups, &place, texts, move_flags)?);
   }

   Ok(statuses)
}

fn compile_status(
   entry: &Json,
   lookups: &Lookups,
   at: &str,
   texts: &Texts,
   move_flags: &[String],
) -> Outcome<Json> {
   let empty = Json::Object(JsonObject::new());
   check_keys(entry, &STATUS_KEYS, at)?;
   let given = entry.get("texts").unwrap_or(&empty);
   check_keys(given, &STATUS_TEXTS, &format!("{at}.texts"))?;

   if let Some(slot) = REQUIRED_STATUS_TEXTS.into_iter().find(|slot| !given.has(slot)) {
      refuse!("{at}.texts: needs {slot}");
   }

   let skip = chance(entry, "skip", at)?;
   let cure = chance(entry, "cure", at)?;
   let turns = entry.get("turns").cloned().unwrap_or(pair((0, 0)));
   let place = format!("{at}.turns");
   let shortest = integer(item(Some(&turns), 0), 0, MAX_TURNS, &place)?;
   let longest = integer(item(Some(&turns), 1), shortest, MAX_TURNS, &place)?;

   if (shortest == 0) != (longest == 0) {
      refuse!("{place}: [0, 0] (no length) or both at least 1");
   }

   if longest > 0 && (is_filled(entry.get("skip")) || is_filled(entry.get("cure"))) {
      refuse!("{at}: a status with turns skips every turn until it ends; it takes no skip or cure odds");
   }

   let thaw_flag = entry.given("thawed_by_move");

   if thaw_flag.is_some() && position(move_flags, thaw_flag).is_none() {
      refuse!(
         "{at}.thawed_by_move: name the move flag that cures it (move_flags: {})",
         joined(move_flags, "none")
      );
   }

   let cap = match entry.get("escalating") {
      Some(grows) if grows.as_object().is_some() => {
         let place = format!("{at}.escalating");
         check_keys(grows, &["cap"], &place)?;
         integer_or(
            grows,
            "cap",
            DEFAULT_ESCALATION_CAP,
            (1, U8_MAX),
            &format!("{place}.cap"),
         )?
      }
      grows if is_filled(grows) => DEFAULT_ESCALATION_CAP,
      _ => 0,
   };
   let place = format!("{at}.immune_types");
   let immune = name_list(entry.get("immune_types"), &place)?;
   check_types(&immune, lookups, &place)?;
   let residual = q8_within(
      entry.get("residual").unwrap_or(&0.into()),
      &format!("{at}.residual"),
      (0, U8_MAX),
   )?;
   let thaw_type = entry.given("thawed_by_hit");

   if let Some(own) = thaw_type {
      lookups.types.find(own, &format!("{at}.thawed_by_hit"))?;
   }

   let said = slot_texts(given, &STATUS_TEXTS, at, texts, &STATUS_PLACEHOLDERS)?;

   if residual > 0 && !given.has("residual") {
      refuse!("{at}.texts: residual damage needs a residual text");
   }

   if (skip != (0, 0) || longest > 0) && !given.has("skip") {
      refuse!("{at}.texts: lost turns need a skip text");
   }

   let name = texts.text(part(entry, "name"), &format!("{at}.name"))?;
   let color = integer_or(entry, "color", 0, (0, U8_MAX), &format!("{at}.color"))?;
   let tags = name_list(entry.get("tags"), &format!("{at}.tags"))?;
   let template = Json::object([
      ("immune", Json::array(immune)),
      ("turns", pair((shortest, longest))),
      ("skip", pair(skip)),
      ("cure", pair(cure)),
      ("thaw_flag", thaw_flag.cloned().unwrap_or_default()),
      ("thaw_type", thaw_type.cloned().unwrap_or_default()),
      ("residual", residual.into()),
      ("escalation_cap", if residual > 0 { cap } else { 0 }.into()),
      ("cured_on_switch", is_filled(entry.get("cured_on_switch")).into()),
   ]);
   Ok(Json::object([
      ("name", name),
      ("texts", said),
      ("color", color.into()),
      ("tags", Json::array(tags)),
      ("template", template),
      ("first_handler", 0.into()),
      ("handler_count", 0.into()),
      ("point_mask", 0.into()),
   ]))
}

/// Compiles the weathers.
pub fn compile_weathers(entries: &[Json], lookups: &Lookups, at: &str, texts: &Texts) -> Outcome<Vec<Json>> {
   let empty = Json::Object(JsonObject::new());
   let mut weathers = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: weathers[{index}]");
      check_keys(entry, &WEATHER_KEYS, &at)?;
      let given = entry.get("texts").unwrap_or(&empty);
      check_keys(given, &WEATHER_TEXTS, &format!("{at}.texts"))?;

      if let Some(slot) = REQUIRED_WEATHER_TEXTS.into_iter().find(|slot| !given.has(slot)) {
         refuse!("{at}.texts: needs {slot}");
      }

      let residual = q8_within(
         entry.get("residual").unwrap_or(&0.into()),
         &format!("{at}.residual"),
         (0, U8_MAX),
      )?;

      if residual > 0 && !given.has("hurts") {
         refuse!("{at}.texts: residual damage needs a hurts text");
      }

      let place = format!("{at}.immune_types");
      let immune = name_list(entry.get("immune_types"), &place)?;
      check_types(&immune, lookups, &place)?;
      let name = texts.text(part(entry, "name"), &format!("{at}.name"))?;
      let said = slot_texts(given, &WEATHER_TEXTS, &at, texts, &WEATHER_PLACEHOLDERS)?;
      let turns = integer_or(entry, "turns", 0, (0, U8_MAX), &format!("{at}.turns"))?;
      let tags = name_list(entry.get("tags"), &format!("{at}.tags"))?;
      weathers.push(Json::object([
         ("name", name),
         ("texts", said),
         ("turns", turns.into()),
         ("tags", Json::array(tags)),
         (
            "template",
            Json::object([("residual", residual.into()), ("immune", Json::array(immune))]),
         ),
         ("first_handler", 0.into()),
         ("handler_count", 0.into()),
         ("point_mask", 0.into()),
      ]));
   }

   Ok(weathers)
}

/// A condition's own texts: each `["text", codes]`, or `["message", name]` for one of the battle's messages.
fn own_texts(source: Option<&Json>, at: &str, texts: &Texts, messages: &MessageNames) -> Outcome<Json> {
   let empty = Json::Object(JsonObject::new());
   let Some(given) = source.unwrap_or(&empty).as_object() else {
      refuse!("{at}.texts must map names to texts or {{\"message\": name}}");
   };
   let mut compiled = JsonObject::new();

   for (slot, value) in given {
      let own = if let Some(entries) = value.as_object() {
         let name = value.get("message");

         if entries.len() != 1 || message_position(messages, name).is_none() {
            refuse!(
               "{at}.texts.{slot}: {{\"message\": NAME}} names an engine message the manifest gives (messages: {})",
               message_list(messages)
            );
         }

         ["message".into(), name.cloned().unwrap_or_default()]
      } else {
         let place = format!("{at}.texts.{slot}");
         let own = texts.encode_with_terms(value, &place, &CONDITION_PLACEHOLDERS)?;
         ["text".into(), codes(&own)]
      };
      compiled.insert(slot.clone(), Json::array(own));
   }

   Ok(Json::Object(compiled))
}

/// The counters, words and sources given to volatile statuses so far.
#[derive(Default)]
struct Slots {
   counters: i64,
   words: i64,
   sources: i64,
}

fn take(slots: &mut i64) -> i64 {
   *slots += 1;
   *slots - 1
}

/// Compiles the volatile statuses.
pub fn compile_volatiles(
   entries: Option<&Json>,
   at: &str,
   texts: &Texts,
   move_flags: &[String],
   messages: &MessageNames,
) -> Outcome<Vec<Json>> {
   let entries = record_list(entries, "volatiles", MAX_VOLATILES, at)?;
   let mut slots = Slots::default();
   let mut volatiles: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}: volatiles[{index}]");
      check_keys(entry, &VOLATILE_KEYS, &at)?;
      let is_free = |name: &&str| volatiles.iter().all(|own| own.text("source_name") != Some(name));
      let Some(name) = entry.text("name").filter(is_free) else {
         refuse!("{at}: needs a name of its own");
      };
      volatiles.push(compile_volatile(
         entry, name, &at, texts, move_flags, messages, &mut slots,
      )?);
   }

   Ok(volatiles)
}

/// The rolled turns of a volatile status, and the flag of its duration.
fn duration(entry: &Json, at: &str) -> Outcome<(Option<(i64, i64)>, i64)> {
   let place = format!("{at}.duration");

   match entry.get("duration") {
      None => Ok((None, 0)),
      Some(Json::Text(name)) if name == DURATIONS[0] => Ok((None, VOLATILE_TURN)),
      Some(Json::Text(name)) if name == DURATIONS[1] => Ok((None, 0)),
      Some(range @ Json::Array(bounds)) => {
         let low = integer(item(Some(range), 0), 0, U8_MAX, &place)?;
         let high = integer(item(Some(range), 1), low, U8_MAX, &place)?;

         if bounds.len() != 2 {
            refuse!("{place}: [min, max]");
         }

         Ok((Some((low, high)), 0))
      }
      Some(_) => refuse!("{place}: [min, max], \"turn\" or \"until_switch\""),
   }
}

/// The falling odds of using a volatile status several times in a row.
fn chain(entry: &Json, is_rolled: bool, at: &str, move_flags: &[String]) -> Outcome<Json> {
   let Some(source) = entry.given("chain") else {
      return Ok(Json::Null);
   };
   let place = format!("{at}.chain");
   check_keys(source, &CHAIN_KEYS, &place)?;
   let denominator = integer(
      part(source, "den"),
      MIN_CHAIN_DENOMINATOR,
      U8_MAX,
      &format!("{place}.den"),
   )?;
   let cap = integer(part(source, "cap"), 1, MAX_CHAIN_CAP, &format!("{place}.cap"))?;

   if denominator
      .checked_pow(cap as u32)
      .is_none_or(|most| most > MAX_CHAIN_ODDS)
   {
      refuse!("{place}: den^cap must stay below 2^31");
   }

   let kept = source.given("kept_by");

   if kept.is_some() && position(move_flags, kept).is_none() {
      refuse!(
         "{place}.kept_by: a move flag (move_flags: {})",
         joined(move_flags, "none")
      );
   }

   if is_rolled {
      refuse!("{at}: a chain and a [min, max] duration would share its counter");
   }

   if entry
      .get("duration")
      .is_some_and(|own| own.as_text() != Some(DURATIONS[1]))
   {
      refuse!(
         "{at}: a chain's volatile stays on (duration until_switch): its handlers count and reset the chain while it \
          is on"
      );
   }

   Ok(Json::object([
      ("den", denominator.into()),
      ("cap", cap.into()),
      ("kept_by", kept.cloned().unwrap_or_default()),
   ]))
}

fn compile_volatile(
   entry: &Json,
   name: &str,
   at: &str,
   texts: &Texts,
   move_flags: &[String],
   messages: &MessageNames,
   slots: &mut Slots,
) -> Outcome<Json> {
   let (rolled, mut flags) = duration(entry, at)?;
   let counts = match entry.get("counts") {
      None => Some(0),
      given => position(&COUNTS, given).filter(|_| rolled.is_some()),
   };
   let Some(counts) = counts else {
      refuse!("{at}.counts: {}, for a [min, max] duration", COUNTS.join(" or "));
   };
   let chain = chain(entry, rolled.is_some(), at, move_flags)?;
   let has_counter = is_filled(entry.get("counter")) || rolled.is_some() || !chain.is_null();
   let counter = if has_counter {
      take(&mut slots.counters)
   } else {
      NO_SLOT
   };
   let word = if is_filled(entry.get("word")) {
      take(&mut slots.words)
   } else {
      NO_SLOT
   };

   if slots.counters > MAX_COUNTERS || slots.words > MAX_WORDS {
      refuse!("{at}: at most {MAX_COUNTERS} volatile counters and {MAX_WORDS} words in all");
   }

   let mut source = NO_SLOT;

   if let Some(bound) = entry.given("bound_to") {
      if position(&BOUND_TO, Some(bound)).is_none() {
         refuse!("{at}.bound_to: {}", BOUND_TO.map(repr_text).join(" or "));
      }

      source = take(&mut slots.sources);
      flags |= VOLATILE_BOUND;

      if slots.sources > MAX_BOUND {
         refuse!("{at}: at most {MAX_BOUND} bound volatiles (bound_to) in all");
      }
   }

   let place = format!("{at}.clears_on");
   let clears = match entry.get("clears_on") {
      None => CLEARS_ON.map(|(name, _)| name.to_string()).to_vec(),
      given => name_list(given, &place)?,
   };

   for clear in clears {
      match CLEARS_ON.iter().find(|(name, _)| *name == clear) {
         Some((_, flag)) => flags |= flag,
         None => refuse!("{place}: {}", CLEARS_ON.map(|(name, _)| name).join(", ")),
      }
   }

   for (key, flag) in [("passes", VOLATILE_PASSES), ("hud", VOLATILE_HUD)] {
      if is_filled(entry.get(key)) {
         flags |= flag;
      }
   }

   let skip = match entry.get("skip") {
      Some(Json::Bool(true)) => pair((1, 1)),
      given if is_filled(given) => {
         let given = given.unwrap_or(&Json::Null);
         pair(odds_up_to(given, &format!("{at}.skip"), U8_MAX)?)
      }
      _ => Json::Null,
   };
   let said = own_texts(entry.get("texts"), at, texts, messages)?;

   if !skip.is_null() && !said.has("skip") {
      refuse!("{at}.texts: a lost turn needs a skip text");
   }

   let shown = texts.text(&name.into(), &format!("{at}.name"))?;
   let tags = name_list(entry.get("tags"), &format!("{at}.tags"))?;
   let template = Json::object([
      ("rolled", rolled.map(pair).unwrap_or_default()),
      ("counts", COUNTS[counts].into()),
      ("skip", skip),
      ("chain", chain),
   ]);
   Ok(Json::object([
      ("name", shown),
      ("source_name", name.into()),
      ("counter", counter.into()),
      ("word", word.into()),
      ("source", source.into()),
      ("flags", flags.into()),
      ("texts", said),
      ("tags", Json::array(tags)),
      ("template", template),
      ("owner", 0.into()),
   ]))
}

fn record_list<'a>(entries: Option<&'a Json>, key: &str, most: usize, at: &str) -> Outcome<&'a [Json]> {
   match entries {
      None => Ok(&[]),
      Some(Json::Array(entries)) if entries.len() <= most => Ok(entries),
      Some(_) => refuse!("{at}: {key} must be a list of at most {most} records"),
   }
}

/// Compiles the side conditions.
pub fn compile_side_conditions(
   entries: Option<&Json>,
   at: &str,
   texts: &Texts,
   messages: &MessageNames,
) -> Outcome<Vec<Json>> {
   compile_conditions(entries, "side_conditions", at, texts, messages)
}

/// Compiles the field conditions.
pub fn compile_field_conditions(
   entries: Option<&Json>,
   at: &str,
   texts: &Texts,
   messages: &MessageNames,
) -> Outcome<Vec<Json>> {
   compile_conditions(entries, "field_conditions", at, texts, messages)
}

fn compile_conditions(
   entries: Option<&Json>,
   key: &str,
   at: &str,
   texts: &Texts,
   messages: &MessageNames,
) -> Outcome<Vec<Json>> {
   let has_layers = key == "side_conditions";
   let (keys, most): (&[&str], usize) = if has_layers {
      (&SIDE_KEYS, MAX_SIDE_CONDITIONS)
   } else {
      (&FIELD_KEYS, MAX_FIELD_CONDITIONS)
   };
   let mut conditions: Vec<Json> = Vec::new();
   let mut is_twice = false;

   for (index, entry) in record_list(entries, key, most, at)?.iter().enumerate() {
      let at = format!("{at}: {key}[{index}]");
      check_keys(entry, keys, &at)?;
      let name = part(entry, "name");
      let shown = texts.text(name, &format!("{at}.name"))?;
      let turns = integer_or(entry, "turns", 0, (0, U8_MAX), &format!("{at}.turns"))?;
      let mut condition = Json::object([
         ("name", shown),
         ("source_name", name.clone()),
         ("turns", turns.into()),
      ]);

      if has_layers {
         let layers = integer_or(entry, "layers", 1, (1, U8_MAX), &format!("{at}.layers"))?;
         condition.set("layers", layers);
      }

      condition.set("texts", own_texts(entry.get("texts"), &at, texts, messages)?);
      let tags = name_list(entry.get("tags"), &format!("{at}.tags"))?;
      condition.set("tags", Json::array(tags));
      condition.set("owner", 0);
      is_twice |= conditions.iter().any(|own| part(own, "source_name") == name);
      conditions.push(condition);
   }

   if is_twice {
      refuse!("{at}: {key}: two records share a name");
   }

   Ok(conditions)
}

/// The texts of the conditions themselves: they follow the battle's own texts.
#[derive(Clone, Debug, Default)]
pub struct ConditionTexts {
   /// What each is called.
   pub names: Vec<String>,
   /// Their codes.
   pub codes: Vec<Json>,
   /// Their ids by slot, by kind and name of the condition.
   ids: Vec<(&'static str, String, Json)>,
}

impl ConditionTexts {
   /// Numbers the texts of the volatile statuses, side conditions and field conditions.
   pub fn new(records: [(&'static str, &[Json]); 3], first: usize) -> Self {
      let mut table = Self::default();

      for (kind, records) in records {
         for record in records {
            let name = record.text("source_name").unwrap_or_default();
            let mut ids = JsonObject::new();

            for (slot, text) in part(record, "texts").as_object().into_iter().flatten() {
               let [Json::Text(what), codes] = text.as_array().map_or(&[][..], Vec::as_slice) else {
                  continue;
               };

               if what == "text" {
                  ids.insert(slot.clone(), (first + table.names.len()).into());
                  table.names.push(format!("{kind} {name}: {slot}"));
                  table.codes.push(codes.clone());
               }
            }

            table.ids.push((kind, name.to_string(), Json::Object(ids)));
         }
      }

      table
   }

   fn of(&self, kind: &str, name: &str) -> Json {
      let found = self
         .ids
         .iter()
         .find(|(own_kind, own_name, _)| *own_kind == kind && own_name == name);
      found
         .map(|(_, _, ids)| ids.clone())
         .unwrap_or(Json::Object(JsonObject::new()))
   }
}

/// The ids of a record's texts by slot.
fn slot_ids(record: &Json, slots: &[&str]) -> Json {
   let texts = part(record, "texts");
   let given = (CONDITION_TEXT..)
      .zip(slots)
      .filter(|(_, slot)| texts.given(slot).is_some());
   Json::Object(given.map(|(id, slot)| (slot.to_string(), id.into())).collect())
}

/// The conditions as the effect compiler's structure lists them.
pub fn condition_entries(
   statuses: (&[Json], &[String]),
   weathers: (&[Json], &[String]),
   volatiles: &[Json],
   side_conditions: &[Json],
   field_conditions: &[Json],
   texts: &ConditionTexts,
) -> Json {
   let source_name = |record: &Json| part(record, "source_name").clone();
   let own_ids = |kind: &str, record: &Json| texts.of(kind, record.text("source_name").unwrap_or_default());
   let statuses = statuses.1.iter().zip(&statuses.0[1..]).map(|(name, status)| {
      Json::object([
         ("name", name.as_str().into()),
         ("texts", slot_ids(status, &STATUS_TEXTS)),
      ])
   });
   let weathers = weathers.1.iter().zip(weathers.0).map(|(name, weather)| {
      Json::object([
         ("name", name.as_str().into()),
         ("texts", slot_ids(weather, &WEATHER_TEXTS)),
         ("turns", part(weather, "turns").clone()),
      ])
   });
   let volatiles = volatiles.iter().map(|volatile| {
      Json::object([
         ("name", source_name(volatile)),
         ("counter", (number(volatile, "counter") != NO_SLOT).into()),
         ("word", (number(volatile, "word") != NO_SLOT).into()),
         ("texts", own_ids("volatile", volatile)),
      ])
   });
   let conditions = |kind: &str, records: &[Json]| {
      Json::array(records.iter().map(|condition| {
         Json::object([
            ("name", source_name(condition)),
            ("turns", part(condition, "turns").clone()),
            ("texts", own_ids(kind, condition)),
         ])
      }))
   };
   Json::object([
      ("statuses", Json::array(statuses)),
      ("weathers", Json::array(weathers)),
      ("volatiles", Json::array(volatiles)),
      ("side_conditions", conditions("side_condition", side_conditions)),
      (
         "field_conditions",
         conditions("field_condition", field_conditions),
      ),
   ])
}

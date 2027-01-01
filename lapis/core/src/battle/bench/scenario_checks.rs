//! Checks the shape of a scenario: its keys, kinds and ranges. The names it uses are checked with a battle.

use crate::compilers::ruleset::contract::STAGE_LIMIT;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

use super::{SCENARIO_SCHEMA, STOP_END};

/// The traces a run can write.
pub const TRACES: [&str; 3] = ["rng", "vm", "events"];

/// Who decides for a party; the first when a party names none.
pub const CONTROLLERS: [&str; 2] = ["ai", "human"];

/// What a party can be besides.
pub const PARTY_FLAGS: [&str; 2] = ["no_escape", "unowned"];

/// The questions of effect logic a scenario can answer.
pub const ANSWER_KINDS: [&str; 3] = ["choice", "learn_move", "switch_target"];

/// How a run ends: with the battle, or after a number of turns or steps.
pub const STOP_KINDS: [&str; 3] = [STOP_END, "turns", "steps"];

/// Whether the transcript also shows the texts of effect logic.
pub const OWNER_TEXTS_KEY: &str = "owner_texts";

/// Former keys of a poke with their new names.
pub const RETIRED_POKE_KEYS: [(&str, &str); 2] =
   [("status_turns", "status_counter"), ("escalation", "status_aux")];

/// Former keys of a member with what replaced them.
const RETIRED_MEMBER_KEYS: [(&str, &str); 1] = [(
   "pp",
   "PP is a resource now: \"resources\": {\"pp\": [n per move slot]}",
)];

/// The keys of a scenario.
const SCENARIO_KEYS: [&str; 17] = [
   "schema",
   "name",
   "description",
   "expect",
   "rng",
   "format",
   "seed",
   "no_escape",
   "field",
   "parties",
   "pokes",
   "choices",
   "answers",
   "stop",
   "step_limit",
   "trace",
   OWNER_TEXTS_KEY,
];

/// The keys of a party.
const PARTY_KEYS: [&str; 8] = [
   "side",
   "controller",
   "data",
   "members",
   "flags",
   "rank",
   "ai",
   "bag",
];

/// The keys of a choice to use an item, sorted.
const ITEM_CHOICE_KEYS: [&str; 4] = ["item", "member", "slot", "target"];

/// The keys of any other choice.
const CHOICE_KEYS: [&str; 3] = ["move", "target", "switch"];

/// The keys of a member.
const MEMBER_KEYS: [&str; 12] = [
   "species",
   "level",
   "seed",
   "moves",
   "resources",
   "passive_slot",
   "trait",
   "item",
   "hp",
   "status",
   "status_counter",
   "experience",
];

/// The keys of a poke.
const POKE_KEYS: [&str; 11] = [
   "party",
   "member",
   "hp",
   "status",
   "status_counter",
   "status_aux",
   "counters",
   "item",
   "volatiles",
   "stages",
   "resources",
];

/// The keys of the field.
const FIELD_KEYS: [&str; 2] = ["weather", "weather_turns"];

/// Largest number of one byte, two bytes and four bytes.
pub(super) const BYTE_MAX: i64 = 0xFF;
const WORD_MAX: i64 = 0xFFFF;
const LONG_MAX: i64 = 0xFFFF_FFFF;

/// Most steps a run may take.
const STEP_LIMIT_MAX: i64 = LONG_MAX >> 1;

/// Most parties in a battle.
const MAX_PARTIES: usize = 6;

/// Whether a value is a generator's name.
pub fn is_generator_name(name: &str) -> bool {
   let is_letter = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
   name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(is_letter)
}

/// Whether a value is a whole number, however large.
pub(super) fn is_whole(value: &Json) -> bool {
   matches!(value, Json::Integer(_) | Json::BigInteger(_))
}

/// The problems of a scenario, as "PLACE: MESSAGE"; none when it is well formed.
pub fn shape_problems(scenario: &Json) -> Vec<String> {
   let mut problems = Problems::default();
   problems.scenario(scenario);
   problems.0
}

/// Refuses a scenario that is not well formed.
pub fn check_shape(scenario: &Json) -> Outcome<()> {
   let problems = shape_problems(scenario);

   if !problems.is_empty() {
      refuse!("{}", problems.join("; "));
   }

   Ok(())
}

#[derive(Default)]
struct Problems(Vec<String>);

impl Problems {
   fn add(&mut self, place: &str, message: &str) {
      self.0.push(format!("{place}: {message}"));
   }

   fn whole(&mut self, place: &str, value: &Json, lowest: i64, highest: i64) {
      if !value
         .as_integer()
         .is_some_and(|number| (lowest..=highest).contains(&number))
      {
         self.add(place, &format!("an integer {lowest}..{highest}"));
      }
   }

   /// Checks the whole numbers an object has under some keys, each from 0 to its highest.
   fn wholes(&mut self, place: &str, entry: &Json, keys: &[(&str, i64)]) {
      for (key, highest) in keys {
         if let Some(value) = entry.get(key) {
            self.whole(&format!("{place}.{key}"), value, 0, *highest);
         }
      }
   }

   /// Whether a value is an object; keys that are not allowed are problems.
   fn keys(&mut self, place: &str, value: &Json, allowed: &[&str]) -> bool {
      let Some(entries) = value.as_object() else {
         self.add(if place.is_empty() { "scenario" } else { place }, "an object");
         return false;
      };
      let before = if place.is_empty() {
         String::new()
      } else {
         format!("{place}.")
      };

      for key in entries.keys().filter(|key| !allowed.contains(&key.as_str())) {
         self.add(&format!("{before}{key}"), "unknown member");
      }

      true
   }

   fn name(&mut self, place: &str, value: &Json) {
      if value.as_text().is_none() {
         self.add(place, "a name");
      }
   }

   fn name_or_null(&mut self, place: &str, value: &Json) {
      if value.as_text().is_none() && !value.is_null() {
         self.add(place, "a name or null");
      }
   }

   fn names_or_null(&mut self, place: &str, entry: &Json, keys: &[&str]) {
      for key in keys {
         if let Some(value) = entry.get(key) {
            self.name_or_null(&format!("{place}.{key}"), value);
         }
      }
   }

   fn flag(&mut self, place: &str, value: Option<&Json>) {
      if value.is_some_and(|value| value.as_bool().is_none()) {
         self.add(place, "true or false");
      }
   }

   /// The resources of a member or a poke: a number, or one for each move.
   fn resources(&mut self, place: &str, value: &Json) {
      let Some(entries) = value.as_object() else {
         self.add(
            place,
            "an object of resource name: value (or a list, one per move slot)",
         );
         return;
      };

      for (name, value) in entries {
         match value {
            Json::Array(values) => {
               for (index, value) in values.iter().enumerate() {
                  self.whole(&format!("{place}.{name}[{index}]"), value, 0, WORD_MAX);
               }
            }
            value => self.whole(&format!("{place}.{name}"), value, 0, WORD_MAX),
         }
      }
   }

   fn item_choice(&mut self, place: &str, choice: &Json) {
      let mut keys = choice.as_object().into_iter().flat_map(|choice| choice.keys());

      if keys.any(|key| !ITEM_CHOICE_KEYS.contains(&key.as_str())) {
         self.add(
            place,
            &format!("an item choice has {}", ITEM_CHOICE_KEYS.join(", ")),
         );
      }

      if let Some(item) = choice.get("item") {
         self.name(&format!("{place}.item"), item);
      }

      self.wholes(
         place,
         choice,
         &["target", "member", "slot"].map(|key| (key, BYTE_MAX)),
      );
   }

   fn choice(&mut self, place: &str, choice: &Json) {
      if matches!(choice.as_text(), Some("first" | "run")) {
         return;
      }

      if choice.has("item") {
         return self.item_choice(place, choice);
      }

      let fits = choice.as_object().is_some_and(|entries| {
         entries.keys().all(|key| CHOICE_KEYS.contains(&key.as_str()))
            && choice.has("move") != choice.has("switch")
      });

      if !fits {
         self.add(
            place,
            r#""first", "run", {"move": slot or name, "target": n} or {"switch": member}"#,
         );
         return;
      }

      if choice
         .get("move")
         .is_some_and(|named| named.as_text().is_none() && !is_whole(named))
      {
         self.add(&format!("{place}.move"), "a slot or a move name");
      }

      self.wholes(place, choice, &["target", "switch"].map(|key| (key, BYTE_MAX)));
   }

   fn choices(&mut self, choices: &[Json]) {
      for (turn, entry) in choices.iter().enumerate() {
         let place = format!("choices[{turn}]");

         match entry {
            Json::Array(own) => {
               if own.is_empty() {
                  self.add(&place, "a non-empty list of choices");
               }

               for (index, choice) in own.iter().enumerate() {
                  self.choice(&format!("{place}[{index}]"), choice);
               }
            }
            choice => self.choice(&place, choice),
         }
      }
   }

   fn answer(&mut self, place: &str, answer: &Json) {
      let entries = answer.as_object().filter(|entries| entries.len() == 1);
      let only = entries.and_then(|entries| entries.iter().next());

      match only {
         Some((kind, value)) if ANSWER_KINDS.contains(&kind.as_str()) => {
            self.whole(&format!("{place}.{kind}"), value, 0, BYTE_MAX);
         }
         _ => self.add(
            place,
            &format!("{{kind: value}} with kind one of {}", ANSWER_KINDS.join(", ")),
         ),
      }
   }

   fn member(&mut self, place: &str, member: &Json) {
      let mut known = MEMBER_KEYS.to_vec();

      for (key, message) in RETIRED_MEMBER_KEYS {
         known.push(key);

         if member.has(key) {
            self.add(&format!("{place}.{key}"), message);
         }
      }

      if !self.keys(place, member, &known) {
         return;
      }

      if !member.has("species") || !member.has("level") {
         self.add(place, r#"a member needs "species" and "level""#);
      }

      if let Some(species) = member.get("species") {
         self.name(&format!("{place}.species"), species);
      }

      if let Some(level) = member.get("level") {
         self.whole(&format!("{place}.level"), level, 1, BYTE_MAX);
      }

      if let Some(own) = member.get("trait") {
         self.name(&format!("{place}.trait"), own);
      }

      self.names_or_null(place, member, &["item", "status"]);
      self.wholes(
         place,
         member,
         &[
            ("seed", LONG_MAX),
            ("passive_slot", BYTE_MAX),
            ("hp", WORD_MAX),
            ("status_counter", BYTE_MAX),
            ("experience", LONG_MAX),
         ],
      );

      match member.get("moves") {
         None => {}
         Some(Json::Array(moves)) => {
            for (index, own) in moves.iter().enumerate() {
               self.name_or_null(&format!("{place}.moves[{index}]"), own);
            }
         }
         Some(_) => self.add(&format!("{place}.moves"), "a list of move names"),
      }

      if let Some(resources) = member.get("resources") {
         self.resources(&format!("{place}.resources"), resources);
      }
   }

   fn bag(&mut self, place: &str, bag: &Json) {
      let Some(entries) = bag.as_object() else {
         self.add(place, "an object of item name -> count");
         return;
      };

      for (item, count) in entries {
         self.whole(&format!("{place}.{item}"), count, 1, WORD_MAX);
      }
   }

   fn party(&mut self, place: &str, party: &Json) {
      if !self.keys(place, party, &PARTY_KEYS) {
         return;
      }

      match party.get("side") {
         None => self.add(place, r#"a party needs "side""#),
         Some(side) => self.whole(&format!("{place}.side"), side, 0, BYTE_MAX),
      }

      let is_one_of =
         |value: &Json, names: &[&str]| value.as_text().is_some_and(|name| names.contains(&name));

      if party
         .get("controller")
         .is_some_and(|named| !is_one_of(named, &CONTROLLERS))
      {
         let message = format!("one of {}", CONTROLLERS.join(", "));
         self.add(&format!("{place}.controller"), &message);
      }

      self.wholes(place, party, &[("rank", BYTE_MAX)]);

      if let Some(profile) = party.get("ai") {
         self.name(&format!("{place}.ai"), profile);
      }

      if let Some(bag) = party.get("bag") {
         self.bag(&format!("{place}.bag"), bag);
      }

      let are_flags = |flags: &Json| {
         let flags = flags.as_array();
         flags.is_some_and(|flags| flags.iter().all(|flag| is_one_of(flag, &PARTY_FLAGS)))
      };

      if party.get("flags").is_some_and(|flags| !are_flags(flags)) {
         let message = format!("a list of {}", PARTY_FLAGS.join(", "));
         self.add(&format!("{place}.flags"), &message);
      }

      match (party.get("data"), party.get("members")) {
         (Some(name), None) => self.name(&format!("{place}.data"), name),
         (None, Some(Json::Array(members))) if !members.is_empty() => {
            for (index, member) in members.iter().enumerate() {
               self.member(&format!("{place}.members[{index}]"), member);
            }
         }
         (None, Some(_)) => self.add(&format!("{place}.members"), "a non-empty list"),
         _ => self.add(
            place,
            r#"either "data" (a party of the data) or "members" (records)"#,
         ),
      }
   }

   fn poke(&mut self, place: &str, poke: &Json) {
      for (old, new) in RETIRED_POKE_KEYS {
         if poke.has(old) {
            let message = format!(
               "the poke key is {} now (the engine's generic name)",
               repr_text(new)
            );
            self.add(&format!("{place}.{old}"), &message);
         }
      }

      if !self.keys(place, poke, &POKE_KEYS) {
         return;
      }

      if !poke.has("party") || !poke.has("member") {
         self.add(place, r#"a poke needs "party" and "member""#);
      }

      self.wholes(
         place,
         poke,
         &[
            ("party", MAX_PARTIES as i64 - 1),
            ("member", BYTE_MAX),
            ("hp", WORD_MAX),
            ("status_counter", BYTE_MAX),
            ("status_aux", BYTE_MAX),
         ],
      );
      self.names_or_null(place, poke, &["status", "item"]);

      match poke.get("counters") {
         None => {}
         Some(Json::Object(counters)) => {
            for (name, value) in counters {
               self.whole(&format!("{place}.counters.{name}"), value, 0, BYTE_MAX);
            }
         }
         Some(_) => self.add(
            &format!("{place}.counters"),
            "an object of volatile name: counter value",
         ),
      }

      match poke.get("volatiles") {
         None => {}
         Some(Json::Array(volatiles)) => {
            for (index, name) in volatiles.iter().enumerate() {
               self.name(&format!("{place}.volatiles[{index}]"), name);
            }
         }
         Some(_) => self.add(&format!("{place}.volatiles"), "a list of volatile names"),
      }

      if let Some(resources) = poke.get("resources") {
         self.resources(&format!("{place}.resources"), resources);
      }

      match poke.get("stages") {
         None => {}
         Some(Json::Object(stages)) => {
            for (name, value) in stages {
               self.whole(
                  &format!("{place}.stages.{name}"),
                  value,
                  -STAGE_LIMIT,
                  STAGE_LIMIT,
               );
            }
         }
         Some(_) => self.add(&format!("{place}.stages"), "an object of stage name: value"),
      }
   }

   fn stop(&mut self, stop: &Json) {
      if stop.as_text() == Some(STOP_END) {
         return;
      }

      let entries = stop.as_object().filter(|entries| entries.len() == 1);

      match entries.and_then(|entries| entries.iter().next()) {
         Some((kind, count)) if STOP_KINDS[1..].contains(&kind.as_str()) => {
            self.whole(&format!("stop.{kind}"), count, 1, WORD_MAX);
         }
         _ => self.add("stop", r#""end", {"turns": n} or {"steps": n}"#),
      }
   }

   fn field(&mut self, field: &Json) {
      if self.keys("field", field, &FIELD_KEYS) {
         self.names_or_null("field", field, &["weather"]);
         self.wholes("field", field, &[("weather_turns", BYTE_MAX)]);
      }
   }

   /// The words, numbers and flags of the scenario itself.
   fn facts(&mut self, scenario: &Json) {
      if scenario.text("schema") != Some(SCENARIO_SCHEMA) {
         self.add("schema", &repr_text(SCENARIO_SCHEMA));
      }

      for key in ["name", "description", "expect"] {
         if scenario.get(key).is_some_and(|text| text.as_text().is_none()) {
            self.add(key, "a string");
         }
      }

      if scenario
         .get("rng")
         .is_some_and(|name| !name.as_text().is_some_and(is_generator_name))
      {
         self.add(
            "rng",
            "a generator name (lower-case letters, digits and _; \"default\": the engine's)",
         );
      }

      if let Some(format) = scenario.get("format") {
         self.name("format", format);
      }

      match scenario.get("seed") {
         None => self.add("scenario", r#"a scenario needs "seed""#),
         Some(seed) => self.whole("seed", seed, 0, LONG_MAX),
      }

      self.flag("no_escape", scenario.get("no_escape"));
      self.flag(OWNER_TEXTS_KEY, scenario.get(OWNER_TEXTS_KEY));
   }

   /// The entries of a list of the scenario; anything but a list is a problem.
   fn list<'a>(&mut self, scenario: &'a Json, key: &str) -> &'a [Json] {
      match scenario.get(key) {
         None => &[],
         Some(Json::Array(entries)) => entries,
         Some(_) => {
            self.add(key, "a list");
            &[]
         }
      }
   }

   fn scenario(&mut self, scenario: &Json) {
      if !self.keys("", scenario, &SCENARIO_KEYS) {
         return;
      }

      self.facts(scenario);

      if let Some(field) = scenario.get("field") {
         self.field(field);
      }

      match scenario.get("parties") {
         Some(Json::Array(parties)) if (1..=MAX_PARTIES).contains(&parties.len()) => {
            for (index, party) in parties.iter().enumerate() {
               self.party(&format!("parties[{index}]"), party);
            }
         }
         _ => self.add("parties", &format!("a list of 1 to {MAX_PARTIES} parties")),
      }

      for (index, poke) in self.list(scenario, "pokes").iter().enumerate() {
         self.poke(&format!("pokes[{index}]"), poke);
      }

      for (index, answer) in self.list(scenario, "answers").iter().enumerate() {
         self.answer(&format!("answers[{index}]"), answer);
      }

      let choices = self.list(scenario, "choices");
      self.choices(choices);

      if let Some(stop) = scenario.get("stop") {
         self.stop(stop);
      }

      if let Some(limit) = scenario.get("step_limit") {
         self.whole("step_limit", limit, 1, STEP_LIMIT_MAX);
      }

      if let Some(trace) = scenario.get("trace")
         && self.keys("trace", trace, &TRACES)
      {
         for (name, value) in trace.as_object().into_iter().flatten() {
            self.flag(&format!("trace.{name}"), Some(value));
         }
      }
   }
}

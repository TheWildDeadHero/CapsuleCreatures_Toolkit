//! The records of conditions: statuses, weathers, volatile statuses, and what lies on a side or on the whole field.

mod fields;

pub use fields::{FieldForm, condition_fields};

use super::species_fields::per_owner;
use super::{listed, moved_place, place_in, set_or_remove, swap};
use crate::battle::blank::new_entry;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::rename_places::follow_status_bonus;
use crate::battle::renames::{REFERENCES_SHOWN, Renaming};
use crate::battle::scenario_names::scenario_files;
use crate::compilers::battle::common::{U8_MAX, is_lower_name};
use crate::compilers::battle::conditions::{
   CONDITION_PLACEHOLDERS, MAX_BOUND, MAX_COUNTERS, MAX_FIELD_CONDITIONS, MAX_SIDE_CONDITIONS, MAX_STATUSES,
   MAX_VOLATILES, MAX_WORDS, STATUS_PLACEHOLDERS, STATUS_TEXTS, WEATHER_PLACEHOLDERS, WEATHER_TEXTS,
};
use crate::compilers::battle::layout::{AUTOMATIC, MAX_STATUS_BITS, status_id_bits};
use crate::compilers::battle::templates::CONDITION_TEXT_SLOTS;
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr_text};
use crate::refuse;

const NAME_KEY: &str = "name";
const TEXTS_KEY: &str = "texts";
const HANDLERS_KEY: &str = "handlers";
const MESSAGE_KEY: &str = "message";

/// The most weathers.
const MAX_WEATHERS: usize = U8_MAX as usize;

/// The text volatile statuses show besides those of every condition.
const SKIP_SLOT: &str = "skip";

/// The most places of a scenario that are listed.
const SCENARIO_USES_SHOWN: usize = 8;

/// A kind of condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionKind {
   /// Statuses, which a creature keeps after the battle.
   Status,
   /// Weathers.
   Weather,
   /// Volatile statuses, which end with the battle or before.
   Volatile,
   /// Conditions of a side.
   Side,
   /// Conditions of the whole field.
   Field,
}

/// A record's text at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionText {
   /// The moment.
   pub slot: String,
   /// The text, an object that names a message, or null.
   pub value: Json,
}

/// How much of what the engine holds the records use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConditionBudget {
   /// What is counted.
   pub label: &'static str,
   /// How many there are.
   pub used: usize,
   /// How many there can be.
   pub most: usize,
   /// More about it.
   pub note: String,
}

impl ConditionBudget {
   /// It as text.
   pub fn text(&self) -> String {
      let over = if self.used > self.most { " OVER" } else { "" };
      let note = if self.note.is_empty() {
         String::new()
      } else {
         format!(" ({})", self.note)
      };
      format!("{} {}/{}{over}{note}", self.label, self.used, self.most)
   }
}

impl ConditionKind {
   /// Every kind, in the engine's order.
   pub const ALL: [Self; 5] = [
      Self::Status,
      Self::Weather,
      Self::Volatile,
      Self::Side,
      Self::Field,
   ];

   /// Its word, also the kind of owner it is in effect logic.
   pub fn word(self) -> &'static str {
      match self {
         Self::Status => "status",
         Self::Weather => "weather",
         Self::Volatile => "volatile",
         Self::Side => "side_condition",
         Self::Field => "field_condition",
      }
   }

   /// The structure's key of its records.
   pub fn list(self) -> &'static str {
      match self {
         Self::Status => "statuses",
         Self::Weather => "weathers",
         Self::Volatile => "volatiles",
         Self::Side => "side_conditions",
         Self::Field => "field_conditions",
      }
   }

   /// The most records.
   pub fn most(self) -> usize {
      match self {
         Self::Status => MAX_STATUSES,
         Self::Weather => MAX_WEATHERS,
         Self::Volatile => MAX_VOLATILES,
         Self::Side => MAX_SIDE_CONDITIONS,
         Self::Field => MAX_FIELD_CONDITIONS,
      }
   }

   /// The moments of its texts, where the engine alone decides them.
   pub fn fixed_slots(self) -> &'static [&'static str] {
      match self {
         Self::Status => &STATUS_TEXTS,
         Self::Weather => &WEATHER_TEXTS,
         _ => &[],
      }
   }

   /// The moments the engine shows a text at, where a record's logic can have others.
   pub fn usual_slots(self) -> Vec<&'static str> {
      match self {
         Self::Status | Self::Weather => Vec::new(),
         Self::Volatile => CONDITION_TEXT_SLOTS.into_iter().chain([SKIP_SLOT]).collect(),
         Self::Side | Self::Field => CONDITION_TEXT_SLOTS.to_vec(),
      }
   }

   fn placeholders(self) -> &'static [&'static str] {
      match self {
         Self::Status => &STATUS_PLACEHOLDERS,
         Self::Weather => &WEATHER_PLACEHOLDERS,
         _ => &CONDITION_PLACEHOLDERS,
      }
   }

   /// What a new record holds, without its name.
   fn new_record(self) -> Json {
      let kind = match self {
         Self::Status => Kind::Statuses,
         Self::Weather => Kind::Weathers,
         _ => return Json::object([]),
      };
      new_entry(kind)
   }
}

/// Whether a volatile status needs a counter.
fn has_counter(record: &Json) -> bool {
   record.get("counter").is_some_and(Json::is_true)
      || record.list("duration").is_some()
      || record.given("chain").is_some()
}

/// Whether a volatile status needs a word.
fn has_word(record: &Json) -> bool {
   record.get("word").is_some_and(Json::is_true)
}

fn name_of(record: &Json) -> String {
   record.get(NAME_KEY).map_or("None".to_string(), plain)
}

fn record_line(kind: ConditionKind, index: usize, record: &Json) -> String {
   let value_text = |value: &Json| match value.as_text() {
      Some(text) => text.to_string(),
      None => json::format(value).trim().to_string(),
   };
   let fields = condition_fields(kind).iter();
   let mut parts: Vec<String> = fields
      .filter_map(|(key, _)| Some(format!("{key} {}", value_text(record.get(key)?))))
      .collect();

   if kind == ConditionKind::Volatile {
      let slots = [("counter", has_counter(record)), ("word", has_word(record))];
      let slots: Vec<&str> = slots
         .into_iter()
         .filter_map(|(slot, is_taken)| is_taken.then_some(slot))
         .collect();
      parts.push(format!("slots: {}", listed(&slots)));
   }

   let texts = record.get(TEXTS_KEY).and_then(Json::as_object);

   if let Some(texts) = texts.filter(|texts| !texts.is_empty()) {
      let slots: Vec<&str> = texts.keys().map(String::as_str).collect();
      parts.push(format!("texts {}", slots.join(", ")));
   }

   let handlers = record.entries(HANDLERS_KEY).len();

   if handlers > 0 {
      parts.push(format!("{handlers} point handler(s)"));
   }

   let shown = if parts.is_empty() {
      "no fields".to_string()
   } else {
      parts.join("; ")
   };
   format!("{index} {}: {shown}", name_of(record))
}

/// The places of a scenario that name a record.
fn places_in_scenario(scenario: &Json, kind: ConditionKind, name: &str) -> Vec<String> {
   let mut found = Vec::new();
   let has_name = |names: Option<&Json>| match names {
      Some(Json::Array(names)) => names.iter().any(|own| own.as_text() == Some(name)),
      Some(Json::Object(names)) => names.contains_key(name),
      _ => false,
   };
   let pokes = scenario.entries("pokes").iter();

   for (index, poke) in pokes.filter(|poke| poke.as_object().is_some()).enumerate() {
      match kind {
         ConditionKind::Volatile if has_name(poke.get("volatiles")) || has_name(poke.get("counters")) => {
            found.push(format!("pokes[{index}]"));
         }
         ConditionKind::Status if poke.text("status") == Some(name) => {
            found.push(format!("pokes[{index}].status"));
         }
         _ => {}
      }
   }

   let field = scenario.get("field");

   if kind == ConditionKind::Weather && field.is_some_and(|field| field.text("weather") == Some(name)) {
      found.push("field.weather".to_string());
   }

   found
}

impl BattleProject {
   /// The names of a kind's records.
   pub fn condition_names(&self, kind: ConditionKind) -> Vec<String> {
      let records = self.list(kind.list());
      records
         .iter()
         .filter_map(|record| record.text(NAME_KEY).map(str::to_string))
         .collect()
   }

   fn condition_place(&self, kind: ConditionKind, name: &str) -> Outcome<usize> {
      let records = self.list(kind.list());

      match records
         .iter()
         .position(|record| record.text(NAME_KEY) == Some(name))
      {
         Some(place) => Ok(place),
         None => refuse!(
            "no {} {} ({}: {})",
            kind.word(),
            repr_text(name),
            kind.list(),
            listed(&self.condition_names(kind))
         ),
      }
   }

   /// A record.
   pub fn condition(&self, kind: ConditionKind, name: &str) -> Outcome<Json> {
      let place = self.condition_place(kind, name)?;
      Ok(self.list(kind.list())[place].clone())
   }

   fn amend_condition(&self, kind: ConditionKind, name: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      let place = self.condition_place(kind, name)?;
      self.amend(kind.list(), |data| {
         change(&mut data.list_or_new(kind.list())[place])
      });
      Ok(())
   }

   /// How much of what the engine holds the conditions use.
   pub fn condition_budgets(&self) -> Vec<ConditionBudget> {
      let volatiles = self.list(ConditionKind::Volatile.list());
      let volatiles: Vec<&Json> = volatiles
         .iter()
         .filter(|record| record.as_object().is_some())
         .collect();
      let count = |fits: &dyn Fn(&Json) -> bool| volatiles.iter().filter(|record| fits(record)).count();
      let layout = self.value("monster_layout");
      let choice = layout.as_ref().and_then(|layout| layout.get("status_bits"));
      let statuses = self.condition_names(ConditionKind::Status).len();
      let (most, note) = match status_id_bits(choice, statuses as i64, "status_bits") {
         Err(_) => (MAX_STATUSES, "too many for the status id bits".to_string()),
         Ok(bits) => match choice.filter(|choice| choice.as_text() != Some(AUTOMATIC)) {
            None => (
               MAX_STATUSES,
               format!("{bits} id bits (auto: up to {MAX_STATUS_BITS})"),
            ),
            Some(choice) => (
               MAX_STATUSES.min((1 << bits) - 1),
               format!("{bits} id bits (status_bits {})", plain(choice)),
            ),
         },
      };
      let plain_row = |label: &'static str, used: usize, most: usize| ConditionBudget {
         label,
         used,
         most,
         note: String::new(),
      };
      let records = |label: &'static str, kind: ConditionKind| {
         plain_row(label, self.condition_names(kind).len(), kind.most())
      };
      vec![
         plain_row("volatile bits", volatiles.len(), MAX_VOLATILES),
         plain_row("volatile counters", count(&has_counter), MAX_COUNTERS as usize),
         plain_row("volatile words", count(&has_word), MAX_WORDS as usize),
         plain_row(
            "bound volatiles",
            count(&|record| record.given("bound_to").is_some()),
            MAX_BOUND as usize,
         ),
         ConditionBudget {
            label: "status ids",
            used: statuses,
            most,
            note,
         },
         records("weathers", ConditionKind::Weather),
         records("side conditions", ConditionKind::Side),
         records("field conditions", ConditionKind::Field),
      ]
   }

   /// What the engine says about a text of a kind; nothing when it is fine.
   pub fn condition_text_problem(&self, kind: ConditionKind, text: &Json) -> Option<String> {
      if text.as_text().is_none() {
         return Some("a text is a string".to_string());
      }

      let encode = || {
         self
            .engine_texts()?
            .encode_with_terms(text, "text", kind.placeholders())
      };
      encode().err().map(|problem| problem.message().to_string())
   }

   fn checked_condition_name(
      &self,
      kind: ConditionKind,
      name: &str,
      current: Option<&str>,
   ) -> Outcome<String> {
      let own = name.trim();

      if own.is_empty() {
         refuse!("names can't be empty");
      }

      if Some(own) != current && self.condition_names(kind).iter().any(|known| known == own) {
         refuse!("there is already a {} {}", kind.word(), repr_text(own));
      }

      self.engine_texts()?.encode(&own.into(), NAME_KEY, &[])?;
      Ok(own.to_string())
   }

   /// Adds a record, new or a copy of another, inside a step of the battle. Gives its place.
   pub fn add_condition(
      &self,
      kind: ConditionKind,
      name: &str,
      copy_of: Option<&str>,
      index: Option<i64>,
   ) -> Outcome<usize> {
      let name = self.checked_condition_name(kind, name, None)?;

      if self.condition_names(kind).len() >= kind.most() {
         refuse!("at most {} {} (the engine's limit)", kind.most(), kind.list());
      }

      let source = match copy_of {
         Some(source) => self.condition(kind, source)?,
         None => kind.new_record(),
      };
      let mut record = Json::object([(NAME_KEY, name.into())]);

      for (key, value) in source.as_object().into_iter().flatten() {
         if key != NAME_KEY {
            record.set(key, value.clone());
         }
      }

      Ok(self.amend(kind.list(), |data| {
         let records = data.list_or_new(kind.list());
         let at = place_in(records.len(), index);
         records.insert(at, record);
         at
      }))
   }

   /// The effect logic that names a record; its own is among it.
   pub fn condition_uses(&self, kind: ConditionKind, name: &str) -> Outcome<Vec<String>> {
      self.logic_references(&[kind.list()], name, None, "")
   }

   /// Removes a record neither effect logic nor the ruleset names, inside a step of the battle.
   pub fn remove_condition(&self, kind: ConditionKind, name: &str) -> Outcome<()> {
      let place = self.condition_place(kind, name)?;
      let mut users = per_owner(&self.condition_uses(kind, name)?);
      let what = format!("{} {}", kind.word(), repr_text(name));

      if !users.is_empty() {
         users.sort();
         users.dedup();
         users.truncate(REFERENCES_SHOWN);
         refuse!("{what} is still named by: {}", users.join(", "));
      }

      let before = self.ruleset_problem();
      self.amend(kind.list(), |data| data.list_or_new(kind.list()).remove(place));
      self.check_ruleset_kept(&what, before.as_deref())
   }

   /// Renames a record and what names it, inside a step of the battle. Gives how many places followed.
   pub fn rename_condition(&self, kind: ConditionKind, old: &str, new: &str) -> Outcome<usize> {
      self.condition_place(kind, old)?;
      let new = self.checked_condition_name(kind, new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      let label = format!("Rename {}", kind.word());
      let mut count = self
         .logic_references(&[kind.list()], old, Some(&new), &label)?
         .len();

      if kind == ConditionKind::Status {
         count += self.with_both(true, |_, structure| {
            let mut renaming = Renaming {
               old,
               new: Some(&new),
               found: Vec::new(),
            };
            follow_status_bonus(structure, &mut renaming);
            renaming.found.len()
         });
      }

      self.amend_condition(kind, old, |record| record.set(NAME_KEY, new))?;
      Ok(count)
   }

   /// Moves a record up or down, inside a step of the battle. Tells whether there was room.
   pub fn move_condition(&self, kind: ConditionKind, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.condition_place(kind, name)?;
      let Some(to) = moved_place(from, distance, self.list(kind.list()).len()) else {
         return Ok(false);
      };
      self.amend(kind.list(), |data| swap(data.list_or_new(kind.list()), from, to));
      Ok(true)
   }

   /// Sets a field of a record, inside a step of the battle; null and what the engine takes anyway leave it out.
   pub fn set_condition_field(
      &self,
      kind: ConditionKind,
      name: &str,
      field: &str,
      value: &Json,
   ) -> Outcome<()> {
      let record = self.condition(kind, name)?;
      let known = condition_fields(kind);
      let Some((_, form)) = known.iter().find(|(key, _)| *key == field) else {
         let known: Vec<&str> = known.iter().map(|(key, _)| *key).collect();
         refuse!(
            "unknown {} field {} (fields: {}; the name: rename; texts: text)",
            kind.word(),
            repr_text(field),
            known.join(", ")
         );
      };
      let what = format!("{}.{field}", kind.word());
      let value = if value.is_null() {
         None
      } else {
         self.condition_value(*form, &record, value, &what)?
      };
      let is_rolled = value.as_ref().is_some_and(|value| value.as_array().is_some());
      self.amend_condition(kind, name, |record| {
         set_or_remove(record, field, value);

         // Only a rolled duration counts down somewhere.
         if *form == FieldForm::Duration && !is_rolled {
            record.remove("counts");
         }
      })
   }

   /// The value of a record's text as the structure keeps it.
   fn checked_condition_text(&self, kind: ConditionKind, value: &Json) -> Outcome<Json> {
      let Some(given) = value.as_object() else {
         return match self.condition_text_problem(kind, value) {
            Some(problem) => refuse!("{problem}"),
            None => Ok(value.clone()),
         };
      };

      if !kind.fixed_slots().is_empty() {
         refuse!(
            "a {}'s texts are texts (engine messages: volatiles, side and field conditions)",
            kind.word()
         );
      }

      let message = value.text(MESSAGE_KEY).filter(|_| given.len() == 1);
      let message = message.filter(|message| self.message_keys().iter().any(|own| own == message));

      match message {
         Some(message) => Ok(Json::object([(MESSAGE_KEY, message.into())])),
         None => refuse!(
            "{{\"message\": KEY}} names an engine message the battle data gives (an optional one needs its text in \
             the messages first)"
         ),
      }
   }

   /// Sets a text of a record, inside a step of the battle: a text, an object that names a message, or null for none.
   pub fn set_condition_text(
      &self,
      kind: ConditionKind,
      name: &str,
      slot: &str,
      value: &Json,
   ) -> Outcome<()> {
      self.condition_place(kind, name)?;
      let fixed = kind.fixed_slots();

      if !fixed.is_empty() && !fixed.contains(&slot) {
         refuse!(
            "a {}'s text slots are {} (got {})",
            kind.word(),
            fixed.join(", "),
            repr_text(slot)
         );
      }

      if fixed.is_empty() && !is_lower_name(slot) {
         refuse!("a text slot is a lower-case name (got {})", repr_text(slot));
      }

      if !value.is_null() {
         let value = self.checked_condition_text(kind, value)?;
         return self.amend_condition(kind, name, |record| {
            record.object_or_new(TEXTS_KEY).set(slot, value);
         });
      }

      self.amend_condition(kind, name, |record| {
         let texts = record.get_mut(TEXTS_KEY).and_then(Json::as_object_mut);
         let is_empty = texts.is_some_and(|texts| {
            texts.shift_remove(slot);
            texts.is_empty()
         });

         if is_empty {
            record.remove(TEXTS_KEY);
         }
      })
   }

   /// The texts of a record: those the engine shows first.
   pub fn condition_texts(&self, kind: ConditionKind, name: &str) -> Outcome<Vec<ConditionText>> {
      let record = self.condition(kind, name)?;
      let given = record.get(TEXTS_KEY).and_then(Json::as_object);
      let given = given.cloned().unwrap_or_default();
      let mut slots = kind.fixed_slots().to_vec();

      if slots.is_empty() {
         slots = kind.usual_slots();
         slots.retain(|slot| given.contains_key(*slot));
      }

      let others = given.keys().map(String::as_str);
      let others: Vec<&str> = others.filter(|slot| !slots.contains(slot)).collect();
      let text = |slot: &str| ConditionText {
         slot: slot.to_string(),
         value: given.get(slot).cloned().unwrap_or_default(),
      };
      Ok(slots.into_iter().chain(others).map(text).collect())
   }

   /// The game's scenarios, as saved, that name a record.
   pub fn condition_scenarios(&self, kind: ConditionKind, name: &str) -> Vec<String> {
      let mut found = Vec::new();

      for path in scenario_files(self.battle().path()) {
         let Ok(scenario) = json::load(&path) else {
            continue;
         };
         let file = self.relative_name(&path);
         let places = places_in_scenario(&scenario, kind, name).into_iter();
         found.extend(
            places
               .take(SCENARIO_USES_SHOWN)
               .map(|place| format!("{file}: {place}")),
         );
      }

      found
   }

   /// A kind's records as text, then how much of what the engine holds the conditions use.
   pub fn condition_lines(&self, kind: ConditionKind) -> Vec<String> {
      let records = self.list(kind.list());
      let records = records.iter().filter(|record| record.as_object().is_some());
      let lines = records
         .enumerate()
         .map(|(index, record)| record_line(kind, index, record));
      let budgets = self.condition_budgets();
      lines.chain(budgets.iter().map(ConditionBudget::text)).collect()
   }

   /// Everything about a record as text.
   pub fn condition_report(&self, kind: ConditionKind, name: &str) -> Outcome<Vec<String>> {
      let record = self.condition(kind, name)?;
      let names = self.condition_names(kind);
      let index = names.iter().position(|own| own == name).unwrap_or_default();
      let mut lines = vec![record_line(kind, index, &record)];

      for text in self.condition_texts(kind, name)? {
         let value = if text.value.is_null() {
            "(none)".to_string()
         } else {
            plain(&text.value)
         };
         lines.push(format!("  text {}: {value}", text.slot));
      }

      for (index, handler) in record.entries(HANDLERS_KEY).iter().enumerate() {
         let shown = |key: &str| handler.get(key).map_or("None".to_string(), plain);
         lines.push(format!(
            "  handler {index}: point {} {}",
            shown("point"),
            shown("code")
         ));
      }

      let uses = self.condition_uses(kind, name)?;
      lines.extend(uses.iter().map(|place| format!("  named by {place}")));
      let scenarios = self.condition_scenarios(kind, name);
      lines.extend(scenarios.iter().map(|place| format!("  bench {place}")));
      Ok(lines)
   }
}

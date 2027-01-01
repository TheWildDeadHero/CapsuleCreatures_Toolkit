//! The fields of the conditions' records and what each takes.

use super::ConditionKind;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::structure::listed;
use crate::battle::structure::name_lists::NameList;
use crate::compilers::battle::common::{U8_MAX, odds_up_to, pair, q8_within};
use crate::compilers::battle::conditions::{
   BOUND_TO, CLEARS_ON, COUNTS, DEFAULT_ESCALATION_CAP, DURATIONS, MAX_CHAIN_CAP, MAX_CHAIN_ODDS, MAX_TURNS,
   MIN_CHAIN_DENOMINATOR, distinct_names,
};
use crate::error::Outcome;
use crate::json::{Json, repr};
use crate::refuse;

/// What a field of a record takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldForm {
   /// True, or left out.
   Flag,
   /// A number of a byte.
   Byte,
   /// How often it can be laid, a number of a byte above 0.
   Layers,
   /// A share of the most hit points.
   Share,
   /// Odds.
   Odds,
   /// Odds, or true for always.
   Skip,
   /// The least and the most turns.
   Turns,
   /// Types.
   Types,
   /// A type.
   Type,
   /// A flag of moves.
   MoveFlag,
   /// Tags.
   Tags,
   /// Whether damage grows, and how often.
   Escalating,
   /// A word, or the least and the most turns.
   Duration,
   /// Where a rolled duration counts down.
   Counts,
   /// What ends it.
   Clears,
   /// Odds that shrink with every use in a row.
   Chain,
   /// Whom it is bound to.
   Bound,
}

const STATUS_FIELDS: [(&str, FieldForm); 11] = [
   ("residual", FieldForm::Share),
   ("escalating", FieldForm::Escalating),
   ("skip", FieldForm::Odds),
   ("cure", FieldForm::Odds),
   ("turns", FieldForm::Turns),
   ("immune_types", FieldForm::Types),
   ("thawed_by_move", FieldForm::MoveFlag),
   ("thawed_by_hit", FieldForm::Type),
   ("cured_on_switch", FieldForm::Flag),
   ("color", FieldForm::Byte),
   ("tags", FieldForm::Tags),
];

const VOLATILE_FIELDS: [(&str, FieldForm); 11] = [
   ("duration", FieldForm::Duration),
   ("counts", FieldForm::Counts),
   ("counter", FieldForm::Flag),
   ("word", FieldForm::Flag),
   ("clears_on", FieldForm::Clears),
   ("passes", FieldForm::Flag),
   ("skip", FieldForm::Skip),
   ("chain", FieldForm::Chain),
   ("hud", FieldForm::Flag),
   ("tags", FieldForm::Tags),
   ("bound_to", FieldForm::Bound),
];

const WEATHER_FIELDS: [(&str, FieldForm); 4] = [
   ("residual", FieldForm::Share),
   ("immune_types", FieldForm::Types),
   ("turns", FieldForm::Byte),
   ("tags", FieldForm::Tags),
];

const SIDE_FIELDS: [(&str, FieldForm); 3] = [
   ("turns", FieldForm::Byte),
   ("layers", FieldForm::Layers),
   ("tags", FieldForm::Tags),
];

const FIELD_FIELDS: [(&str, FieldForm); 2] = [("turns", FieldForm::Byte), ("tags", FieldForm::Tags)];

/// The duration of a volatile status that gives none.
const USUAL_DURATION: &str = DURATIONS[1];

/// Where a rolled duration counts down when the record does not say.
const USUAL_COUNTS: &str = COUNTS[0];

/// The fields of a kind's records, in the editors' order. The name, the texts and the point handlers are apart.
pub fn condition_fields(kind: ConditionKind) -> &'static [(&'static str, FieldForm)] {
   match kind {
      ConditionKind::Status => &STATUS_FIELDS,
      ConditionKind::Weather => &WEATHER_FIELDS,
      ConditionKind::Volatile => &VOLATILE_FIELDS,
      ConditionKind::Side => &SIDE_FIELDS,
      ConditionKind::Field => &FIELD_FIELDS,
   }
}

fn whole(value: Option<&Json>, lowest: i64, highest: i64, what: &str) -> Outcome<i64> {
   let value = value.unwrap_or(&Json::Null);

   match value
      .as_integer()
      .filter(|number| (lowest..=highest).contains(number))
   {
      Some(number) => Ok(number),
      None => refuse!(
         "{what} is a whole number from {lowest} to {highest} (got {})",
         repr(value)
      ),
   }
}

/// Names of a list, each once.
fn names_among(value: &Json, known: &[String], what: &str, all: &str) -> Outcome<Vec<String>> {
   let Some(names) = distinct_names(value) else {
      refuse!("{what} is a list of distinct names");
   };
   let unknown: Vec<&str> = names
      .iter()
      .filter(|name| !known.contains(name))
      .map(String::as_str)
      .collect();

   if !unknown.is_empty() {
      refuse!(
         "{what}: {} not among the {all} ({})",
         unknown.join(", "),
         listed(known)
      );
   }

   Ok(names)
}

fn one_among(value: &Json, known: &[String], what: &str, all: &str) -> Outcome<Json> {
   let names = names_among(&Json::Array(vec![value.clone()]), known, what, all)?;
   Ok(names.into_iter().next().into())
}

fn some_names(names: Vec<String>) -> Option<Json> {
   (!names.is_empty()).then(|| Json::array(names))
}

/// A text without the spaces around it; other values as they are. Nothing for a text of spaces.
fn trimmed(value: &Json) -> Option<Json> {
   match value.as_text() {
      Some(text) => Some(text.trim()).filter(|text| !text.is_empty()).map(Json::from),
      None => Some(value.clone()),
   }
}

/// The least and the most of something.
fn spread(value: &Json, highest: i64, what: &str) -> Outcome<(i64, i64)> {
   let Some([least, most]) = value.as_array().map(Vec::as_slice) else {
      refuse!("{what} is [min, max]");
   };
   let (least, most) = (
      whole(Some(least), 0, highest, what)?,
      whole(Some(most), 0, highest, what)?,
   );

   if least > most {
      refuse!("{what}: min {least} is above max {most}");
   }

   Ok((least, most))
}

fn escalating(value: &Json, what: &str) -> Outcome<Option<Json>> {
   if let Some(is_on) = value.as_bool() {
      return Ok(is_on.then_some(true.into()));
   }

   let cap = if value.as_object().is_some() {
      value.get("cap")
   } else {
      Some(value)
   };
   let cap = whole(cap, 1, U8_MAX, &format!("{what}.cap"))?;
   Ok(Some(if cap == DEFAULT_ESCALATION_CAP {
      true.into()
   } else {
      Json::object([("cap", cap.into())])
   }))
}

fn duration(value: &Json, what: &str) -> Outcome<Option<Json>> {
   if value.as_array().is_some() {
      return Ok(Some(pair(spread(value, U8_MAX, what)?)));
   }

   match value.as_text().filter(|word| DURATIONS.contains(word)) {
      Some(USUAL_DURATION) => Ok(None),
      Some(word) => Ok(Some(word.into())),
      None => refuse!("{what} is one of {} or [min, max]", DURATIONS.join(", ")),
   }
}

fn chain(value: &Json, flags: &[String], what: &str) -> Outcome<Json> {
   let is_known = |key: &String| ["den", "cap", "kept_by"].contains(&key.as_str());

   if !value.as_object().is_some_and(|chain| chain.keys().all(is_known)) {
      refuse!("{what} is {{den, cap, kept_by}}");
   }

   let den = whole(
      value.get("den"),
      MIN_CHAIN_DENOMINATOR,
      U8_MAX,
      &format!("{what}.den"),
   )?;
   let cap = whole(value.get("cap"), 1, MAX_CHAIN_CAP, &format!("{what}.cap"))?;
   let odds = den.checked_pow(cap as u32);

   if odds.is_none_or(|odds| odds > MAX_CHAIN_ODDS) {
      refuse!("{what}: den^cap must stay below 2^31");
   }

   let mut chain = Json::object([("den", den.into()), ("cap", cap.into())]);

   if let Some(flag) = value.given("kept_by") {
      chain.set(
         "kept_by",
         one_among(flag, flags, &format!("{what}.kept_by"), "move flags")?,
      );
   }

   Ok(chain)
}

impl BattleProject {
   /// A field's value as the structure keeps it; nothing when it is what the engine takes anyway.
   pub(super) fn condition_value(
      &self,
      form: FieldForm,
      record: &Json,
      value: &Json,
      what: &str,
   ) -> Outcome<Option<Json>> {
      match form {
         FieldForm::Flag => match value.as_bool() {
            Some(is_on) => Ok(is_on.then_some(true.into())),
            None => refuse!("{what} is true or false"),
         },
         FieldForm::Byte => Ok(Some(whole(Some(value), 0, U8_MAX, what)?.into())),
         FieldForm::Layers => Ok(Some(whole(Some(value), 1, U8_MAX, what)?.into())),
         FieldForm::Share => {
            let Some(value) = trimmed(value) else {
               return Ok(None);
            };
            Ok((q8_within(&value, what, (0, U8_MAX))? != 0).then_some(value))
         }
         FieldForm::Skip if *value == Json::Bool(true) => Ok(Some(true.into())),
         FieldForm::Odds | FieldForm::Skip => {
            let Some(value) = trimmed(value).filter(|value| *value != Json::Bool(false)) else {
               return Ok(None);
            };
            Ok((odds_up_to(&value, what, U8_MAX)?.0 != 0).then_some(value))
         }
         FieldForm::Turns => {
            let turns = spread(value, MAX_TURNS, what)?;
            Ok((turns.1 != 0).then(|| pair(turns)))
         }
         FieldForm::Types => Ok(some_names(names_among(
            value,
            &self.names(Kind::Types),
            what,
            "types",
         )?)),
         FieldForm::Type => one_among(value, &self.names(Kind::Types), what, "types").map(Some),
         FieldForm::MoveFlag => {
            let flags = self.listed_names(NameList::MoveFlags);
            one_among(value, &flags, what, "move flags").map(Some)
         }
         FieldForm::Tags => {
            let tags = self.listed_names(NameList::Tags);
            Ok(some_names(names_among(value, &tags, what, "tags")?))
         }
         FieldForm::Escalating => escalating(value, what),
         FieldForm::Duration => duration(value, what),
         FieldForm::Counts => {
            let Some(place) = value.as_text().filter(|place| COUNTS.contains(place)) else {
               refuse!("{what} is one of {}", COUNTS.join(", "));
            };

            if record.list("duration").is_none() {
               refuse!("{what} goes with a [min, max] duration");
            }

            Ok((place != USUAL_COUNTS).then_some(place.into()))
         }
         FieldForm::Clears => {
            let events = CLEARS_ON.map(|(event, _)| event.to_string());
            let names = names_among(value, &events, what, "events")?;
            let is_usual = names.len() == events.len();
            Ok((!is_usual).then(|| Json::array(names)))
         }
         FieldForm::Bound => match value.as_text() {
            Some(text) if text.trim().is_empty() => Ok(None),
            Some(text) if BOUND_TO.contains(&text) => Ok(Some(text.into())),
            _ => refuse!("{what} is one of {} (or left out)", BOUND_TO.join(", ")),
         },
         FieldForm::Chain => {
            let flags = self.listed_names(NameList::MoveFlags);
            chain(value, &flags, what).map(Some)
         }
      }
   }
}

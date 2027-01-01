//! The parts of a scenario as text to edit: choices, answers, and the cells of its tables.

use super::scenario_checks::{ANSWER_KINDS, TRACES, is_whole};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, python_line, repr_text};
use crate::python_text::{DECIMAL, lines, stripped, whole_number};
use crate::refuse;

/// Parts the choices of one turn, one for each place of the field.
const CHOICE_SEPARATOR: char = '|';

/// Comes before a move's target.
const TARGET_MARK: char = '@';

/// Parts names, stages and flags.
const LIST_SEPARATOR: char = ',';

/// Parts the values a resource has for each move.
const SLOT_SEPARATOR: char = '/';

/// A cell for "nothing", where an empty cell means the key is absent.
const NOTHING: &str = "-";

/// What a stage's cell says.
const STAGE_FORM: &str = "a stage is NAME VALUE (e.g. attack +2)";

/// What a resource's cell says.
const RESOURCE_FORM: &str = "a resource is NAME VALUE or NAME V/V/... (one per move slot)";

/// What a table's cell holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
   /// A whole number.
   Number,
   /// A name, or "-" for nothing.
   Name,
   /// Names.
   Names,
   /// Stages with their values.
   Stages,
   /// Volatile statuses with their counters.
   Counts,
   /// Resources with a value, or one for each move.
   Pools,
}

/// A table's columns: the key and what its cells hold.
pub type Columns = [(&'static str, CellKind)];

/// The columns of the parties.
pub const PARTY_COLUMNS: [(&str, CellKind); 4] = [
   ("side", CellKind::Number),
   ("controller", CellKind::Name),
   ("flags", CellKind::Names),
   ("data", CellKind::Name),
];

/// The columns of a party's members.
pub const MEMBER_COLUMNS: [(&str, CellKind); 8] = [
   ("species", CellKind::Name),
   ("level", CellKind::Number),
   ("item", CellKind::Name),
   ("trait", CellKind::Name),
   ("moves", CellKind::Names),
   ("hp", CellKind::Number),
   ("status", CellKind::Name),
   ("resources", CellKind::Pools),
];

/// The columns of the pokes.
pub const POKE_COLUMNS: [(&str, CellKind); 11] = [
   ("party", CellKind::Number),
   ("member", CellKind::Number),
   ("hp", CellKind::Number),
   ("status", CellKind::Name),
   ("status_counter", CellKind::Number),
   ("status_aux", CellKind::Number),
   ("counters", CellKind::Counts),
   ("item", CellKind::Name),
   ("volatiles", CellKind::Names),
   ("stages", CellKind::Stages),
   ("resources", CellKind::Pools),
];

/// A whole number as a value of a scenario, however large.
fn whole(text: &str) -> Option<Json> {
   let number = whole_number(text, DECIMAL)?;
   Some(i64::try_from(number).map_or_else(|_| Json::BigInteger(number.to_string()), Json::Integer))
}

/// A number written with digits alone.
fn digits(text: &str) -> Option<Json> {
   let is_number = !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
   is_number.then(|| whole(text)).flatten()
}

/// The choices of one turn: "first", "run", "move 2", "move Strike @1", "switch 1".
pub fn choice_text(choice: &Json) -> String {
   match choice {
      Json::Array(choices) => {
         let choices: Vec<String> = choices.iter().map(choice_text).collect();
         choices.join(&format!(" {CHOICE_SEPARATOR} "))
      }
      Json::Text(word) => word.clone(),
      _ => match (choice.get("move"), choice.get("switch")) {
         (Some(named), _) => {
            let target = choice
               .get("target")
               .map(|target| format!(" {TARGET_MARK}{}", plain(target)));
            format!("move {}{}", plain(named), target.unwrap_or_default())
         }
         (None, Some(member)) => format!("switch {}", plain(member)),
         (None, None) => python_line(choice),
      },
   }
}

fn one_choice(text: &str) -> Outcome<Json> {
   let own = stripped(text);

   if matches!(own, "first" | "run") {
      return Ok(own.into());
   }

   let (word, rest) = own.split_once(' ').unwrap_or((own, ""));
   let rest = stripped(rest);

   if word == "switch"
      && let Some(member) = digits(rest)
   {
      return Ok(Json::object([("switch", member)]));
   }

   if word != "move" || rest.is_empty() {
      refuse!(
         "{}: a choice is first, run, move SLOT|NAME [{TARGET_MARK}TARGET] or switch MEMBER",
         repr_text(text)
      );
   }

   let (named, target) = match rest.rsplit_once(TARGET_MARK) {
      Some((named, target)) => (stripped(named), Some(digits(stripped(target)))),
      None => (rest, None),
   };

   if named.is_empty() || target == Some(None) {
      refuse!("{}: move SLOT|NAME [{TARGET_MARK}TARGET]", repr_text(text));
   }

   let mut choice = Json::object([("move", digits(named).unwrap_or_else(|| named.into()))]);

   if let Some(target) = target.flatten() {
      choice.set("target", target);
   }

   Ok(choice)
}

/// Reads the choices of one turn: one, or a list of them for each place of the field.
pub fn parse_choice(text: &str) -> Outcome<Json> {
   let parts: Vec<&str> = text.split(CHOICE_SEPARATOR).collect();

   match parts[..] {
      [only] => one_choice(only),
      _ => {
         let choices: Outcome<Vec<Json>> = parts.into_iter().map(one_choice).collect();
         Ok(Json::Array(choices?))
      }
   }
}

/// The choices of every turn, each on a line of its own.
pub fn choices_text(choices: &[Json]) -> String {
   let turns: Vec<String> = choices.iter().map(choice_text).collect();
   turns.join("\n")
}

/// Reads the choices of every turn; empty lines are none.
pub fn parse_choices(text: &str) -> Outcome<Vec<Json>> {
   let mut choices = Vec::new();

   for (index, line) in lines(text).into_iter().enumerate() {
      if stripped(line).is_empty() {
         continue;
      }

      let choice = parse_choice(line);
      choices
         .push(choice.map_err(|e| StudioError::new(format!("choices line {}: {}", index + 1, e.message())))?);
   }

   Ok(choices)
}

/// The answers to effect logic's questions, each on a line of its own: "learn_move 0".
pub fn answers_text(answers: &[Json]) -> String {
   let line = |answer: &Json| {
      let entries = answer.as_object().filter(|entries| entries.len() == 1);

      match entries.and_then(|entries| entries.iter().next()) {
         Some((kind, value)) => format!("{kind} {}", plain(value)),
         None => python_line(answer),
      }
   };
   answers.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// Reads the answers; empty lines are none.
pub fn parse_answers(text: &str) -> Outcome<Vec<Json>> {
   let mut answers = Vec::new();

   for (index, line) in lines(text).into_iter().enumerate() {
      let line = stripped(line);

      if line.is_empty() {
         continue;
      }

      let (kind, value) = line.split_once(' ').unwrap_or((line, ""));
      let Some(value) = digits(stripped(value)).filter(|_| ANSWER_KINDS.contains(&kind)) else {
         refuse!(
            "answers line {}: {}: KIND N with KIND one of {}",
            index + 1,
            repr_text(line),
            ANSWER_KINDS.join(", ")
         );
      };
      answers.push(Json::object([(kind, value)]));
   }

   Ok(answers)
}

/// Joins the parts of a list's text.
fn listed(parts: impl Iterator<Item = String>) -> String {
   parts.collect::<Vec<_>>().join(&format!("{LIST_SEPARATOR} "))
}

/// The parts of a list's text, without empty ones.
fn parts(text: &str) -> impl Iterator<Item = &str> {
   text
      .split(LIST_SEPARATOR)
      .map(stripped)
      .filter(|part| !part.is_empty())
}

/// Names as text: "Strike, -, Fireball", with "-" for nothing.
pub fn names_text(names: &[Json]) -> String {
   listed(names.iter().map(|name| {
      if name.is_null() {
         NOTHING.to_string()
      } else {
         plain(name)
      }
   }))
}

/// Reads names.
pub fn parse_names(text: &str) -> Vec<Json> {
   parts(text)
      .map(|name| if name == NOTHING { Json::Null } else { name.into() })
      .collect()
}

/// A name and the value after its last space.
fn named_value<'a>(part: &'a str, form: &str) -> Outcome<(&'a str, &'a str)> {
   match part.rsplit_once(' ') {
      Some((name, value)) if !stripped(name).is_empty() => Ok((stripped(name), value)),
      _ => refuse!("{}: {form}", repr_text(part)),
   }
}

/// Reads "NAME VALUE" pairs.
fn parse_stages(text: &str) -> Outcome<Json> {
   let mut stages = Json::object([]);

   for part in parts(text) {
      let (name, value) = named_value(part, STAGE_FORM)?;
      let Some(value) = whole(value) else {
         refuse!("{}: {STAGE_FORM}", repr_text(part));
      };
      stages.set(name, value);
   }

   Ok(stages)
}

/// Reads "NAME VALUE" pairs whose value can be one for each move.
fn parse_pools(text: &str) -> Outcome<Json> {
   let mut pools = Json::object([]);

   for part in parts(text) {
      let (name, value) = named_value(part, RESOURCE_FORM)?;
      let values: Option<Vec<Json>> = value.split(SLOT_SEPARATOR).map(whole).collect();
      let Some(mut values) = values else {
         refuse!("{}: {RESOURCE_FORM}", repr_text(part));
      };
      let value = if value.contains(SLOT_SEPARATOR) {
         Json::Array(values)
      } else {
         values.remove(0)
      };
      pools.set(name, value);
   }

   Ok(pools)
}

fn stage_value_text(value: &Json) -> String {
   let sign = if is_whole(value) && !plain(value).starts_with('-') {
      "+"
   } else {
      ""
   };
   format!("{sign}{}", plain(value))
}

fn pool_value_text(value: &Json) -> String {
   match value {
      Json::Array(values) => {
         let values: Vec<String> = values.iter().map(plain).collect();
         values.join(&SLOT_SEPARATOR.to_string())
      }
      value => plain(value),
   }
}

/// A value as a cell's text; nothing gives "-".
fn cell_text(value: &Json, kind: CellKind) -> String {
   let pairs = |text: fn(&Json) -> String| {
      let entries = value.as_object()?.iter();
      Some(listed(
         entries.map(|(name, value)| format!("{name} {}", text(value))),
      ))
   };
   let shown = match kind {
      _ if value.is_null() => Some(NOTHING.to_string()),
      CellKind::Names => value.as_array().map(|names| names_text(names)),
      CellKind::Stages => pairs(stage_value_text),
      CellKind::Counts => pairs(plain),
      CellKind::Pools => pairs(pool_value_text),
      CellKind::Number | CellKind::Name => None,
   };
   shown.unwrap_or_else(|| plain(value))
}

/// Reads a cell; nothing when it is empty, so its key is absent.
fn cell_value(text: &str, kind: CellKind, column: &str) -> Outcome<Option<Json>> {
   let text = stripped(text);

   if text.is_empty() {
      return Ok(None);
   }

   Ok(Some(match kind {
      CellKind::Number => match whole(text) {
         Some(number) => number,
         None => refuse!("{column}: {} is not a number", repr_text(text)),
      },
      CellKind::Names => Json::Array(parse_names(text)),
      CellKind::Stages | CellKind::Counts => parse_stages(text)?,
      CellKind::Pools => parse_pools(text)?,
      CellKind::Name if text == NOTHING => Json::Null,
      CellKind::Name => text.into(),
   }))
}

/// A party, a member or a poke as the texts of its row.
pub fn cells(row: &Json, columns: &Columns) -> Vec<String> {
   columns
      .iter()
      .map(|(key, kind)| {
         row.get(key)
            .map(|value| cell_text(value, *kind))
            .unwrap_or_default()
      })
      .collect()
}

/// Reads a row: the keys it shows first, then the ones of the former entry the table does not show.
pub fn from_cells(texts: &[String], columns: &Columns, former: Option<&Json>) -> Outcome<Json> {
   let mut entry = Json::object([]);

   for ((key, kind), text) in columns.iter().zip(texts) {
      if let Some(value) = cell_value(text, *kind, key)? {
         entry.set(key, value);
      }
   }

   let former = former.and_then(Json::as_object).into_iter().flatten();

   for (key, value) in former.filter(|(key, _)| !columns.iter().any(|(own, _)| own == key)) {
      entry.set(key, value.clone());
   }

   Ok(entry)
}

/// Reads the traces of a command line: "rng,vm".
pub fn parse_traces(text: &str) -> Outcome<Vec<String>> {
   let names: Vec<String> = parts(text).map(str::to_string).collect();
   check_traces(&names)?;
   Ok(names)
}

/// Checks that traces are known.
pub fn check_traces(names: &[String]) -> Outcome<()> {
   if let Some(name) = names.iter().find(|name| !TRACES.contains(&name.as_str())) {
      refuse!("unknown trace {} ({})", repr_text(name), TRACES.join(", "));
   }

   Ok(())
}

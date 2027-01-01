//! What a bench writes: a record on each line, and the views of them.

use std::fs;

use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, plain, python_line};
use crate::python_text::{lines, plain_line_ends, stripped};
use crate::refuse;

/// The kinds of records, in the order their filters are shown.
pub const RECORD_KINDS: [&str; 10] = [
   LINE, RANDOM, MACHINE, "event", "request", TRAPPED, "note", "stop", ERROR, HEADER,
];

/// A line of the transcript.
pub const LINE: &str = "line";

/// A random number that was drawn.
const RANDOM: &str = "rng";

/// A step of effect logic.
const MACHINE: &str = "vm";

/// The choice of a creature that cannot leave.
const TRAPPED: &str = "trapped";

/// Something the bench refused.
const ERROR: &str = "error";

/// The bench's own first record.
pub const HEADER: &str = "bench";

/// Where in effect logic a record comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TracePosition {
   /// The owner as "KIND:NAME"; empty when it is unknown.
   pub owner: String,
   /// The hook of the program.
   pub hook: String,
   /// The instruction.
   pub instruction: i64,
   /// The source file as the battle lists it; empty for generated code.
   pub file: String,
   /// The line, from 1; 0 when it is unknown.
   pub line: i64,
   /// The column, from 1; 0 when it is unknown.
   pub column: i64,
   /// The condition's template the code comes from.
   pub template: String,
}

/// A row of the list of events.
#[derive(Clone, Debug, PartialEq)]
pub struct EventRow {
   /// The record's place in the output.
   pub index: usize,
   /// Its kind, one of [`RECORD_KINDS`].
   pub kind: String,
   /// The battle's turn.
   pub turn: i64,
   /// What the row shows.
   pub text: String,
   /// For a line of the transcript: the random numbers drawn since the line before.
   pub draws: usize,
}

/// What a run of a bench wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchRun {
   /// The generator the bench was built with.
   pub generator: String,
   /// The program's exit status; 0 when the scenario ran.
   pub status: i32,
   /// Every record.
   pub records: Vec<Json>,
   /// What the program wrote as errors.
   pub errors_text: String,
}

/// What a record says under a key, as Python shows it.
fn part(record: &Json, key: &str) -> String {
   record.get(key).map_or("None".to_string(), plain)
}

fn part_or(record: &Json, key: &str, missing: &str) -> String {
   record.get(key).map_or(missing.to_string(), plain)
}

fn place_and_message(record: &Json) -> String {
   let message = part(record, "message");

   match record.get("where").filter(|place| place.is_true()) {
      Some(place) => format!("{}: {message}", plain(place)),
      None => message,
   }
}

/// Where a record comes from; nothing when no effect logic ran.
pub fn trace_position(record: &Json) -> Option<TracePosition> {
   let owner = plain(record.get("owner")?);
   let instruction = record.integer("pc")?;
   let owner = match owner.split_once(' ') {
      Some((kind, name)) if !name.is_empty() => format!("{kind}:{name}"),
      _ => String::new(),
   };
   Some(TracePosition {
      owner,
      hook: part_or(record, "hook", ""),
      instruction,
      file: part_or(record, "file", ""),
      line: record.integer("line").unwrap_or_default(),
      column: record.integer("column").unwrap_or_default(),
      template: part_or(record, "template", ""),
   })
}

/// Where a record comes from, as text.
fn position_text(record: &Json) -> Option<String> {
   let position = trace_position(record)?;
   let source = if !position.file.is_empty() {
      format!(" ({}:{}:{})", position.file, position.line, position.column)
   } else if record.get("generated").is_some_and(Json::is_true) {
      " (generated)".to_string()
   } else {
      String::new()
   };
   Some(format!(
      "{} {} pc {}{source}",
      part(record, "owner"),
      position.hook,
      position.instruction
   ))
}

/// A record as one line of text.
pub fn record_text(record: &Json) -> String {
   let part = |key: &str| part(record, key);

   match record.text("t").unwrap_or_default() {
      LINE => part_or(record, "text", ""),
      RANDOM => {
         let by = position_text(record).map(|place| format!(" by {place}"));
         format!(
            "draw #{}: {} [{}]{}",
            part("n"),
            part("value"),
            part_or(record, "phase", ""),
            by.unwrap_or_default()
         )
      }
      MACHINE => {
         let given = |key: &str, before: &str| {
            let value = record.get(key).map(|value| format!("{before}{}", plain(value)));
            value.unwrap_or_default()
         };
         format!(
            "{}{}{}: {}",
            part_or(record, "op", "?"),
            given("value", " = "),
            given("sub", " in "),
            position_text(record).unwrap_or_default()
         )
      }
      "event" => format!(
         "{} battler {} target {} extra {} a {} b {}",
         part("kind"),
         part("battler"),
         part("target"),
         part("extra"),
         part("a"),
         part("b")
      ),
      "request" => {
         let is_scripted = record.get("scripted").is_some_and(Json::is_true);
         format!(
            "request {} of battler {}: answer {} ({})",
            part("kind"),
            part("battler"),
            part("answer"),
            if is_scripted { "scripted" } else { "default" }
         )
      }
      TRAPPED => format!(
         "trapped: battler {} on turn {} (try_switch hooks keep it from switching out or running)",
         part("battler"),
         part("turn")
      ),
      "note" => format!("note: {}", part("message")),
      "stop" => format!(
         "stop: {} after {} steps, turn {}, outcome {}, {} draws",
         part("reason"),
         part("steps"),
         part("turn"),
         part("outcome"),
         part("draws")
      ),
      ERROR => format!("error: {}", place_and_message(record)),
      HEADER => format!(
         "bench of {}, generator {}: {}",
         part("manifest"),
         part("rng"),
         part("scenario")
      ),
      _ => python_line(record),
   }
}

impl BenchRun {
   /// Reads what a bench wrote.
   pub fn from_output(output: &str, status: i32, errors_text: String, generator: &str) -> Outcome<Self> {
      let mut records = Vec::new();

      for (index, line) in lines(output).into_iter().enumerate() {
         if stripped(line).is_empty() {
            continue;
         }

         let number = index + 1;
         let record = json::parse(line)
            .map_err(|e| StudioError::new(format!("bench output line {number}: {}", e.message())))?;

         if !record.has("t") {
            refuse!("bench output line {number}: not a record");
         }

         records.push(record);
      }

      Ok(Self {
         generator: generator.to_string(),
         status,
         records,
         errors_text,
      })
   }

   /// The records of a kind.
   pub fn of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Json> {
      self
         .records
         .iter()
         .filter(move |record| record.text("t") == Some(kind))
   }

   /// The lines of the battle, as expected transcripts have them.
   pub fn transcript(&self) -> String {
      self
         .of(LINE)
         .map(|record| format!("{}\n", part(record, "text")))
         .collect()
   }

   /// What the bench refused.
   fn refused(&self) -> Vec<String> {
      self.of(ERROR).map(place_and_message).collect()
   }

   /// What the bench refused, or what it wrote as errors when it failed without a word.
   pub fn errors(&self) -> Vec<String> {
      let refused = self.refused();
      let written = stripped(&self.errors_text);

      if self.status != 0 && refused.is_empty() && !written.is_empty() {
         return vec![written.to_string()];
      }

      refused
   }

   /// Whether the scenario ran.
   pub fn is_fine(&self) -> bool {
      self.status == 0 && self.of(ERROR).next().is_none()
   }

   /// The records of some kinds as rows.
   pub fn events(&self, is_shown: impl Fn(&str) -> bool) -> Vec<EventRow> {
      let mut rows = Vec::new();
      let (mut turn, mut draws) = (0, 0);

      for (index, record) in self.records.iter().enumerate() {
         let kind = part(record, "t");
         turn = record.integer("turn").unwrap_or(turn);

         if kind == RANDOM {
            draws += 1;
         }

         let since = if kind == LINE {
            std::mem::take(&mut draws)
         } else {
            0
         };

         if is_shown(&kind) {
            rows.push(EventRow {
               index,
               turn,
               text: record_text(record),
               draws: since,
               kind,
            });
         }
      }

      rows
   }

   /// Where each step of effect logic comes from.
   pub fn trace_positions(&self) -> Vec<TracePosition> {
      self.of(MACHINE).filter_map(trace_position).collect()
   }

   /// Compares the run with the transcript its saved scenario expects. Gives the first line that differs.
   pub fn expectation_problems(&self, path: &std::path::Path) -> Outcome<Vec<String>> {
      let shown = path.display();
      let scenario = super::runner::load_scenario(path)?;
      let Some(expected) = scenario.text("expect") else {
         refuse!("{shown}: no \"expect\" transcript");
      };
      let file = path.with_file_name("").join(expected);
      let wanted = fs::read_to_string(&file).map_err(|e| StudioError::new(system_message(&e, &file)))?;

      if !self.is_fine() {
         let refused = self.refused();
         let why = if refused.is_empty() {
            stripped(&self.errors_text).to_string()
         } else {
            refused.join("; ")
         };
         return Ok(vec![format!(
            "{shown}: the bench failed ({}): {why}",
            self.status
         )]);
      }

      let name = file.file_name().unwrap_or_default().to_string_lossy();
      Ok(
         transcript_problem(&plain_line_ends(&wanted), &self.transcript(), &name)
            .into_iter()
            .collect(),
      )
   }
}

/// The first line where a transcript differs from the expected one; nothing when they are the same.
pub fn transcript_problem(wanted: &str, found: &str, name: &str) -> Option<String> {
   /// What stands for a line after the last one.
   const AFTER_END: &str = "<end>";

   if wanted == found {
      return None;
   }

   let (wanted, found) = (lines(wanted), lines(found));
   let line = |lines: &[&str], index: usize| lines.get(index).copied().unwrap_or(AFTER_END).to_string();
   let different =
      (0..wanted.len().max(found.len())).find(|&index| line(&wanted, index) != line(&found, index));
   Some(match different {
      Some(index) => format!(
         "{name}:{}\n  expected: {}\n  bench:    {}",
         index + 1,
         line(&wanted, index),
         line(&found, index)
      ),
      None => format!("{name}: differs only in line endings"),
   })
}

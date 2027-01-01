//! The parts of the record's panel under its roles: what transfers give a stat another game lacks, and what a record
//! of some values becomes.

use std::path::Path;

use crate::battle::structure::record_preview::{DerivedRow, TransferPreview, value_text};
use crate::battle::{BattleProject, Kind};
use crate::error::Outcome;
use crate::json::plain;
use crate::json::repr_text;
use crate::python_text::{BY_PREFIX, whole_number};
use crate::refuse;
use crate::studio::battle::{Desk, NONE_TEXT, choice_of, chosen, column, row};
use crate::studio::form::{CellForm, Element, Input, Row, Tone};
use crate::studio::page::{Answer, Ask, AskKind};

/// The table of what transfers give.
pub const DEFAULTS: &str = "defaults";

const DEFAULTS_TITLE: &str = "Transfer defaults (a stat the sending game lacks)";
const DEFAULTS_NOTE: &str = "Grey: the engine's 0. Type a value; empty a cell to drop it.";

/// The column that sets every role at once; the ones after it are a role each.
const ALL_COLUMN: usize = 1;

/// The column of a preview's typed values.
const VALUE_COLUMN: usize = 1;

/// What a role's value is before one is typed.
const NO_VALUE: &str = "0";

/// What the computed roles of a preview mean.
const DERIVED_MESSAGE: &str = "record_value(): what the engine reads (unstored and not-held roles are computed on \
                               read); rederive(): what it writes into a stored derived role.";

/// The table of what a transfer gives each stat another game lacks.
pub fn defaults_form(project: &BattleProject) -> Element {
   let defaults = project.transfer_defaults();
   let mut columns = vec![
      ("Stat".to_string(), CellForm::Text),
      ("All".to_string(), CellForm::Edit),
   ];
   columns.extend(
      project
         .per_stat_roles_held()
         .into_iter()
         .map(|role| (role, CellForm::Edit)),
   );
   let rows = defaults.iter().map(|default| {
      let first = default
         .values
         .first()
         .filter(|_| default.is_given && default.is_uniform);
      let mut cells = vec![
         default.stat.clone(),
         first.map_or(String::new(), |(_, value)| plain(value)),
      ];
      cells.extend(default.values.iter().map(|(_, value)| plain(value)));
      let tone = if default.is_given {
         Tone::Plain
      } else {
         Tone::Faint
      };
      Row::new(&default.stat, cells).toned(tone)
   });
   column(
      "defaults.page",
      vec![
         Element::text("defaults.title", DEFAULTS_TITLE),
         Element::note("defaults.note", DEFAULTS_NOTE),
         Element::table(DEFAULTS, "", columns, rows.collect()).growing(),
      ],
   )
}

/// A value was typed into the table of [`defaults_form`].
pub fn change_default(desk: &mut Desk, stat: &str, column: usize, text: &str) {
   let text = text.trim();
   let is_number = text.chars().all(|c| c.is_ascii_digit());
   let value = text.parse::<i64>().ok();

   if !text.is_empty() && (!is_number || value.is_none()) {
      desk.say("Transfer defaults are whole numbers.");
      desk.touch();
      return;
   }

   let roles = desk.project.per_stat_roles_held();
   let role = column.checked_sub(ALL_COLUMN + 1).and_then(|at| roles.get(at));

   if column == ALL_COLUMN || role.is_some() {
      let value = value.map(Into::into);
      desk.edit("Transfer default", |project| {
         project.set_transfer_default(stat, value.as_ref(), role.map(String::as_str))
      });
   }
}

/// The species and the values of a record to look at.
#[derive(Default)]
struct RecordInputs {
   species: String,
   values: Vec<(String, String)>,
   more: String,
}

impl RecordInputs {
   /// Follows the roles computed ones read and the species; what was typed stays.
   fn refresh(&mut self, project: &BattleProject) {
      let species = project.names(Kind::Species);

      if self.species != NONE_TEXT && !species.contains(&self.species) {
         self.species = species.first().map_or(NONE_TEXT, String::as_str).to_string();
      }

      let typed = std::mem::take(&mut self.values);
      let value = |role: String| {
         let known = typed.iter().find(|(own, _)| *own == role);
         let text = known.map_or(NO_VALUE.to_string(), |(_, text)| text.clone());
         (role, text)
      };
      self.values = project.preview_roles().into_iter().map(value).collect();
   }

   fn form(&self, project: &BattleProject, prefix: &str) -> Vec<Element> {
      let species = std::iter::once(NONE_TEXT.to_string()).chain(project.names(Kind::Species));
      let rows = self
         .values
         .iter()
         .map(|(role, text)| Row::new(role, [role, text]));
      let columns = [("Role", CellForm::Text), ("Value", CellForm::Edit)];
      vec![
         choice_of(&format!("{prefix}species"), "Species", &self.species, species),
         Element::table(format!("{prefix}values"), "", columns, rows.collect()).growing(),
         Element::line(format!("{prefix}more"), "More roles", &self.more)
            .with_hint("ROLE=V ... (roles no expression reads)"),
      ]
   }

   fn input(&mut self, part: &str, input: &Input) {
      match (part, input) {
         ("species", Input::Value(text)) => self.species = text.clone(),
         ("more", Input::Value(text)) => self.more = text.clone(),
         ("values", Input::EditCell(role, VALUE_COLUMN, text)) => {
            if let Some((_, value)) = self.values.iter_mut().find(|(own, _)| own == role) {
               *value = text.clone();
            }
         }
         _ => {}
      }
   }

   fn species(&self) -> Option<&str> {
      chosen(&self.species)
   }

   fn numbers(&self) -> Outcome<Vec<(String, i64)>> {
      let number = |text: &str| whole_number(text, BY_PREFIX).and_then(|value| i64::try_from(value).ok());
      let mut found: Vec<(String, i64)> = Vec::new();

      for (role, text) in &self.values {
         let text = if text.is_empty() { NO_VALUE } else { text };
         let Some(value) = number(text) else {
            refuse!(
               "{role}: a whole number (decimal or 0x...), got {}",
               repr_text(text)
            );
         };
         found.push((role.clone(), value));
      }

      for pair in self.more.split_whitespace() {
         let given = pair
            .split_once('=')
            .and_then(|(role, text)| Some((role, number(text)?)));
         let Some((role, value)) = given else {
            refuse!("more roles look like seed=12345, got {}", repr_text(pair));
         };

         match found.iter_mut().find(|(own, _)| own == role) {
            Some((_, own)) => *own = value,
            None => found.push((role.to_string(), value)),
         }
      }

      Ok(found)
   }
}

/// A record's computed roles.
#[derive(Default)]
pub struct DerivedBox {
   inputs: RecordInputs,
   /// What the last run gave; later changes of the battle run it again.
   found: Option<Result<Vec<DerivedRow>, String>>,
}

/// Start of the names of the elements of a [`DerivedBox`].
pub const DERIVED: &str = "derived.";

impl DerivedBox {
   /// Follows the battle.
   pub fn refresh(&mut self, project: &BattleProject) {
      self.inputs.refresh(project);

      if self.found.is_some() {
         self.run(project);
      }
   }

   fn run(&mut self, project: &BattleProject) {
      let rows = self
         .inputs
         .numbers()
         .and_then(|values| project.derived_rows(self.inputs.species(), &values));
      self.found = Some(rows.map_err(|problem| problem.to_string()));
   }

   /// Its elements.
   pub fn form(&self, project: &BattleProject) -> Element {
      let columns = ["#", "Role", "Read as", "record_value()", "rederive() writes"];
      let rows = self.found.iter().flatten().flatten().map(|row| {
         let written = row.rederived.as_ref().map_or(String::new(), value_text);
         let cells = [
            row.index.to_string(),
            row.role.clone(),
            row.state.word().to_string(),
            value_text(&row.value),
            written,
         ];
         Row::new(row.index.to_string(), cells)
      });
      let results = Element::table(
         "derived.results",
         "",
         columns.map(|title| (title, CellForm::Text)),
         rows.collect(),
      );
      let message = match &self.found {
         None => Element::text("derived.message", ""),
         Some(Ok(_)) => Element::text("derived.message", DERIVED_MESSAGE),
         Some(Err(problem)) => Element::problem("derived.message", problem),
      };
      let mut left = self.inputs.form(project, DERIVED);
      left.push(Element::button(
         "derived.run",
         "Run",
         "Every derived role of this record, as the engine reads it",
      ));
      row(
         "derived.page",
         vec![
            column("derived.inputs", left).growing(),
            column("derived.found", vec![results.growing(), message]).growing(),
         ],
      )
   }

   /// Takes what the user did with one of its elements; `part` is the end of its name.
   pub fn input(&mut self, project: &BattleProject, part: &str, input: &Input) {
      if part == "run" {
         self.run(project);
      } else {
         self.inputs.input(part, input);
      }
   }
}

/// A record another game sends.
#[derive(Default)]
pub struct ImportBox {
   inputs: RecordInputs,
   sender: String,
   found: Option<Result<TransferPreview, String>>,
}

/// Start of the names of the elements of an [`ImportBox`].
pub const IMPORT: &str = "import.";

/// The question for the sender's battle.
pub const ASK_SENDER: &str = "import.browse";

impl ImportBox {
   /// Follows the battle.
   pub fn refresh(&mut self, project: &BattleProject) {
      self.inputs.refresh(project);
   }

   fn run(&mut self, project: &BattleProject) {
      let sender = Some(self.sender.trim()).filter(|sender| !sender.is_empty());
      let preview = self
         .inputs
         .numbers()
         .and_then(|values| project.transfer_preview(self.inputs.species(), &values, sender.map(Path::new)));
      self.found = Some(preview.map_err(|problem| problem.to_string()));
   }

   /// Its elements.
   pub fn form(&self, project: &BattleProject) -> Element {
      let found = self.found.as_ref().and_then(|found| found.as_ref().ok());
      let values = found.and_then(|found| found.record.as_object());
      let rows = values.into_iter().flatten().map(|(role, value)| {
         let from = match found {
            Some(found) if found.rederived.contains(role) => "re-derived",
            Some(found) if found.received.contains(role) => "the record",
            _ => "receiver default",
         };
         Row::new(role, [role.clone(), value_text(value), from.to_string()])
      });
      let results = Element::table(
         "import.results",
         "",
         ["Role", "Value", "From"].map(|title| (title, CellForm::Text)),
         rows.collect(),
      );
      let message = match &self.found {
         None => Element::text("import.message", ""),
         Some(Ok(found)) => {
            let lines = found.lines();
            Element::text("import.message", lines[..2].join("; "))
         }
         Some(Err(problem)) => Element::problem("import.message", problem),
      };
      let sender = row(
         "import.from",
         vec![
            Element::line("import.sender", "Sent by", &self.sender)
               .with_hint("this battle data (its own record, canonical form)")
               .growing(),
            Element::button(ASK_SENDER, "Browse...", "Another game's battle.json"),
         ],
      );
      let mut left = vec![sender];
      left.extend(self.inputs.form(project, IMPORT));
      left.push(Element::button(
         "import.run",
         "Import",
         "Export the record from the sender, import it here",
      ));
      row(
         "import.page",
         vec![
            column("import.inputs", left).growing(),
            column("import.found", vec![results.growing(), message]).growing(),
         ],
      )
   }

   /// Takes what the user did with one of its elements; `part` is the end of its name.
   pub fn input(&mut self, desk: &mut Desk, part: &str, input: &Input) {
      match (part, input) {
         ("run", _) => self.run(&desk.project),
         ("sender", Input::Value(text)) => self.sender = text.clone(),
         ("browse", _) => {
            let ask = Ask::path(ASK_SENDER, AskKind::OpenFile, "Sending battle data", &["*.json"]);
            desk.ask(ask.starting(&self.sender));
         }
         _ => self.inputs.input(part, input),
      }
   }

   /// Takes the answer to [`ASK_SENDER`].
   pub fn answer(&mut self, answer: &Answer) {
      if let Some(path) = answer.value("path") {
         self.sender = path.to_string();
      }
   }
}

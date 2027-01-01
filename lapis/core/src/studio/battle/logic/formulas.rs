//! The panel of the ruleset's formulas: their expressions and ranges, what the engine's analysis finds, and a place to
//! try them.

use std::rc::Rc;

use super::expression_code::{Draft, complete_word, expression_line, expression_marks};
use crate::battle::formulas::{FormulaChange, FormulaRow, InputValues, formula_entry, set_formula};
use crate::json::{Json, plain};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, row};
use crate::studio::form::{CellForm, Element, Input, Row, Tone};
use crate::studio::page::Completion;

const NOTE: &str = "Formulas are integer expressions (see the engine's ruleset_compiler.py). The engine refuses any \
                    formula that could overflow or divide by zero.";

const LABEL: &str = "Formula";

const TABLE: &str = "table";
const EXPRESSION: &str = "expression";
const SLOT: &str = "slot";
const EVALUATE: &str = "evaluate";

/// Starts the name of an input's number.
const INPUT: &str = "input:";

const EXPRESSION_COLUMN: usize = 1;
const LOWEST_COLUMN: usize = 2;
const HIGHEST_COLUMN: usize = 3;

/// What the analysis column says of the formula the ruleset's error is about.
const ERROR_TEXT: &str = "error (see tool tip)";

/// The values of an input without a range of its own.
const ANY_INPUT: (i64, i64) = (0, 9999);

/// What an input starts with, as far as its range allows.
const FIRST_INPUT: i64 = 50;

/// A number to try a formula with.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Trial {
   name: String,
   range: (i64, i64),
   value: i64,
}

/// The panel.
pub struct RulesPanel {
   desk: Desk,
   chosen: Option<String>,
   draft: Draft,
   /// The formula that is tried.
   slot: String,
   trials: Vec<Trial>,
   result: String,
   /// What the ruleset alone compiles to, and the document's revision then.
   report: Result<Vec<FormulaRow>, String>,
   seen: Option<u64>,
}

/// The formula a message of the ruleset compiler is about.
fn named_in<'a>(problem: &str, names: &'a [String]) -> Option<&'a String> {
   let mut names: Vec<&String> = names.iter().collect();
   names.sort_by_key(|name| std::cmp::Reverse(name.chars().count()));
   names.into_iter().find(|name| {
      let places = [format!(": {name}:"), format!("formulas.{name}")];
      places.iter().any(|place| problem.contains(place))
   })
}

fn bounds_of(range: Option<&Json>) -> (i64, i64) {
   let bound = |at: usize| range?.as_array()?.get(at)?.as_integer();
   bound(0).zip(bound(1)).unwrap_or(ANY_INPUT)
}

impl RulesPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Ruleset),
         chosen: None,
         draft: Draft::default(),
         slot: String::new(),
         trials: Vec::new(),
         result: String::new(),
         report: Ok(Vec::new()),
         seen: None,
      }
   }

   fn stored(&self, name: &str) -> String {
      let entry = formula_entry(&self.desk.project.ruleset().data(), name).unwrap_or_default();
      entry.get("expr").map_or(String::new(), plain)
   }

   fn rows(&self, names: &[String]) -> Vec<Row> {
      let ruleset = self.desk.project.ruleset().data();
      let wrong = self
         .report
         .as_ref()
         .err()
         .and_then(|problem| named_in(problem, names));
      let rows = names.iter().map(|name| {
         let entry = formula_entry(&ruleset, name).unwrap_or_default();
         let bound = |at: usize| {
            entry
               .entries("range")
               .get(at)
               .map_or_else(|| "0".to_string(), plain)
         };
         let analysed = self
            .report
            .as_ref()
            .ok()
            .and_then(|rows| rows.iter().find(|row| row.name == *name));
         let analysed = analysed.map_or(String::new(), |row| {
            let clamps = if row.clamp_active { " clamps" } else { "" };
            format!("[{}, {}]{clamps}", row.bounds.0, row.bounds.1)
         });
         let expression = entry.get("expr").map_or(String::new(), plain);
         let is_wrong = wrong == Some(name);
         let analysed = if is_wrong {
            ERROR_TEXT.to_string()
         } else {
            analysed
         };
         let marks = expression_marks(
            &expression,
            Some(&self.desk.project.formula_expression_names(name)),
         );
         let line = Row::new(name, [name.clone(), expression, bound(0), bound(1), analysed])
            .with_cell_marks(EXPRESSION_COLUMN, marks);

         match &self.report {
            Err(problem) if is_wrong => line.toned(Tone::Problem).with_tip(problem),
            _ => line,
         }
      });
      rows.collect()
   }

   fn change(&mut self, name: &str, change: &FormulaChange) {
      self.desk.edit(LABEL, |project| {
         project
            .ruleset()
            .edit(LABEL, |ruleset| set_formula(ruleset, name, change))
      });
   }

   fn cell_edited(&mut self, name: &str, column: usize, text: &str) {
      let text = text.trim();
      let number = text.parse::<i64>().ok();
      let change = match (column, number) {
         (EXPRESSION_COLUMN, _) => FormulaChange {
            expression: Some(text.to_string()),
            ..FormulaChange::default()
         },
         (LOWEST_COLUMN, Some(_)) => FormulaChange {
            lowest: number,
            ..FormulaChange::default()
         },
         (HIGHEST_COLUMN, Some(_)) => FormulaChange {
            highest: number,
            ..FormulaChange::default()
         },
         (LOWEST_COLUMN | HIGHEST_COLUMN, None) => {
            self.desk.say("Ranges are whole numbers.");
            return;
         }
         _ => return,
      };
      self.change(name, &change);
   }

   /// Keeps an expression that is right; another one stays as it is typed until it is.
   fn expression_typed(&mut self, text: &str) {
      let Some(name) = self.chosen.clone() else {
         return;
      };
      self.draft = Draft::new(&name, text);
      let text = text.trim();
      let names = self.desk.project.formula_expression_names(&name);

      if text != self.stored(&name) && names.problem(text).is_none() {
         self.change(
            &name,
            &FormulaChange {
               expression: Some(text.to_string()),
               ..FormulaChange::default()
            },
         );
      }
   }

   /// The chosen formula's expression as code.
   fn editor(&self, name: &str) -> Vec<Element> {
      let names = self.desk.project.formula_expression_names(name);
      let stored = self.stored(name);
      let is_wrong = |text: &str| names.problem(text).is_some();
      let text = self.draft.shown(name, &stored, is_wrong);
      let mut elements = vec![expression_line(EXPRESSION, name, text, Some(&names))];

      if let Some(problem) = names.problem(text.trim()) {
         elements.push(Element::problem("expression_problem", problem));
      }

      elements
   }

   /// The numbers to try the formula with; those there already keep their values.
   fn fit_trials(&mut self) {
      let inputs = self.desk.project.formula_inputs(&self.slot).into_iter();
      let trial = |(name, range): (String, Option<Json>)| {
         let range = bounds_of(range.as_ref());
         Trial {
            name,
            range,
            value: FIRST_INPUT.min(range.1).max(range.0),
         }
      };
      let trials: Vec<Trial> = inputs.map(trial).collect();
      let is_same = trials.len() == self.trials.len()
         && trials
            .iter()
            .zip(&self.trials)
            .all(|(new, old)| (&new.name, new.range) == (&old.name, old.range));

      if !is_same {
         self.trials = trials;
         self.result.clear();
      }
   }

   fn evaluate(&mut self) {
      let values: InputValues = self
         .trials
         .iter()
         .map(|trial| (trial.name.clone(), trial.value))
         .collect();
      self.result = match self.desk.project.formula(&self.slot, &values) {
         Ok(value) => format!("= {value}"),
         Err(problem) => problem.to_string(),
      };
   }
}

impl Panel for RulesPanel {
   fn id(&self) -> &'static str {
      "rules"
   }

   fn title(&self) -> String {
      "Formulas".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let revision = self.desk.project.ruleset().revision();

      if self.seen != Some(revision) {
         self.seen = Some(revision);
         self.report = self
            .desk
            .project
            .formula_report()
            .map_err(|problem| problem.to_string());
         self.result.clear();
      }

      let names = self.desk.project.formula_names();
      let is_there = |name: &String| names.contains(name);

      if !self.chosen.as_ref().is_some_and(is_there) {
         self.chosen = names.first().cloned();
      }

      if !is_there(&self.slot) {
         self.slot = names.first().cloned().unwrap_or_default();
      }

      self.fit_trials();
   }

   fn form(&self) -> Element {
      let names = self.desk.project.formula_names();
      let columns = [
         ("Formula", CellForm::Text),
         ("Expression", CellForm::Edit),
         ("Lowest", CellForm::Edit),
         ("Highest", CellForm::Edit),
         ("Analysed range", CellForm::Text),
      ];
      let chosen = self.chosen.as_deref();
      let mut elements = vec![
         Element::note("note", NOTE),
         Element::table(TABLE, chosen.unwrap_or_default(), columns, self.rows(&names)).growing(),
      ];
      elements.extend(chosen.map(|name| self.editor(name)).into_iter().flatten());

      let mut trial = vec![choice_of(SLOT, "Try", &self.slot, &names)];
      trial.extend(self.trials.iter().map(|own| {
         let (lowest, highest) = own.range;
         Element::number(
            format!("{INPUT}{}", own.name),
            &own.name,
            own.value,
            lowest,
            highest,
         )
      }));
      trial.push(Element::button(EVALUATE, "Evaluate", ""));
      trial.push(Element::text("result", &self.result));
      elements.push(row("trial", trial));
      elements.push(match &self.report {
         Err(problem) => Element::problem("errors", format!("Ruleset: {problem}")),
         Ok(_) => self.desk.errors(),
      });
      column("rules", elements).growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      match (id, &input) {
         (TABLE, Input::Value(name)) => self.chosen = Some(name.clone()).filter(|name| !name.is_empty()),
         (TABLE, Input::EditCell(name, column, text)) => self.cell_edited(name, *column, text),
         (EXPRESSION, Input::Value(text)) => self.expression_typed(text),
         (SLOT, Input::Value(name)) => {
            self.slot = name.clone();
            self.result.clear();
         }
         (EVALUATE, _) => self.evaluate(),
         _ => {
            let name = id.strip_prefix(INPUT);
            let trial = self
               .trials
               .iter_mut()
               .find(|trial| Some(trial.name.as_str()) == name);

            if let Some((trial, value)) = trial.zip(input.number()) {
               trial.value = value.clamp(trial.range.0, trial.range.1);
            }
         }
      }
   }

   fn choose(&mut self, what: &str) -> bool {
      let is_there = self.desk.project.formula_names().iter().any(|name| name == what);

      if is_there {
         self.chosen = Some(what.to_string());
      }

      is_there
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      match &self.chosen {
         Some(name) if id == EXPRESSION => {
            let names = self.desk.project.formula_expression_names(name);
            complete_word(&names.completion_words(), text, cursor)
         }
         _ => Completion::default(),
      }
   }
}

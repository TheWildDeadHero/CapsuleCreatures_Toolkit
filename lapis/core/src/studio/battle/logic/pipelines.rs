//! The panel of the ruleset's pipelines, step by step with what the engine's analysis finds, its modifier points, and
//! the damage calculator.

use std::rc::Rc;

use super::calculator::Calculator;
use super::expression_code::{Draft, complete_word, expression_line};
use super::points_view::PointsView;
use crate::battle::expressions::ExpressionNames;
use crate::battle::pipelines::{
   PipelineReport, STEP_KINDS, add_step, default_note, is_engine_default, is_optional, make_step, move_step,
   pipeline_contract, pipeline_names, pipeline_outputs, range_bound, remove_step, reset_pipeline, set_step,
   shown_steps, step_kind, step_text,
};
use crate::battle::points::point_names;
use crate::compilers::ruleset::StepKind;
use crate::json::{Json, plain};
use crate::studio::battle::{BattleSession, Desk, Manifest, Panel, choice_of, column, place_beside, row};
use crate::studio::form::{Element, Input, Kind, Row, Tone};
use crate::studio::page::{Answer, Completion};

const PIPELINE: &str = "pipeline";
const RESET: &str = "reset";
const STEPS: &str = "steps";
const REMOVE: &str = "step.remove";
const UP: &str = "step.up";
const DOWN: &str = "step.down";
const VARIABLE: &str = "step.variable";
const EXPRESSION: &str = "step.expression";
const POINT: &str = "step.point";
const LOWEST: &str = "step.lowest";
const HIGHEST: &str = "step.highest";
const TABS: &str = "tabs";

/// Starts the names of the buttons that add a step.
const ADD: &str = "step.add.";

/// The pages beside the steps.
const CALCULATOR_TAB: &str = "calculator_tab";
const POINTS_TAB: &str = "points_tab";

/// The variable and the expression of a new step when none is chosen.
const NEW_VARIABLE: &str = "v";
const NEW_EXPRESSION: &str = "0";

/// The variable of a new draw, and its span: one value, so it always gives 0.
const NEW_ROLL: &str = "roll";
const NEW_SPAN: &str = "1";

/// Width the steps start with, in pixels.
const STEPS_WIDTH: i32 = 460;

/// What the chosen pipeline is, kept until the battle changes.
#[derive(Default)]
struct Shown {
   steps: Vec<Json>,
   report: Option<PipelineReport>,
   is_default: bool,
   /// The battle's state and the pipeline this is of.
   seen: (Vec<u64>, String),
}

/// The panel.
pub struct PipelinesPointsPanel {
   desk: Desk,
   pipeline: String,
   chosen: Option<usize>,
   shown: Shown,
   draft: Draft,
   /// The ends of the chosen step's range while only one of them is given.
   half_range: Option<(usize, String, String)>,
   tab: String,
   points: PointsView,
   calculator: Calculator,
}

/// The key of a step's variable.
fn variable_key(kind: StepKind) -> &'static str {
   match kind {
      StepKind::Let => "let",
      StepKind::Point => "on",
      StepKind::Roll => "roll",
   }
}

/// The key of a step's expression; a point has none.
fn expression_key(kind: StepKind) -> Option<&'static str> {
   match kind {
      StepKind::Let => Some("expr"),
      StepKind::Roll => Some("span"),
      StepKind::Point => None,
   }
}

fn kind_of(step: &Json) -> Option<StepKind> {
   step.as_object().and_then(|_| step_kind(step).ok())
}

fn text_of(step: &Json, key: &str) -> String {
   step.get(key).map_or(String::new(), plain)
}

/// A step's range as its two texts; empty without one.
fn range_texts(step: &Json) -> (String, String) {
   match step.entries("range") {
      [lowest, highest] => (plain(lowest), plain(highest)),
      _ => (String::new(), String::new()),
   }
}

impl PipelinesPointsPanel {
   /// The panel for battle data.
   pub fn new(session: &Rc<BattleSession>) -> Self {
      Self {
         desk: Desk::of(session, Manifest::Ruleset),
         pipeline: pipeline_names().next().unwrap_or_default().to_string(),
         chosen: None,
         shown: Shown::default(),
         draft: Draft::default(),
         half_range: None,
         tab: CALCULATOR_TAB.to_string(),
         points: PointsView::default(),
         calculator: Calculator::default(),
      }
   }

   fn step(&self) -> Option<(usize, &Json)> {
      let at = self.chosen?;
      Some((at, self.shown.steps.get(at)?))
   }

   /// What the analysis says of a step; nothing when it is not of these steps.
   fn finding(&self, at: usize) -> Option<&crate::battle::pipelines::StepRow> {
      let report = self.shown.report.as_ref()?;
      let is_of_these = report.steps.len() == self.shown.steps.len();
      report.steps.get(at).filter(|_| is_of_these)
   }

   fn names_at(&self, at: usize) -> ExpressionNames {
      let names = self
         .desk
         .project
         .pipeline_expression_names(&self.pipeline, Some(at));
      names.unwrap_or_default()
   }

   /// Names an expression for its draft.
   fn place(&self, at: usize) -> String {
      format!("{}/{at}", self.pipeline)
   }

   // -- edits --------------------------------------------------------------------------------------------------------

   fn change<T>(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut Json, &str) -> crate::error::Outcome<T>,
   ) -> Option<T> {
      let pipeline = self.pipeline.clone();
      self.desk.edit(label, |project| {
         project
            .ruleset()
            .edit(label, |ruleset| change(ruleset, &pipeline))
      })
   }

   fn add(&mut self, kind: StepKind) {
      let chosen = self.step().map(|(_, step)| step);
      let variable = chosen.and_then(|step| {
         let keys: &[&str] = if step.has("point") {
            &["on"]
         } else {
            &["let", "roll"]
         };
         keys
            .iter()
            .find_map(|key| step.get(key))
            .map(plain)
            .filter(|text| !text.is_empty())
      });
      let first_point = point_names(&self.desk.project.ruleset().data())
         .into_iter()
         .next();
      let step = match (kind, first_point) {
         (StepKind::Let, _) => {
            let name = variable.as_deref();
            make_step(
               kind,
               name.unwrap_or(NEW_VARIABLE),
               name.unwrap_or(NEW_EXPRESSION),
               None,
            )
         }
         (StepKind::Point, Some(point)) => {
            make_step(kind, variable.as_deref().unwrap_or(NEW_VARIABLE), &point, None)
         }
         (StepKind::Point, None) => {
            self.desk.say("The ruleset has no points: add one first.");
            return;
         }
         (StepKind::Roll, _) => make_step(kind, NEW_ROLL, NEW_SPAN, None),
      };
      let at = self.chosen.map_or(self.shown.steps.len(), |at| at + 1);
      let label = format!("Add {} step", kind.key());
      let added = self.change(&label, |ruleset, pipeline| {
         add_step(ruleset, pipeline, step?, Some(at as i64))
      });

      if added.is_some() {
         self.chosen = Some(at);
      }
   }

   /// Moves a step to another place, one place after the other.
   fn move_to(&mut self, from: usize, to: usize) {
      if from == to || from.max(to) >= self.shown.steps.len() {
         return;
      }

      let is_down = to > from;
      let moved = self.change("Move step", |ruleset, pipeline| {
         let places: Vec<usize> = if is_down {
            (from..to).collect()
         } else {
            (to + 1..=from).rev().collect()
         };

         for place in places {
            move_step(ruleset, pipeline, place as i64, is_down)?;
         }

         Ok(())
      });

      if moved.is_some() {
         self.chosen = Some(to);
      }
   }

   fn set(&mut self, key: &str, value: Json) {
      let Some((at, step)) = self.step() else {
         return;
      };

      if step.get(key).unwrap_or(&Json::Null) != &value {
         self.change(&format!("Step {key}"), |ruleset, pipeline| {
            set_step(ruleset, pipeline, at as i64, key, &value)
         });
      }
   }

   /// Keeps an expression that is right; another one stays as it is typed until it is.
   fn expression_typed(&mut self, text: &str) {
      let Some((at, step)) = self.step() else {
         return;
      };
      let key = kind_of(step).and_then(expression_key);
      let is_right = self.names_at(at).problem(text.trim()).is_none();
      self.draft = Draft::new(self.place(at), text);

      if let Some(key) = key.filter(|_| is_right) {
         self.set(key, text.trim().into());
      }
   }

   /// Sets one end of the chosen step's range; the range changes when both are there, or both are gone.
   fn range_typed(&mut self, is_lowest: bool, text: &str) {
      let Some((at, step)) = self.step() else {
         return;
      };
      let (mut lowest, mut highest) = self.range_of(at, step);
      let end = if is_lowest { &mut lowest } else { &mut highest };
      *end = text.trim().to_string();

      if lowest.is_empty() != highest.is_empty() {
         self.half_range = Some((at, lowest, highest));
         return;
      }

      self.half_range = None;
      let range = if lowest.is_empty() {
         Json::Null
      } else {
         Json::Array(vec![range_bound(&lowest), range_bound(&highest)])
      };
      self.set("range", range);
   }

   fn range_of(&self, at: usize, step: &Json) -> (String, String) {
      match &self.half_range {
         Some((own, lowest, highest)) if *own == at => (lowest.clone(), highest.clone()),
         _ => range_texts(step),
      }
   }

   fn pick(&mut self, at: Option<usize>) {
      if self.chosen != at {
         self.half_range = None;
      }

      self.chosen = at;
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   fn contract(&self) -> String {
      let Ok(contract) = pipeline_contract(&self.pipeline) else {
         return String::new();
      };
      format!(
         "Inputs: {}. Sets: {} (the first is the result).",
         contract.inputs.join(", "),
         pipeline_outputs(contract).join(", ")
      )
   }

   fn step_rows(&self) -> Vec<Row> {
      let rows = self.shown.steps.iter().enumerate().map(|(at, step)| {
         let mut text = match step_text(step) {
            Ok(text) => text,
            Err(problem) => format!("(not a step: {problem})"),
         };

         if let Some(found) = self.finding(at) {
            let clamps = if found.clamp_active { "  clamps" } else { "" };
            text.push_str(&format!("   -> [{}, {}]{clamps}", found.bounds.0, found.bounds.1));
         }

         let row = Row::new(at.to_string(), [format!("{at}  {text}")]);
         if self.shown.is_default {
            row.toned(Tone::Faint)
         } else {
            row
         }
      });
      rows.collect()
   }

   /// What the analysis says of the chosen step.
   fn analysis(&self, at: usize) -> Vec<Element> {
      let Some(found) = self.finding(at) else {
         let text = "(the ruleset does not compile: no analysis)";
         return vec![Element::text("step.analysed", format!("Analysed: {text}"))];
      };
      let bounds = format!("[{}, {}]", found.bounds.0, found.bounds.1);
      let text = match found.analysed {
         Some((lowest, highest)) => format!(
            "[{lowest}, {highest}] before the clamp; {} is {bounds} after it",
            found.variable
         ),
         None => format!("{} is {bounds} after this step", found.variable),
      };
      let mut elements = vec![Element::text("step.analysed", format!("Analysed: {text}"))];
      let clamp = match (found.range, found.clamp_active) {
         (None, _) => return elements,
         (Some(_), true) => "The clamp can engage: some values are cut to the range.",
         (Some(_), false) => "The clamp never engages (the value always fits).",
      };
      elements.push(Element::text("step.clamp", clamp));
      elements
   }

   /// The fields of the chosen step.
   fn step_editor(&self) -> Vec<Element> {
      let Some((at, step)) = self.step() else {
         return Vec::new();
      };
      let Some(kind) = kind_of(step) else {
         return Vec::new();
      };
      let mut elements = vec![
         Element::text("step.kind", format!("Kind: {}", kind.key())),
         Element::line(VARIABLE, "Variable", text_of(step, variable_key(kind))),
      ];

      match expression_key(kind) {
         Some(key) => {
            let names = self.names_at(at);
            let stored = text_of(step, key);
            let is_wrong = |text: &str| names.problem(text).is_some();
            let text = self.draft.shown(&self.place(at), &stored, is_wrong);
            let label = if kind == StepKind::Roll {
               "Span"
            } else {
               "Expression"
            };
            elements.push(expression_line(EXPRESSION, label, text, Some(&names)));
            let problem = names.problem(text.trim());
            elements.extend(problem.map(|problem| Element::problem("step.problem", problem)));
         }
         None => {
            let points = point_names(&self.desk.project.ruleset().data());
            elements.push(choice_of(POINT, "Point", &text_of(step, "point"), points));
         }
      }

      if kind == StepKind::Let {
         let (lowest, highest) = self.range_of(at, step);
         let tip = "A whole number or a constant's name; both empty: no clamp";
         elements.push(row(
            "step.range",
            vec![
               Element::line(LOWEST, "Clamp", lowest).with_tip(tip),
               Element::line(HIGHEST, "to", highest).with_tip(tip),
            ],
         ));
      }

      elements.extend(self.analysis(at));
      elements
   }

   fn steps_side(&self) -> Element {
      let mut elements = vec![
         choice_of(PIPELINE, "Pipeline", &self.pipeline, pipeline_names()),
         Element::text("contract", self.contract()),
      ];

      if is_optional(&self.pipeline) {
         let tip = "Leave this pipeline out of the ruleset: the engine runs its default steps";
         let reset = Element::button(RESET, "Engine default", tip);
         let note = if self.shown.is_default {
            format!(
               "{}: the ruleset leaves it out; an edit starts from these steps",
               default_note(&self.pipeline)
            )
         } else {
            String::new()
         };
         elements.push(row(
            "default",
            vec![
               Element::note("default_note", note),
               reset.when(!self.shown.is_default),
            ],
         ));
      }

      let chosen = self.chosen.map(|at| at.to_string()).unwrap_or_default();
      elements.push(
         Element::rows(STEPS, chosen, self.step_rows())
            .dropping_between()
            .growing(),
      );
      let problem = self
         .shown
         .report
         .as_ref()
         .and_then(|report| report.problem.as_ref());
      elements.extend(
         problem.map(|problem| Element::problem("pipeline_problem", format!("Not analysed: {problem}"))),
      );
      let add = STEP_KINDS.map(|kind| {
         let key = kind.key();
         Element::button(
            format!("{ADD}{key}"),
            format!("Add {key}"),
            format!("Add a {key} step after the selected one"),
         )
      });
      let button =
         |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(self.chosen.is_some());
      elements.push(row("step.adds", add.to_vec()));
      elements.push(row(
         "step.moves",
         vec![
            button(REMOVE, "Remove", "Remove the selected step"),
            button(UP, "Up", "Run the selected step earlier"),
            button(DOWN, "Down", "Run the selected step later"),
         ],
      ));
      elements.push(Element::section("step", "Step", true, self.step_editor()));
      column("steps_side", elements).wide(STEPS_WIDTH)
   }
}

impl Panel for PipelinesPointsPanel {
   fn id(&self) -> &'static str {
      "pipelines"
   }

   fn title(&self) -> String {
      "Pipelines & Points".to_string()
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn refresh(&mut self) {
      let now = (self.desk.project.revisions(), self.pipeline.clone());

      if self.shown.seen != now {
         let ruleset = self.desk.project.ruleset().data().clone();
         self.shown = Shown {
            steps: shown_steps(&ruleset, &self.pipeline),
            report: self.desk.project.pipeline_report(&self.pipeline).ok(),
            is_default: is_engine_default(&ruleset, &self.pipeline),
            seen: now,
         };
      }

      let last = self.shown.steps.len().checked_sub(1);
      self.chosen = self.chosen.zip(last).map(|(at, last)| at.min(last));
      self.points.refresh(&self.desk);
      self.calculator.refresh(&self.desk);
   }

   fn form(&self) -> Element {
      let page = |id: &str, title: &str, child: Element| Element {
         label: title.to_string(),
         ..column(id, vec![child])
      };
      let tabs = Element::group(
         Kind::Tabs,
         TABS,
         vec![
            page(
               CALCULATOR_TAB,
               "Damage calculator",
               self.calculator.form(&self.desk),
            ),
            page(POINTS_TAB, "Points", self.points.form()),
         ],
      )
      .with_value(&self.tab)
      .growing();
      Element::group(
         Kind::Split,
         "pipelines.split",
         vec![
            self.steps_side(),
            column("right", vec![tabs, self.desk.errors()]).growing(),
         ],
      )
      .growing()
   }

   fn input(&mut self, id: &str, input: Input) {
      if self.points.input(&mut self.desk, id, &input) || self.calculator.input(&self.desk, id, &input) {
         return;
      }

      let text = input.text().unwrap_or_default();
      let chosen = self.chosen;

      match (id, &input, chosen) {
         (PIPELINE, Input::Value(name), _) => {
            self.pipeline = name.clone();
            let has_steps = !shown_steps(&self.desk.project.ruleset().data(), name).is_empty();
            self.pick(has_steps.then_some(0));
         }
         (TABS, Input::Value(tab), _) => self.tab = tab.clone(),
         (RESET, ..) => {
            self.change("Engine default pipeline", reset_pipeline);
         }
         (STEPS, Input::Value(at), _) => self.pick(at.parse().ok()),
         (STEPS, Input::DropRow(from, onto), _) => {
            if let (Ok(from), Ok(to)) = (from.parse(), onto.parse()) {
               self.move_to(from, to);
            }
         }
         (STEPS, Input::DropBeside(from, other, side), _) => {
            if let (Ok(from), Ok(other)) = (from.parse(), other.parse())
               && let Some(to) = place_beside(from, other, *side)
            {
               self.move_to(from, to);
            }
         }
         (REMOVE, _, Some(at)) => {
            self.change("Remove step", |ruleset, pipeline| {
               remove_step(ruleset, pipeline, at as i64)
            });
         }
         (UP, _, Some(at)) => self.move_to(at, at.saturating_sub(1)),
         (DOWN, _, Some(at)) => self.move_to(at, at + 1),
         (VARIABLE, ..) => {
            if let Some(kind) = self.step().and_then(|(_, step)| kind_of(step)) {
               self.set(variable_key(kind), text.trim().into());
            }
         }
         (EXPRESSION, ..) => self.expression_typed(text),
         (POINT, ..) => self.set("point", text.into()),
         (LOWEST | HIGHEST, ..) => self.range_typed(id == LOWEST, text),
         _ => {
            let kind = STEP_KINDS
               .into_iter()
               .find(|kind| id.strip_prefix(ADD) == Some(kind.key()));

            if let Some(kind) = kind {
               self.add(kind);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.points.answer(&mut self.desk, id, answer);
   }

   fn choose(&mut self, what: &str) -> bool {
      let is_there = pipeline_names().any(|name| name == what);

      if is_there {
         self.pipeline = what.to_string();
         self.pick(Some(0));
      }

      is_there
   }

   fn complete(&self, id: &str, text: &str, cursor: usize) -> Completion {
      match self.chosen {
         Some(at) if id == EXPRESSION => complete_word(&self.names_at(at).completion_words(), text, cursor),
         _ => Completion::default(),
      }
   }
}

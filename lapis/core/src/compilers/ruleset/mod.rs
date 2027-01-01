//! Rulesets: the arithmetic of a game's battles. Formulas and pipelines are whole-number expressions; an interval
//! analysis proves that no value of them leaves 32 bits, and the evaluator gives what the generated C++ gives.

pub mod contract;
mod evaluation;
mod expression;
mod intervals;
mod loading;
mod pipelines;

use std::rc::Rc;

use indexmap::IndexMap;

use crate::json::Json;

pub use evaluation::{Environment, evaluate, power_of_two, stage_value};
pub use expression::{
   Expression, Names, PRECEDENCE, SINGLE_OPERATORS, Token, first_token, is_bit_operator, is_shift_operator,
   parse, parse_text, tokenize,
};
pub use intervals::interval;
pub use loading::{
   check_range, default_step, growth_table, is_constant_name, is_formula_name, is_input_name, load,
};
pub use pipelines::{PipelineRun, PointHandler, Roll, bind, neutral_battle, pipeline_inputs, run_pipeline};

/// Lowest and highest value.
pub type Range = (i64, i64);

/// The constants of a ruleset.
pub type Constants = IndexMap<String, i64>;

/// Ranges by name.
pub type Ranges = IndexMap<String, Range>;

/// A compiled formula.
#[derive(Clone, Debug)]
pub struct Formula {
   /// Its name.
   pub name: String,
   /// The names of its inputs, in call order.
   pub inputs: Vec<String>,
   /// Its tree.
   pub tree: Expression,
   /// Its text.
   pub text: String,
   /// The range it declares; its result is clamped to it.
   pub range: Range,
   /// The range its values can have before the clamp.
   pub bounds: Range,
   /// Whether the clamp can change a value.
   pub clamp_active: bool,
   /// The declared range of each input.
   pub ranges: Ranges,
   /// The ruleset's constants.
   pub constants: Rc<Constants>,
}

/// A modifier point.
#[derive(Clone, Debug)]
pub struct Point {
   /// Its number: the order of declaration.
   pub id: usize,
   /// Whose sources "passive", "item" and "status" mean.
   pub holder: String,
   /// Its sources in the order they run ([`contract::POINT_SOURCES`] names).
   pub sources: Vec<String>,
   /// The range as the ruleset writes it.
   pub range_spec: Json,
   /// The range as numbers, once bound to a battle.
   pub range: Range,
}

/// What a pipeline step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
   /// Computes a variable.
   Let,
   /// Runs a modifier point on a variable.
   Point,
   /// Draws a number.
   Roll,
}

impl StepKind {
   /// The key that makes a step of this kind.
   pub fn key(self) -> &'static str {
      match self {
         StepKind::Let => "let",
         StepKind::Point => "point",
         StepKind::Roll => "roll",
      }
   }
}

/// A step of a pipeline.
#[derive(Clone, Debug)]
pub struct Step {
   /// What it does.
   pub kind: StepKind,
   /// The variable it sets.
   pub variable: String,
   /// The point it runs.
   pub point: Option<String>,
   /// Its expression (a roll's span) and the expression's text.
   pub expression: Option<(Expression, String)>,
   /// The range it is clamped to, as the ruleset writes it.
   pub range_spec: Option<Json>,
   /// That range as numbers, once bound.
   pub range: Option<Range>,
   /// The expression's own range, once bound.
   pub analysed: Option<Range>,
   /// Whether the clamp can change a value, once bound.
   pub clamp_active: Option<bool>,
   /// What the variable can hold after the step, once bound.
   pub bounds: Range,
}

/// A pipeline.
#[derive(Clone, Debug)]
pub struct Pipeline {
   /// Its steps.
   pub steps: Vec<Step>,
   /// The names of its inputs.
   pub inputs: Vec<String>,
   /// The names of its outputs.
   pub outputs: Vec<String>,
   /// What each input and variable can hold, once bound.
   pub ranges: Ranges,
}

/// A compiled ruleset.
#[derive(Clone, Debug, Default)]
pub struct Ruleset {
   /// Its constants.
   pub constants: Rc<Constants>,
   /// The ranges of its inputs.
   pub inputs: Ranges,
   /// Its formulas: the engine's slots first, then the named ones.
   pub formulas: IndexMap<String, Rc<Formula>>,
   /// The formulas of its stats.
   pub stat_formulas: IndexMap<String, Rc<Formula>>,
   /// Its modifier points.
   pub points: IndexMap<String, Point>,
   /// Its pipelines.
   pub pipelines: IndexMap<String, Pipeline>,
}

impl Ruleset {
   /// The formulas pipelines can call.
   pub fn named_formulas(&self) -> IndexMap<String, Rc<Formula>> {
      self
         .formulas
         .iter()
         .filter(|(name, _)| !contract::is_slot(name))
         .map(|(name, formula)| (name.clone(), formula.clone()))
         .collect()
   }

   /// A formula or stat formula by name.
   pub fn formula(&self, name: &str) -> Option<&Rc<Formula>> {
      self.formulas.get(name).or_else(|| self.stat_formulas.get(name))
   }
}

/// A stage of a battle, as the pipelines' helpers read it.
#[derive(Clone, Debug, PartialEq)]
pub struct StageValues {
   /// stat, accuracy, evasion or crit.
   pub kind: String,
   /// The values it can take.
   pub range: Range,
   /// A multiplier per value, lowest first.
   pub table: Option<Vec<(i64, i64)>>,
   /// The odds per value, for a crit stage.
   pub odds: Option<Vec<(i64, i64)>>,
   /// The named formula that scales by it.
   pub formula: Option<String>,
}

/// The type chart, as the pipelines' helpers read it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartValues {
   /// How the tiers of a defender's types combine ([`contract::COMBINE_MODES`]).
   pub combine: String,
   /// The factors of the scaling tiers, 256 for x1.
   pub factors: Vec<i64>,
   /// Their exponents.
   pub exponents: Vec<i64>,
   /// Most types of a battler.
   pub types: i64,
}

/// What a ruleset is analysed against: a battle's caps, stages and type chart.
#[derive(Clone, Debug, PartialEq)]
pub struct BattleValues {
   /// The highest stat.
   pub stat_cap: i64,
   /// The highest level.
   pub level_max: i64,
   /// The stages.
   pub stages: Vec<StageValues>,
   /// The stage whose table every stat stage shares.
   pub stat_stage: Option<usize>,
   /// The accuracy stage.
   pub accuracy_stage: Option<usize>,
   /// The evasion stage.
   pub evasion_stage: Option<usize>,
   /// The crit stage, when it has odds.
   pub crit_stage: Option<usize>,
   /// The type chart.
   pub chart: ChartValues,
   /// Narrower ranges of some pipelines' inputs.
   pub inputs: IndexMap<String, Ranges>,
}

/// A ruleset analysed against a battle: its points and pipelines have their ranges.
#[derive(Clone, Debug)]
pub struct BoundRuleset {
   /// The ruleset.
   pub ruleset: Ruleset,
   /// The battle's values.
   pub battle: BattleValues,
   /// The ruleset's constants and the battle's.
   pub constants: Constants,
   /// The formulas pipelines call.
   pub formulas: IndexMap<String, Rc<Formula>>,
}

/// A value kept inside a range.
pub fn clamp(value: i64, range: Range) -> i64 {
   range.0.max(range.1.min(value))
}

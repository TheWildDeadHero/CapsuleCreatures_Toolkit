//! Analyses a ruleset's points and pipelines against a battle, and runs its pipelines as the generated C++ does.

use indexmap::IndexMap;

use super::contract::{
   BATTLE_CONSTANTS, BOOL_RANGE, BYTE_MAX, COMBINE_VALUE_MAX, DRAW_SPAN, INPUT_DEFAULTS, INT16_RANGE,
   MAX_COMBINE_COUNT, MAX_COMBINE_METHODS, MAX_ENCOUNTER_METHOD, MAX_NURSERY_SLOTS, MAX_RATE_SCALE,
   MAX_TYPES_PER, NEUTRAL_LEVEL_MAX, NEUTRAL_STAT_CAP, NO_STAGE, PAIR_COUNT, PERCENT_MAX, PIPELINES, Q8_ONE,
   Q8_SHIFT, STAGE_LIMIT, U16_MAX,
};
use super::evaluation::hull;
use super::intervals::interval;
use super::{
   BattleValues, BoundRuleset, ChartValues, Environment, Pipeline, Range, Ranges, Ruleset, StageValues, Step,
   StepKind, check_range, clamp, evaluate,
};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// The values the stages of a kind can take (0 alone without one: the engine passes 0).
fn stage_range(battle: &BattleValues, kind: &str) -> Range {
   let ranges = battle
      .stages
      .iter()
      .filter(|stage| stage.kind == kind)
      .map(|stage| stage.range);
   hull(ranges).unwrap_or((0, 0))
}

/// The range of every pipeline input the engine passes; the battle's own narrower ranges count.
pub fn pipeline_inputs(battle: &BattleValues) -> IndexMap<String, Ranges> {
   let stage = stage_range(battle, "stat");
   let stats = (1, battle.stat_cap);
   let any_stat = (0, stats.1);
   let level = (1, battle.level_max);
   let any_level = (0, level.1);
   let power = (1, U16_MAX >> Q8_SHIFT);
   let id = (0, NO_STAGE);
   let half_word = (0, U16_MAX);
   let byte = (0, BYTE_MAX);
   let method = (0, MAX_ENCOUNTER_METHOD);
   let fee = (0, COMBINE_VALUE_MAX);
   let combine_method = (0, MAX_COMBINE_METHODS - 1);
   let combine_count = (PAIR_COUNT, MAX_COMBINE_COUNT);
   let chart = &battle.chart;
   let is_exponent = chart.combine == "exponent";
   let exponents = chart.exponents.iter().copied().filter(|_| is_exponent);
   let (lowest, highest) = hull(exponents.map(|e| (e, e)).chain([(0, 0)])).unwrap_or_default();
   let crit = stage_range(battle, "crit");

   let listed: [(&str, &[(&str, Range)]); PIPELINES.len()] = [
      (
         "damage",
         &[
            ("level", level),
            ("move_power", power),
            ("offense_raw", stats),
            ("offense_stage", stage),
            ("defense_raw", stats),
            ("defense_stage", stage),
            ("crit", BOOL_RANGE),
            ("spread", BOOL_RANGE),
            ("same_type", BOOL_RANGE),
            ("type_exp", (chart.types * lowest, chart.types * highest)),
            ("offense_stage_id", id),
            ("defense_stage_id", id),
         ],
      ),
      (
         "self_hit",
         &[
            ("level", level),
            ("move_power", power),
            ("offense_raw", stats),
            ("offense_stage", stage),
            ("defense_raw", stats),
            ("defense_stage", stage),
            ("offense_stage_id", id),
            ("defense_stage_id", id),
         ],
      ),
      (
         "speed",
         &[
            ("speed_raw", stats),
            ("speed_stage", stage),
            ("speed_stage_id", id),
         ],
      ),
      (
         "accuracy",
         &[
            ("move_accuracy", power),
            ("accuracy_stage", stage_range(battle, "accuracy")),
            ("evasion_stage", stage_range(battle, "evasion")),
         ],
      ),
      ("crit", &[("crit_stage", crit), ("move_crit_stage", (0, crit.1))]),
      (
         "effect_odds",
         &[
            ("effect_chance", (1, U16_MAX)),
            ("effect_out_of", (1, U16_MAX)),
            ("user_stat", any_stat),
            ("target_stat", any_stat),
            ("user_level", level),
            ("target_level", level),
         ],
      ),
      (
         "ai_score",
         &[
            ("so_far", INT16_RANGE),
            ("damage", half_word),
            ("ko", BOOL_RANGE),
            ("damaging", BOOL_RANGE),
            ("move_accuracy", (0, PERCENT_MAX)),
            ("move_statuses", byte),
            ("user_hp", any_stat),
            ("user_max_hp", stats),
            ("target_hp", any_stat),
            ("target_max_hp", stats),
            ("turn", half_word),
         ],
      ),
      (
         "recruit_odds",
         &[
            ("target_hp", any_stat),
            ("target_max_hp", stats),
            ("recruit_rate", byte),
            ("bonus", byte),
            ("status_bonus", byte),
            ("target_level", level),
            ("user_level", level),
            ("turn", half_word),
            ("rate_bonus", (-BYTE_MAX, BYTE_MAX)),
         ],
      ),
      (
         "encounter_rate",
         &[
            ("rate_n", half_word),
            ("rate_m", (1, U16_MAX)),
            ("rate_scale", (0, MAX_RATE_SCALE)),
            ("lead_level", any_level),
            ("method", method),
         ],
      ),
      (
         "encounter_level",
         &[
            ("min_level", level),
            ("max_level", level),
            ("lead_level", any_level),
            ("level_bias", byte),
            ("method", method),
         ],
      ),
      (
         "combine_odds",
         &[
            ("method", combine_method),
            ("count", combine_count),
            ("level_min", level),
            ("level_max", level),
            ("level_avg", level),
            ("same_species", BOOL_RANGE),
            ("value", fee),
         ],
      ),
      (
         "combine_fee",
         &[
            ("method", combine_method),
            ("count", combine_count),
            ("level_min", level),
            ("level_max", level),
            ("level_avg", level),
            ("result_level", level),
            ("value", fee),
         ],
      ),
      (
         "nursery_gain",
         &[("level", level), ("slot", (0, MAX_NURSERY_SLOTS - 1))],
      ),
      (
         "nursery_fee",
         &[
            ("levels_gained", any_level),
            ("level", level),
            ("count", (0, MAX_NURSERY_SLOTS)),
         ],
      ),
   ];
   let mut inputs: IndexMap<String, Ranges> = listed
      .iter()
      .map(|(name, ranges)| {
         let ranges = ranges.iter().map(|(input, range)| (input.to_string(), *range));
         (name.to_string(), ranges.collect())
      })
      .collect();

   for (name, narrower) in &battle.inputs {
      if let Some(ranges) = inputs.get_mut(name) {
         ranges.extend(narrower.iter().map(|(input, range)| (input.clone(), *range)));
      }
   }

   inputs
}

/// The battle a ruleset is checked against on its own: the engine's caps, stages that change nothing and a chart of
/// x1. The highest level is the one its `level` input declares, the stat cap the highest value its stat formulas
/// reach.
pub fn neutral_battle(ruleset: &Ruleset) -> BattleValues {
   let stage = |kind: &str, range: Range| StageValues {
      kind: kind.to_string(),
      range,
      table: None,
      odds: None,
      formula: None,
   };
   let any = (-STAGE_LIMIT, STAGE_LIMIT);
   let mut crit = stage("crit", (0, STAGE_LIMIT));
   crit.odds = Some((0..=STAGE_LIMIT).map(|_| (0, 1)).collect());
   let level = ruleset.inputs.get("level").map(|range| range.1);
   let highest = ruleset
      .stat_formulas
      .values()
      .map(|formula| formula.range.1)
      .max();
   BattleValues {
      stat_cap: highest.map_or(NEUTRAL_STAT_CAP, |top| top.clamp(1, NEUTRAL_STAT_CAP)),
      level_max: level.map_or(NEUTRAL_LEVEL_MAX, |top| top.clamp(1, NEUTRAL_LEVEL_MAX)),
      stages: vec![
         stage("stat", any),
         stage("accuracy", any),
         stage("evasion", any),
         crit,
      ],
      stat_stage: Some(0),
      accuracy_stage: Some(1),
      evasion_stage: Some(2),
      crit_stage: Some(3),
      chart: ChartValues {
         combine: "exponent".to_string(),
         factors: vec![Q8_ONE],
         exponents: vec![0],
         types: MAX_TYPES_PER,
      },
      inputs: IndexMap::new(),
   }
}

/// Analyses a ruleset's points and pipelines against a battle, or against [`neutral_battle`]: what every step can
/// give, and that every output fits what the engine stores.
pub fn bind(ruleset: &Ruleset, battle: Option<BattleValues>, at: &str) -> Outcome<BoundRuleset> {
   let battle = battle.unwrap_or_else(|| neutral_battle(ruleset));
   let mut constants = (*ruleset.constants).clone();

   for (name, value) in BATTLE_CONSTANTS {
      let number = if value == "stat_cap" {
         battle.stat_cap
      } else {
         battle.level_max
      };
      constants.insert(name.to_string(), number);
   }

   let mut bound = BoundRuleset {
      formulas: ruleset.named_formulas(),
      ruleset: ruleset.clone(),
      battle,
      constants,
   };

   for (name, point) in &mut bound.ruleset.points {
      let place = format!("{at}: points.{name}.range");
      point.range = check_range(Some(&point.range_spec), &bound.constants, &place)?;
   }

   let mut inputs = pipeline_inputs(&bound.battle);

   for contract in &PIPELINES {
      let place = format!("{at}: pipelines.{}", contract.name);
      let Some(pipeline) = ruleset.pipelines.get(contract.name) else {
         continue;
      };
      let ranges = inputs.swap_remove(contract.name).unwrap_or_default();
      let analysed = bound.analyse(pipeline, ranges, &place)?;

      for (output, (low, high)) in contract.outputs {
         let have = analysed.ranges.get(*output).copied().unwrap_or_default();

         if have.0 < *low || have.1 > *high {
            refuse!(
               "{place}: output {output} can reach [{}, {}]; the engine needs [{low}, {high}]",
               have.0,
               have.1
            );
         }
      }

      bound
         .ruleset
         .pipelines
         .insert(contract.name.to_string(), analysed);
   }

   Ok(bound)
}

impl BoundRuleset {
   /// What helpers and named formulas read.
   pub fn environment<'a>(&'a self, types: Option<&'a [i64]>) -> Environment<'a> {
      Environment {
         formulas: &self.formulas,
         battle: &self.battle,
         types,
      }
   }

   /// A pipeline with the bounds of its steps.
   fn analyse(&self, pipeline: &Pipeline, mut ranges: Ranges, at: &str) -> Outcome<Pipeline> {
      let mut steps = Vec::new();

      for (index, step) in pipeline.steps.iter().enumerate() {
         let step = self.analyse_step(step, &ranges, &format!("{at}[{index}]"))?;
         ranges.insert(step.variable.clone(), step.bounds);
         steps.push(step);
      }

      Ok(Pipeline {
         steps,
         ranges,
         ..pipeline.clone()
      })
   }

   fn analyse_step(&self, step: &Step, ranges: &Ranges, at: &str) -> Outcome<Step> {
      let mut step = step.clone();
      let Some((tree, _)) = &step.expression else {
         // Untouched when no source has a handler, else inside the point's range.
         let point = step.point.as_ref().and_then(|name| self.ruleset.points.get(name));
         let range = point.map_or((0, 0), |point| point.range);
         let have = ranges.get(&step.variable).copied().unwrap_or(range);
         step.bounds = (have.0.min(range.0), have.1.max(range.1));
         return Ok(step);
      };
      let bounds = interval(tree, ranges, &self.constants, at, Some(self.environment(None)))?;

      if step.kind == StepKind::Roll {
         if bounds.1 > DRAW_SPAN {
            refuse!("{at}: span can reach {} (at most {DRAW_SPAN})", bounds.1);
         }

         step.bounds = (0, (bounds.1 - 1).max(0));
         return Ok(step);
      }

      step.analysed = Some(bounds);
      step.bounds = bounds;

      if step.range_spec.is_some() {
         let range = check_range(step.range_spec.as_ref(), &self.constants, &format!("{at}.range"))?;
         step.range = Some(range);
         step.clamp_active = Some(bounds.0 < range.0 || bounds.1 > range.1);
         step.bounds = (clamp(bounds.0, range), clamp(bounds.1, range));
      }

      Ok(step)
   }
}

/// What a run draws at a roll.
pub enum Roll<'a> {
   /// This number, or the nearest one inside the span.
   Fixed(i64),
   /// What a generator gives for a span.
   Draw(&'a mut dyn FnMut(i64) -> i64),
}

/// The handlers of a run's modifier points: the value of a point's name after them, or nothing when no source has
/// one.
pub type PointHandler<'a> = &'a dyn Fn(&str, i64) -> Outcome<Option<i64>>;

/// What a pipeline gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PipelineRun {
   /// The inputs and every variable, as they ended.
   pub values: IndexMap<String, i64>,
   /// The outputs.
   pub outputs: IndexMap<String, i64>,
   /// The variable each step set, and its value after the step.
   pub trace: Vec<(String, i64)>,
}

/// Runs a pipeline. `types` holds the factors of the target's scaling tiers in its type order.
pub fn run_pipeline(
   bound: &BoundRuleset,
   name: &str,
   inputs: &IndexMap<String, i64>,
   points: Option<PointHandler<'_>>,
   mut roll: Roll<'_>,
   types: Option<&[i64]>,
) -> Outcome<PipelineRun> {
   let Some(pipeline) = bound.ruleset.pipelines.get(name) else {
      refuse!("unknown pipeline {}", repr_text(name));
   };
   let mut run = PipelineRun::default();

   for input in &pipeline.inputs {
      let missing = || {
         let default = INPUT_DEFAULTS.iter().find(|(own, _)| own == input);
         default.map(|(_, value)| *value)
      };

      match inputs.get(input).copied().or_else(missing) {
         Some(value) => run.values.insert(input.clone(), value),
         None => refuse!("{}", repr_text(input)),
      };
   }

   let environment = bound.environment(types);

   for step in &pipeline.steps {
      let result = match (&step.expression, step.kind) {
         (Some((tree, _)), StepKind::Let) => {
            let value = evaluate(tree, &run.values, &bound.constants, Some(environment))?;
            Some(step.range.map_or(value, |range| clamp(value, range)))
         }
         (Some((tree, _)), _) => {
            let span = evaluate(tree, &run.values, &bound.constants, Some(environment))?;
            Some(match &mut roll {
               _ if span <= 0 => 0,
               Roll::Fixed(value) => clamp(*value, (0, span - 1)),
               Roll::Draw(draw) => draw(span),
            })
         }
         (None, _) => {
            let point = step.point.as_deref().unwrap_or_default();
            let value = run.values[&step.variable];
            let handled = match points {
               Some(handlers) => handlers(point, value)?,
               None => None,
            };
            handled.map(|value| clamp(value, bound.ruleset.points[point].range))
         }
      };

      if let Some(value) = result {
         run.values.insert(step.variable.clone(), value);
      }

      run.trace
         .push((step.variable.clone(), run.values[&step.variable]));
   }

   run.outputs = pipeline
      .outputs
      .iter()
      .map(|name| (name.clone(), run.values[name]))
      .collect();
   Ok(run)
}

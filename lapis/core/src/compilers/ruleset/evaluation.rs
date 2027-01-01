//! Evaluates expressions with the generated C++'s whole-number rules.

use std::rc::Rc;

use indexmap::IndexMap;

use super::contract::{POW2_MAX_DOWN, POW2_MAX_UP, Q8_ONE, Q8_SHIFT, SHIFT_MAX, U16_MAX};
use super::{BattleValues, Constants, Expression, Formula, Range, StageValues, clamp};
use crate::error::{Outcome, StudioError};
use crate::json::repr_text;
use crate::refuse;

/// What helpers and named formulas read.
#[derive(Clone, Copy)]
pub struct Environment<'a> {
   /// The named formulas.
   pub formulas: &'a IndexMap<String, Rc<Formula>>,
   /// The battle's values.
   pub battle: &'a BattleValues,
   /// The factors of the target's scaling tiers in its type order, when a run gives them.
   pub types: Option<&'a [i64]>,
}

/// Which stage a helper reads.
#[derive(Clone, Copy)]
pub(super) enum SharedStage {
   /// The table every stat stage shares.
   Stat,
   /// The accuracy stage.
   Accuracy,
   /// The crit stage's odds.
   Crit,
}

/// Division as C++ does it: toward zero.
pub(super) fn divide(a: i64, b: i64) -> i64 {
   a.saturating_div(b)
}

/// The largest whole number whose square is not above a value (which must not be negative).
pub(super) fn square_root(value: i64) -> i64 {
   value.isqrt()
}

/// The smallest whole number whose square is not below a value.
pub(super) fn square_root_up(value: i64) -> i64 {
   let root = square_root(value);
   root + i64::from(root * root != value)
}

/// A value scaled by a multiplier; one with a 0 denominator leaves it.
pub(super) fn apply_ratio(value: i64, ratio: (i64, i64)) -> i64 {
   if ratio.1 == 0 {
      value
   } else {
      divide(value.saturating_mul(ratio.0), ratio.1)
   }
}

/// The stage a helper reads.
pub(super) fn shared_stage(battle: &BattleValues, which: SharedStage, function: &str) -> Outcome<usize> {
   let (found, why) = match which {
      SharedStage::Stat => (
         battle.stat_stage,
         "the table every stat stage shares, but the stat stages' tables differ or there are none \
          (stage_scale(offense_stage_id, v, stage) names the stat's own stage)",
      ),
      SharedStage::Accuracy => (
         battle.accuracy_stage,
         "the accuracy stage, but the battle has none (a stage of kind accuracy)",
      ),
      SharedStage::Crit => (
         battle.crit_stage,
         "the crit stage's odds, but the battle has no crit stage with an odds table",
      ),
   };
   found.ok_or_else(|| StudioError::new(format!("{function}() scales by {why}")))
}

/// A stage's entry for one of its values.
pub(super) fn table_entry(stage: &StageValues, table: &[(i64, i64)], value: i64) -> (i64, i64) {
   let place = usize::try_from(value - stage.range.0).unwrap_or_default();
   table.get(place).copied().unwrap_or((1, 1))
}

/// A value scaled by a stage at a stage value; a number of no stage leaves it.
pub fn stage_value(environment: Environment<'_>, index: i64, value: i64, stage: i64) -> Outcome<i64> {
   let found = usize::try_from(index)
      .ok()
      .and_then(|index| environment.battle.stages.get(index));
   let Some(found) = found else {
      return Ok(value);
   };
   let at = clamp(stage, found.range);

   if let Some(table) = &found.table {
      return Ok(apply_ratio(value, table_entry(found, table, at)));
   }

   match &found.formula {
      Some(name) => call_formula(environment, name, &[value, at], None),
      None => Ok(value),
   }
}

/// A named formula's value, inside its range. A pipeline gives its own constants.
fn call_formula(
   environment: Environment<'_>,
   name: &str,
   arguments: &[i64],
   constants: Option<&Constants>,
) -> Outcome<i64> {
   let Some(formula) = environment.formulas.get(name) else {
      refuse!("unknown function {}", repr_text(name));
   };
   let values = formula
      .inputs
      .iter()
      .cloned()
      .zip(arguments.iter().copied())
      .collect();
   let result = evaluate(
      &formula.tree,
      &values,
      constants.unwrap_or(&formula.constants),
      None,
   )?;
   Ok(clamp(result, formula.range))
}

/// The crit stage's odds at one of its values.
pub(super) fn crit_odds(battle: &BattleValues, value: i64, function: &str) -> Outcome<(i64, i64)> {
   let stage = &battle.stages[shared_stage(battle, SharedStage::Crit, function)?];
   let odds = stage.odds.as_deref().unwrap_or_default();
   Ok(table_entry(stage, odds, clamp(value, stage.range)))
}

/// A value doubled or halved, at most as often as the engine does.
pub fn power_of_two(value: i64, exponent: i64) -> i64 {
   if exponent >= 0 {
      value.saturating_mul(1 << exponent.min(POW2_MAX_UP))
   } else {
      value >> exponent.saturating_neg().min(POW2_MAX_DOWN)
   }
}

/// A value scaled by the type chart for the move against the target.
fn type_scale(environment: Environment<'_>, values: &IndexMap<String, i64>, value: i64) -> Outcome<i64> {
   let combine = environment.battle.chart.combine.as_str();
   let Some(&exponent) = values.get("type_exp") else {
      return Ok(value);
   };

   if combine == "exponent" {
      return Ok(power_of_two(value, exponent));
   }

   let Some(tiers) = environment.types else {
      refuse!(
         "type_scale() with combine {} needs the target's tiers (run_pipeline types=)",
         repr_text(combine)
      );
   };
   let scaled = |value: i64, factor: i64| value.saturating_mul(factor) >> Q8_SHIFT;

   if combine == "sequential" {
      return Ok(tiers.iter().fold(value, |value, &factor| scaled(value, factor)));
   }

   let factor = tiers
      .iter()
      .fold(Q8_ONE, |all, &factor| scaled(all, factor).min(U16_MAX));
   Ok(scaled(value, factor))
}

/// A helper's value.
fn call_helper(
   function: &str,
   given: &[i64],
   environment: Environment<'_>,
   values: &IndexMap<String, i64>,
) -> Outcome<i64> {
   let battle = environment.battle;
   let shared = |which| shared_stage(battle, which, function).map(|index| index as i64);

   match (function, given) {
      ("stage_scale", &[id, value, stage]) => stage_value(environment, id, value, stage),
      ("staged", &[value, stage]) => stage_value(environment, shared(SharedStage::Stat)?, value, stage),
      ("accuracy_staged", &[value, stage]) => {
         stage_value(environment, shared(SharedStage::Accuracy)?, value, stage)
      }
      ("crit_chance", &[stage]) => Ok(crit_odds(battle, stage, function)?.0),
      ("crit_out_of", &[stage]) => Ok(crit_odds(battle, stage, function)?.1),
      ("type_scale", &[value]) => type_scale(environment, values, value),
      ("mulq8", &[a, b]) => Ok(a.saturating_mul(b) >> Q8_SHIFT),
      ("pow2", &[value, exponent]) => Ok(power_of_two(value, exponent)),
      _ => refuse!("unknown function {}", repr_text(function)),
   }
}

/// The value of a binary operator; `&&` and `||` are the caller's.
fn apply(operator: &str, a: i64, b: i64) -> Outcome<i64> {
   Ok(match operator {
      "&" => a & b,
      "|" => a | b,
      "^" => a ^ b,
      "<<" | ">>" if !(0..=SHIFT_MAX).contains(&b) => {
         refuse!("shift amount {b} outside [0, {SHIFT_MAX}]")
      }
      "<<" => a.saturating_mul(1 << b),
      ">>" => a >> b,
      "+" => a.saturating_add(b),
      "-" => a.saturating_sub(b),
      "*" => a.saturating_mul(b),
      "/" if b == 0 => refuse!("division by zero"),
      "/" => divide(a, b),
      "%" if b == 0 => refuse!("remainder by zero"),
      "%" => a.wrapping_rem(b),
      "<" => i64::from(a < b),
      "<=" => i64::from(a <= b),
      ">" => i64::from(a > b),
      ">=" => i64::from(a >= b),
      "==" => i64::from(a == b),
      _ => i64::from(a != b),
   })
}

/// The value of a tree. Without an environment it can call neither helpers nor named formulas.
pub fn evaluate(
   tree: &Expression,
   values: &IndexMap<String, i64>,
   constants: &Constants,
   environment: Option<Environment<'_>>,
) -> Outcome<i64> {
   let of = |tree: &Expression| evaluate(tree, values, constants, environment);

   Ok(match tree {
      Expression::Number(number) => *number,
      Expression::HugeNumber(_) => i64::MAX,
      Expression::Variable(name) => match values.get(name) {
         Some(value) => *value,
         None => refuse!("{}", repr_text(name)),
      },
      Expression::Constant(name) => constants.get(name).copied().unwrap_or_default(),
      Expression::Negate(a) => of(a)?.saturating_neg(),
      Expression::Not(a) => i64::from(of(a)? == 0),
      Expression::Invert(a) => !of(a)?,
      Expression::Binary("&&", a, b) => i64::from(of(a)? != 0 && of(b)? != 0),
      Expression::Binary("||", a, b) => i64::from(of(a)? != 0 || of(b)? != 0),
      Expression::Binary(operator, a, b) => apply(operator, of(a)?, of(b)?)?,
      Expression::Call(function, arguments) => {
         if let ("if", [condition, yes, no]) = (function.as_str(), arguments.as_slice()) {
            // Only the branch taken is evaluated.
            return of(if of(condition)? != 0 { yes } else { no });
         }

         let given = arguments.iter().map(of).collect::<Outcome<Vec<i64>>>()?;

         match (function.as_str(), given.as_slice()) {
            ("min", &[a, b]) => a.min(b),
            ("max", &[a, b]) => a.max(b),
            ("clamp", &[value, low, high]) => clamp(value, (low, high)),
            ("abs", &[a]) => a.saturating_abs(),
            ("isqrt" | "isqrt_ceil", &[a]) if a < 0 => refuse!("isqrt of a negative value"),
            ("isqrt", &[a]) => square_root(a),
            ("isqrt_ceil", &[a]) => square_root_up(a),
            (name, given) => {
               let Some(environment) = environment else {
                  refuse!("unknown function {}", repr_text(name));
               };

               if super::contract::is_helper(name) {
                  call_helper(name, given, environment, values)?
               } else {
                  call_formula(environment, name, given, Some(constants))?
               }
            }
         }
      }
   })
}

impl Formula {
   /// The formula's value for named inputs, inside its range, as the generated C++ gives it.
   pub fn run(&self, values: &IndexMap<String, i64>) -> Outcome<i64> {
      Ok(clamp(
         evaluate(&self.tree, values, &self.constants, None)?,
         self.range,
      ))
   }

   /// The formula's value for inputs in call order.
   pub fn call(&self, values: &[i64]) -> Outcome<i64> {
      self.run(&self.inputs.iter().cloned().zip(values.iter().copied()).collect())
   }
}

/// The hull of some ranges.
pub(super) fn hull(ranges: impl IntoIterator<Item = Range>) -> Option<Range> {
   ranges.into_iter().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

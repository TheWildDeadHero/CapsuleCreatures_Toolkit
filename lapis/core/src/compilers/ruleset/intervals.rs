//! Bounds expressions over the ranges of their inputs and proves that every value on the way stays inside 32 bits.

use super::contract::{INT32, Q8_ONE, Q8_SHIFT, SHIFT_MAX, U16_MAX, is_helper};
use super::evaluation::{
   Environment, SharedStage, apply_ratio, crit_odds, divide, hull, power_of_two, shared_stage, square_root,
   square_root_up, table_entry,
};
use super::{ChartValues, Constants, Expression, Range, Ranges, clamp, is_bit_operator, is_shift_operator};
use crate::error::{Outcome, StudioError};
use crate::json::repr_text;
use crate::refuse;

/// The values of a function at every corner of two ranges.
fn corners(a: Range, b: Range, function: impl Fn(i64, i64) -> i64) -> Range {
   let values = [
      function(a.0, b.0),
      function(a.0, b.1),
      function(a.1, b.0),
      function(a.1, b.1),
   ];
   hull(values.map(|value| (value, value))).unwrap_or_default()
}

/// Whether a value fits 32 bits.
fn fits(value: i64) -> bool {
   (INT32.0..=INT32.1).contains(&value)
}

/// Bounds a value scaled by one of a range of stages.
fn stage_interval(
   environment: Environment<'_>,
   ids: Range,
   value: Range,
   stage: Range,
   function: &str,
   at: &str,
) -> Outcome<Range> {
   let stages = &environment.battle.stages;
   let count = stages.len() as i64;
   let mut found = Vec::new();

   if ids.0 < 0 || ids.1 >= count || ids.0.max(0) > ids.1.min(count - 1) {
      // A number of no stage: x1.
      found.push(value);
   }

   for id in ids.0.max(0)..=ids.1.min(count - 1) {
      let chosen = &stages[id as usize];
      let (low, high) = (clamp(stage.0, chosen.range), clamp(stage.1, chosen.range));

      if let Some(table) = &chosen.table {
         for point in low..=high {
            let ratio = table_entry(chosen, table, point);

            if !fits(value.0.saturating_mul(ratio.0)) || !fits(value.1.saturating_mul(ratio.0)) {
               refuse!("{at}: {function}() product can leave int32");
            }

            found.extend([value.0, value.1].map(|value| {
               let scaled = apply_ratio(value, ratio);
               (scaled, scaled)
            }));
         }
      } else if let Some(formula) = &chosen.formula {
         let place = format!("{at}: {function}() (stage {id}'s formula)");
         found.push(formula_interval(
            formula,
            &[value, (low, high)],
            environment,
            &place,
         )?);
      } else {
         found.push(value);
      }
   }

   Ok(hull(found).unwrap_or(value))
}

/// Bounds a value (never negative) scaled by the type chart.
fn type_scale_interval(chart: &ChartValues, value: Range, at: &str) -> Outcome<Range> {
   let too_large = || StudioError::new(format!("{at}: type_scale() can leave int32"));

   if chart.combine == "exponent" {
      let lowest = chart.exponents.iter().copied().min().unwrap_or_default().min(0);
      let highest = chart.exponents.iter().copied().max().unwrap_or_default().max(0);
      let (down, up) = (chart.types * lowest, chart.types * highest);

      if power_of_two(value.1, up) > INT32.1 {
         return Err(too_large());
      }

      return Ok((power_of_two(value.0, down), power_of_two(value.1, up)));
   }

   let lowest = chart.factors.iter().copied().fold(Q8_ONE, i64::min);
   let highest = chart.factors.iter().copied().fold(Q8_ONE, i64::max);

   if chart.combine == "sequential" {
      let (mut low, mut high) = value;

      for _ in 0..chart.types {
         if high.saturating_mul(highest) > INT32.1 {
            return Err(too_large());
         }

         low = (low * lowest) >> Q8_SHIFT;
         high = (high * highest) >> Q8_SHIFT;
      }

      return Ok((low.min(value.0), high.max(value.1)));
   }

   let (mut low, mut high) = (Q8_ONE, Q8_ONE);

   for _ in 0..chart.types {
      low = ((low * lowest) >> Q8_SHIFT).min(U16_MAX);
      high = ((high * highest) >> Q8_SHIFT).min(U16_MAX);
   }

   let (low, high) = (low.min(Q8_ONE), high.max(Q8_ONE));

   if value.1.saturating_mul(high) > INT32.1 {
      return Err(too_large());
   }

   Ok(((value.0 * low) >> Q8_SHIFT, (value.1 * high) >> Q8_SHIFT))
}

/// Bounds a helper that reads the battle's stages; nothing for the other helpers.
fn stage_helper_interval(
   function: &str,
   given: &[Range],
   environment: Environment<'_>,
   at: &str,
) -> Outcome<Option<Range>> {
   let battle = environment.battle;
   let shared = |which| shared_stage(battle, which, function).map(|index| (index as i64, index as i64));

   Ok(match (function, given) {
      ("stage_scale", &[ids, value, stage]) => {
         Some(stage_interval(environment, ids, value, stage, function, at)?)
      }
      ("staged" | "accuracy_staged", &[value, stage]) => {
         let which = if function == "staged" {
            SharedStage::Stat
         } else {
            SharedStage::Accuracy
         };
         Some(stage_interval(
            environment,
            shared(which)?,
            value,
            stage,
            function,
            at,
         )?)
      }
      ("crit_chance" | "crit_out_of", &[stage]) => {
         let (index, _) = shared(SharedStage::Crit)?;
         let range = battle.stages[index as usize].range;
         let odds = (clamp(stage.0, range)..=clamp(stage.1, range))
            .map(|value| crit_odds(battle, value, function))
            .collect::<Outcome<Vec<_>>>()?;
         hull(odds.into_iter().map(|(chance, out_of)| {
            let part = if function == "crit_chance" { chance } else { out_of };
            (part, part)
         }))
      }
      _ => None,
   })
}

/// Bounds a helper's value.
fn helper_interval(
   function: &str,
   given: &[Range],
   environment: Environment<'_>,
   at: &str,
) -> Outcome<Range> {
   let staged = stage_helper_interval(function, given, environment, at).map_err(|problem| {
      // A missing stage's message does not know the place.
      if problem.message().starts_with(at) {
         problem
      } else {
         StudioError::new(format!("{at}: {problem}"))
      }
   })?;

   if let Some(range) = staged {
      return Ok(range);
   }

   for (index, range) in given.iter().enumerate() {
      if range.0 < 0 && !(function == "pow2" && index == 1) {
         refuse!(
            "{at}: {function}() argument {} can be negative ([{}, {}])",
            index + 1,
            range.0,
            range.1
         );
      }
   }

   match (function, given) {
      ("type_scale", &[value]) => type_scale_interval(&environment.battle.chart, value, at),
      ("mulq8", &[a, b]) => {
         if a.1.saturating_mul(b.1) > INT32.1 {
            refuse!("{at}: mulq8() product can leave int32");
         }

         Ok(((a.0 * b.0) >> Q8_SHIFT, (a.1 * b.1) >> Q8_SHIFT))
      }
      (_, &[value, exponent]) => {
         if power_of_two(value.1, exponent.1) > INT32.1 {
            refuse!("{at}: pow2() can leave int32");
         }

         Ok((
            power_of_two(value.0, exponent.0),
            power_of_two(value.1, exponent.1),
         ))
      }
      _ => refuse!("{at}: unknown function {}", repr_text(function)),
   }
}

/// Bounds a named formula's value; each argument must lie inside the range the formula declares.
fn formula_interval(name: &str, given: &[Range], environment: Environment<'_>, at: &str) -> Outcome<Range> {
   let Some(formula) = environment.formulas.get(name) else {
      refuse!("{at}: unknown function {}", repr_text(name));
   };

   for (input, have) in formula.inputs.iter().zip(given) {
      let want = formula.ranges[input];

      if have.0 < want.0 || have.1 > want.1 {
         refuse!(
            "{at}: {name}() argument {input} can reach [{}, {}], outside its declared range [{}, {}]",
            have.0,
            have.1,
            want.0,
            want.1
         );
      }
   }

   let ranges = formula
      .inputs
      .iter()
      .cloned()
      .zip(given.iter().copied())
      .collect();
   let bounds = interval(&formula.tree, &ranges, &formula.constants, at, None)?;
   Ok((clamp(bounds.0, formula.range), clamp(bounds.1, formula.range)))
}

/// Bits that hold every value of a range besides its sign.
fn magnitude_bits(range: Range) -> u32 {
   let bits = |value: i64| i64::BITS - (if value >= 0 { value } else { !value }).leading_zeros();
   bits(range.0).max(bits(range.1))
}

/// Bounds a bitwise operator's value.
fn bit_interval(operator: &str, a: Range, b: Range) -> Range {
   if a.0 >= 0 && b.0 >= 0 {
      let top = (1 << magnitude_bits((a.1, b.1))) - 1;
      return match operator {
         "&" => (0, a.1.min(b.1)),
         "|" => (a.0.max(b.0), top),
         _ => (0, top),
      };
   }

   if operator == "&" && (a.0 >= 0 || b.0 >= 0) {
      return (0, if a.0 >= 0 { a.1 } else { b.1 });
   }

   let bits = magnitude_bits(a).max(magnitude_bits(b));
   (-(1 << bits), (1 << bits) - 1)
}

/// Bounds a remainder: smaller than the divisor, with the dividend's sign.
fn remainder_interval(a: Range, b: Range) -> Range {
   let most = b.0.abs().max(b.1.abs()) - 1;
   (
      if a.0 >= 0 { 0 } else { -most.min(a.0.abs()) },
      if a.1 <= 0 { 0 } else { most.min(a.1) },
   )
}

/// Bounds a tree over its inputs' ranges. Refuses one whose values can leave 32 bits, that can divide by 0, take the
/// root of a negative value or shift by an amount C++ does not define.
pub fn interval(
   tree: &Expression,
   ranges: &Ranges,
   constants: &Constants,
   at: &str,
   environment: Option<Environment<'_>>,
) -> Outcome<Range> {
   let of = |tree: &Expression| interval(tree, ranges, constants, at, environment);
   let checked = |range: Range, what: &str| {
      if fits(range.0) && fits(range.1) {
         Ok(range)
      } else {
         Err(StudioError::new(format!(
            "{at}: {what} can reach [{}, {}], outside int32",
            range.0, range.1
         )))
      }
   };

   match tree {
      Expression::Number(number) => checked((*number, *number), &number.to_string()),
      Expression::HugeNumber(digits) => {
         refuse!("{at}: {digits} can reach [{digits}, {digits}], outside int32")
      }
      Expression::Variable(name) => match ranges.get(name) {
         Some(range) => Ok(*range),
         None => refuse!("{at}: unknown name {}", repr_text(name)),
      },
      Expression::Constant(name) => {
         let value = constants.get(name).copied().unwrap_or_default();
         checked((value, value), name)
      }
      Expression::Negate(a) => {
         let a = of(a)?;
         checked((-a.1, -a.0), "negation")
      }
      Expression::Not(a) => of(a).map(|_| (0, 1)),
      Expression::Invert(a) => {
         let a = of(a)?;
         checked((!a.1, !a.0), "bitwise not")
      }
      Expression::Binary(operator, a, b) => {
         let (a, b) = (of(a)?, of(b)?);

         match *operator {
            bits if is_bit_operator(bits) => checked(bit_interval(bits, a, b), &format!("bitwise {bits}")),
            shift if is_shift_operator(shift) => {
               if b.0 < 0 || b.1 > SHIFT_MAX {
                  refuse!(
                     "{at}: shift amount range [{}, {}] must lie within [0, {SHIFT_MAX}]",
                     b.0,
                     b.1
                  );
               }

               let shifted = |a: i64, b: i64| if shift == "<<" { a << b } else { a >> b };
               checked(corners(a, b, shifted), "shift")
            }
            "+" => checked((a.0 + b.0, a.1 + b.1), "sum"),
            "-" => checked((a.0 - b.1, a.1 - b.0), "difference"),
            "*" => checked(corners(a, b, |a, b| a * b), "product"),
            "/" | "%" if (b.0..=b.1).contains(&0) => {
               refuse!("{at}: divisor range [{}, {}] contains 0", b.0, b.1)
            }
            "/" => checked(corners(a, b, divide), "quotient"),
            "%" => checked(remainder_interval(a, b), "remainder"),
            _ => Ok((0, 1)),
         }
      }
      Expression::Call(function, arguments) => {
         let given = arguments.iter().map(of).collect::<Outcome<Vec<Range>>>()?;

         match (function.as_str(), given.as_slice()) {
            ("if", &[_, yes, no]) => Ok((yes.0.min(no.0), yes.1.max(no.1))),
            ("min", &[a, b]) => Ok((a.0.min(b.0), a.1.min(b.1))),
            ("max", &[a, b]) => Ok((a.0.max(b.0), a.1.max(b.1))),
            ("clamp", &[value, low, high]) => {
               Ok((clamp(value.0, (low.0, high.0)), clamp(value.1, (low.1, high.1))))
            }
            ("abs", &[a]) if a.0 >= 0 => Ok(a),
            ("abs", &[a]) if a.1 <= 0 => checked((-a.1, -a.0), "abs"),
            ("abs", &[a]) => checked((0, a.1.max(-a.0)), "abs"),
            (name @ ("isqrt" | "isqrt_ceil"), &[a]) => {
               if a.0 < 0 {
                  refuse!("{at}: {name}() argument can be negative ([{}, {}])", a.0, a.1);
               }

               let root = if name == "isqrt" {
                  square_root
               } else {
                  square_root_up
               };
               Ok((root(a.0), root(a.1)))
            }
            (name, given) => {
               let Some(environment) = environment else {
                  refuse!("{at}: unknown function {}", repr_text(name));
               };

               if is_helper(name) {
                  checked(
                     helper_interval(name, given, environment, at)?,
                     &format!("{name}()"),
                  )
               } else {
                  formula_interval(name, given, environment, at)
               }
            }
         }
      }
   }
}

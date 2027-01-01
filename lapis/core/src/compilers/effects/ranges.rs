//! What values the expressions of effect logic can have.

use super::arithmetic::{COMPARISONS, decimal_factor, saturate, scaled, shift_count};
use super::compiler::Compiler;
use super::primitives::function;
use super::references::{INT32_MAX, INT32_MIN, MAX_BATTLERS};
use crate::compilers::ruleset::{Constants, Expression, Range, Ranges, interval};
use crate::json::Json;

/// A 0 or 1.
const BOOL: Range = (0, 1);

/// A range before it is kept within 32 bits.
type WideRange = (i128, i128);

/// The values of a function at every corner of two ranges.
fn corners(a: Range, b: Range, function: impl Fn(i128, i128) -> i128) -> WideRange {
   let values = [(a.0, b.0), (a.0, b.1), (a.1, b.0), (a.1, b.1)].map(|(a, b)| function(a.into(), b.into()));
   (
      values.into_iter().min().unwrap_or_default(),
      values.into_iter().max().unwrap_or_default(),
   )
}

/// Bounds one operator or function by the rules of a battle's formulas. Nothing when a value can leave 32 bits.
fn formula_range(make: impl Fn(Vec<Expression>) -> Expression, ranges: &[Range]) -> Option<WideRange> {
   let names: Vec<String> = (0..ranges.len()).map(|index| format!("a{index}")).collect();
   let inputs: Ranges = names.iter().cloned().zip(ranges.iter().copied()).collect();
   let tree = make(names.into_iter().map(Expression::Variable).collect());
   interval(&tree, &inputs, &Constants::default(), "effect", None)
      .ok()
      .map(|(low, high)| (low.into(), high.into()))
}

/// The remainders or quotients of a range by a range that does not hold 0.
fn division(operator: &'static str, a: Range, divisor: Range) -> WideRange {
   let make = |mut values: Vec<Expression>| {
      let right = values.pop().unwrap_or(Expression::Number(1));
      let left = values.pop().unwrap_or(Expression::Number(0));
      Expression::Binary(operator, left.into(), right.into())
   };
   formula_range(make, &[a, divisor]).unwrap_or_else(|| corners(a, divisor, |a, b| a / b))
}

impl Compiler<'_> {
   /// The values an expression can have; nothing when they are not known.
   pub(crate) fn range_of(&mut self, node: &Json) -> Option<Range> {
      if let Some(number) = node.as_integer() {
         return Some((number, number));
      }

      if let Some(decimal) = node.text("dec") {
         let factor = decimal_factor(decimal);
         return Some((factor, factor));
      }

      if node.has("subject") {
         return Some((0, MAX_BATTLERS - 1));
      }

      if node.has("name") {
         return self.name_range(node);
      }

      if let Some(path) = node.text("ref") {
         if path != "value" {
            return self.known_reference(path).map(|found| found.range);
         }

         return if self.context.is_point() {
            self.catalog.points.get(self.context.hook).copied()
         } else {
            self.context.spec.and_then(|spec| spec.value)
         };
      }

      if node.has("call") {
         return self.call_range(node);
      }

      let operator = node.text("op")?;

      if matches!(operator, "and" | "or" | "not") || COMPARISONS.contains(&operator) {
         return Some(BOOL);
      }

      let ranges: Vec<Option<Range>> = node
         .entries("args")
         .iter()
         .map(|argument| self.range_of(argument))
         .collect();
      let ranges: Vec<Range> = ranges.into_iter().collect::<Option<_>>()?;

      match (operator, &ranges[..]) {
         ("neg", &[a, ..]) => {
            let negated = (-i128::from(a.1), -i128::from(a.0));
            Some(self.saturated(node, negated, "negation"))
         }
         (_, &[a, b]) => self.operator_range(node, operator, a, b),
         _ => None,
      }
   }

   /// The values an operator between two values can have.
   fn operator_range(&mut self, node: &Json, operator: &str, a: Range, b: Range) -> Option<Range> {
      let (range, what) = match operator {
         "/" | "%" => {
            let operator = if operator == "/" { "/" } else { "%" };
            let divisors = [(b.0, b.1.min(-1)), (b.0.max(1), b.1)];
            let by_zero = (b.0 <= 0 && b.1 >= 0).then_some((0, 0));
            let range = divisors
               .into_iter()
               .filter(|divisor| divisor.0 <= divisor.1)
               .map(|divisor| division(operator, a, divisor))
               .chain(by_zero)
               .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
               .unwrap_or_default();
            (range, if operator == "/" { "quotient" } else { "remainder" })
         }
         "<<" | ">>" => {
            let counts = (shift_count(b.0).into(), shift_count(b.1).into());
            let is_left = operator == "<<";
            let shifted = |a: i128, count: i128| if is_left { a << count } else { a >> count };
            (corners(a, counts, shifted), "shift")
         }
         "+" => (corners(a, b, |a, b| a + b), "sum"),
         "-" => (corners(a, b, |a, b| a - b), "difference"),
         "*" => (corners(a, b, |a, b| a * b), "product"),
         _ => return None,
      };
      Some(self.saturated(node, range, what))
   }

   /// A range kept within 32 bits, with a warning when it was not.
   fn saturated(&mut self, node: &Json, range: WideRange, what: &str) -> Range {
      let (low, high) = range;

      if low < INT32_MIN.into() || high > INT32_MAX.into() {
         let message = format!("{what} can reach [{low}, {high}] and saturate at the int32 limits");
         self.warn("saturation", node, message);
      }

      (saturate(low), saturate(high))
   }

   /// The values a function can have.
   fn call_range(&mut self, node: &Json) -> Option<Range> {
      let name = node.text("call")?;

      if matches!(name, "chance" | "is_foe" | "is_ally" | "odds") {
         return Some(BOOL);
      }

      let (fewest, _) = function(name)?;
      let ranges: Vec<Option<Range>> = node
         .entries("args")
         .iter()
         .map(|argument| self.range_of(argument))
         .collect();
      let ranges: Vec<Range> = ranges.into_iter().collect::<Option<_>>()?;
      let first = *ranges.first()?;

      if name == "pick" {
         return ranges[1..]
            .iter()
            .copied()
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
      }

      if name == "rand" {
         return Some((0, (first.1.saturating_sub(1)).max(0)));
      }

      if ranges.len() != fewest {
         return None;
      }

      match name {
         "between" => return Some((first.0, first.0.max(ranges[1].1))),
         "scale" => {
            let range = corners(first, ranges[1], scaled);
            return Some(self.saturated(node, range, "scale"));
         }
         _ => {}
      }

      let make = |values: Vec<Expression>| Expression::Call(name.to_string(), values);
      let range = formula_range(make, &ranges).unwrap_or_else(|| {
         let (low, high) = (i128::from(first.0), i128::from(first.1));
         (-high, high.max(-low))
      });
      Some(self.saturated(node, range, "abs"))
   }
}

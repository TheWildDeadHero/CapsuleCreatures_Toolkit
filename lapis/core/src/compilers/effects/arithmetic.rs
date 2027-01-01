//! The engine's arithmetic: every result stays within 32 bits.

use super::references::{INT32_MAX, INT32_MIN};

/// Fraction bits of a factor.
const Q8_SHIFT: u32 = 8;

/// A factor of 1.
pub(super) const Q8_ONE: i64 = 1 << Q8_SHIFT;

/// Most bits a value is shifted by.
const MAX_SHIFT: i64 = 31;

/// Digits of a fraction that can change its rounding.
const FRACTION_DIGITS: usize = 30;

/// Base of decimals.
const DECIMAL: u128 = 10;

/// Operators whose value is 0 or 1.
pub const COMPARISONS: [&str; 6] = ["==", "!=", "<", "<=", ">", ">="];

/// A value kept within 32 bits.
pub(super) fn saturate(value: i128) -> i64 {
   value.clamp(INT32_MIN.into(), INT32_MAX.into()) as i64
}

/// A value times a factor.
pub(super) fn scale(value: i64, factor: i64) -> i64 {
   saturate(scaled(value.into(), factor.into()))
}

/// A value times a factor, not kept within 32 bits.
pub(super) fn scaled(value: i128, factor: i128) -> i128 {
   value.saturating_mul(factor) >> Q8_SHIFT
}

/// How far a shift by this value goes.
pub(super) fn shift_count(count: i64) -> u32 {
   count.clamp(0, MAX_SHIFT) as u32
}

/// The value of an operator, or nothing for one that does not exist.
pub(super) fn binary(operator: &str, a: i64, b: i64) -> Option<i64> {
   let (wide_a, wide_b) = (i128::from(a), i128::from(b));
   Some(match operator {
      "+" => saturate(wide_a + wide_b),
      "-" => saturate(wide_a - wide_b),
      "*" => saturate(wide_a * wide_b),
      "/" => wide_a.checked_div(wide_b).map_or(0, saturate),
      "%" => wide_a.checked_rem(wide_b).map_or(0, saturate),
      "<<" => saturate(wide_a << shift_count(b)),
      ">>" => a >> shift_count(b),
      "==" => (a == b).into(),
      "!=" => (a != b).into(),
      "<" => (a < b).into(),
      "<=" => (a <= b).into(),
      ">" => (a > b).into(),
      ">=" => (a >= b).into(),
      _ => return None,
   })
}

/// A decimal such as `1.5` as a factor, rounded to the nearest.
pub(super) fn decimal_factor(text: &str) -> i64 {
   let (negative, text) = match text.strip_prefix('-') {
      Some(rest) => (true, rest),
      None => (false, text),
   };
   let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
   let whole = whole.parse::<i64>().unwrap_or(i64::MAX);
   let digits: String = fraction.chars().take(FRACTION_DIGITS).collect();
   let unit = DECIMAL.pow(digits.len() as u32);
   let parts = digits.parse::<u128>().unwrap_or_default() * Q8_ONE as u128;
   // Half a step more, then down: rounds to the nearest.
   let fraction = (parts * 2 + unit) / (unit * 2);
   let factor = whole.saturating_mul(Q8_ONE).saturating_add(fraction as i64);

   if negative { -factor } else { factor }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn decimals_round_to_the_nearest_factor() {
      assert_eq!(decimal_factor("1.5"), 384);
      assert_eq!(decimal_factor("0.1"), 26);
      assert_eq!(decimal_factor("0.001953125"), 1);
      assert_eq!(decimal_factor("-1.5"), -384);
   }

   #[test]
   fn division_by_zero_gives_zero() {
      assert_eq!(binary("/", 7, 0), Some(0));
      assert_eq!(binary("%", 7, 0), Some(0));
      assert_eq!(binary("/", -7, 2), Some(-3));
      assert_eq!(binary("*", INT32_MAX, 2), Some(INT32_MAX));
   }
}

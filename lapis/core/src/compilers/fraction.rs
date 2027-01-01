//! Exact fractions, and how manifests write them: 3, 0.5, "1/2" or "50%".

use std::cmp::Ordering;

use super::manifests::shown;
use crate::error::Outcome;
use crate::json::Json;
use crate::python_text::stripped;
use crate::refuse;

/// Largest denominator a decimal number is read with.
const DECIMAL_LIMIT: i128 = 65535;

/// The denominator of a percentage.
const PERCENT: i128 = 100;

/// Bits of a decimal number's fraction beyond which it counts as 0 (it is far below one part of the limit).
const MOST_FRACTION_BITS: i32 = 100;

/// Bits of the whole part of a decimal number.
const MANTISSA_BITS: i32 = 52;

/// A number as a fraction in its lowest terms; the denominator is above 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
   /// The numerator.
   pub over: i128,
   /// The denominator.
   pub under: i128,
}

fn common_divisor(a: i128, b: i128) -> i128 {
   if b == 0 { a.abs() } else { common_divisor(b, a % b) }
}

impl Fraction {
   /// None of it.
   pub const ZERO: Self = Self { over: 0, under: 1 };

   /// All of it.
   pub const ONE: Self = Self { over: 1, under: 1 };

   /// A fraction in its lowest terms. The denominator must not be 0.
   pub fn new(over: i128, under: i128) -> Self {
      let shared = common_divisor(over, under).max(1) * under.signum();
      Self {
         over: over / shared,
         under: under / shared,
      }
   }

   /// The closest fraction to a decimal number whose denominator is at most `limit`.
   pub fn near(value: f64, limit: i128) -> Self {
      let bits = value.abs().to_bits();
      let exponent = ((bits >> MANTISSA_BITS) as i32 - 1075).max(-1074);
      let hidden = if value.abs() < f64::MIN_POSITIVE {
         0
      } else {
         1i128 << MANTISSA_BITS
      };
      let mantissa = i128::from(bits & ((1 << MANTISSA_BITS) - 1)) | hidden;
      let sign = if value < 0.0 { -1 } else { 1 };

      if exponent >= 0 {
         let shift = exponent.min(i128::BITS as i32 - MANTISSA_BITS - 3);
         return Self::new(sign * (mantissa << shift), 1);
      }

      let lowest_bit = mantissa.trailing_zeros().min(exponent.unsigned_abs());

      if exponent.abs() - lowest_bit as i32 > MOST_FRACTION_BITS {
         return Self::ZERO;
      }

      let exact = Self::new(
         mantissa >> lowest_bit,
         1 << (exponent.unsigned_abs() - lowest_bit),
      );
      let found = exact.limited(limit);
      Self::new(sign * found.over, found.under)
   }

   /// The closest fraction whose denominator is at most `limit` (by continued fractions).
   pub fn limited(self, limit: i128) -> Self {
      if self.under <= limit {
         return self;
      }

      let (mut p0, mut q0, mut p1, mut q1) = (0, 1, 1, 0);
      let (mut n, mut d) = (self.over, self.under);

      loop {
         let whole = n.div_euclid(d);
         let next = q0 + whole * q1;

         if next > limit {
            break;
         }

         (p0, q0, p1, q1) = (p1, q1, p0 + whole * p1, next);
         (n, d) = (d, n - whole * d);
      }

      let steps = (limit - q0) / q1;
      let low = Self::new(p0 + steps * p1, q0 + steps * q1);
      let high = Self::new(p1, q1);

      // The one after the last step wins a tie.
      if 2 * d * (q0 + steps * q1) <= self.under {
         high
      } else {
         low
      }
   }

   /// Reads a manifest's number.
   pub fn read(value: Option<&Json>, at: &str) -> Outcome<Self> {
      let found = match value {
         Some(Json::Bool(_)) => refuse!("{at}: expected a number"),
         Some(Json::Text(text)) => match Self::read_text(text) {
            Some(found) => found,
            None => refuse!(
               "{at}: expected a number like 3, 0.5, \"1/2\" or \"50%\", got {}",
               shown(value)
            ),
         },
         Some(Json::Decimal(number)) => Self::near(*number, DECIMAL_LIMIT),
         _ => match value.and_then(Json::as_integer) {
            Some(whole) => Self::new(whole.into(), 1),
            None => refuse!("{at}: expected a number, got {}", shown(value)),
         },
      };

      if found.over < 0 {
         refuse!("{at}: must not be negative");
      }

      Ok(found)
   }

   /// Reads "1/2", "50%" or "12.5%".
   pub fn read_text(text: &str) -> Option<Self> {
      let digits = |text: &str| {
         let is_number = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
         if is_number {
            text.parse::<i128>().ok()
         } else {
            None
         }
      };

      if let Some((over, under)) = text.split_once('/') {
         let under = digits(stripped(under)).filter(|under| *under > 0)?;
         return Some(Self::new(digits(stripped(over))?, under));
      }

      let number = stripped(stripped(text).strip_suffix('%')?);
      let (whole, part) = number.split_once('.').unwrap_or((number, "0"));
      let scale = 10i128.checked_pow(u32::try_from(part.len()).ok()?)?;
      let value = digits(whole)?.checked_mul(scale)?.checked_add(digits(part)?)?;
      Some(Self::new(value, scale.checked_mul(PERCENT)?))
   }
}

impl PartialOrd for Fraction {
   fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
      Some(self.cmp(other))
   }
}

impl Ord for Fraction {
   fn cmp(&self, other: &Self) -> Ordering {
      (self.over * other.under).cmp(&(other.over * self.under))
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_what_manifests_write() {
      assert_eq!(Fraction::read_text(" 2 / 4 "), Some(Fraction::new(1, 2)));
      assert_eq!(Fraction::read_text("12.5%"), Some(Fraction::new(1, 8)));
      assert_eq!(Fraction::read_text("1/0"), None);
      assert_eq!(Fraction::near(0.2, DECIMAL_LIMIT), Fraction::new(1, 5));
      assert_eq!(Fraction::near(0.333_333, DECIMAL_LIMIT), Fraction::new(1, 3));
      assert_eq!(Fraction::near(3.0, DECIMAL_LIMIT), Fraction::new(3, 1));
      assert_eq!(Fraction::near(1e-300, DECIMAL_LIMIT), Fraction::ZERO);
   }
}

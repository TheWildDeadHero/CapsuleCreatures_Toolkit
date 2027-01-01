//! Calendar versions of plugins and what a plugin requires of them: YYYY.MM.DD.MMMM, a UTC date and the minutes since
//! midnight, always with leading zeros.

use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text::{is_space, stripped};
use crate::refuse;

/// The digits of a version's parts.
const DIGITS: [usize; 4] = [4, 2, 2, 4];

/// The last minute of a day.
const LAST_MINUTE: u32 = 1439;

/// Days of the months in a year that is no leap year.
const MONTH_DAYS: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// The place of February in [`MONTH_DAYS`].
const FEBRUARY: usize = 1;

/// The comparisons a requirement can make, longer signs first.
const SIGNS: [&str; 5] = [">=", "<=", "==", ">", "<"];

/// A version: year, month, day and minutes.
type Version = [u32; 4];

fn days_of(year: u32, month: u32) -> Option<u32> {
   let at = usize::try_from(month).ok()?.checked_sub(1)?;
   let days = *MONTH_DAYS.get(at)?;
   let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
   Some(days + u32::from(at == FEBRUARY && is_leap))
}

/// The parts of a version as written.
fn parts_of(text: &str) -> Option<Version> {
   let parts: Vec<&str> = text.split('.').collect();
   let fits =
      |(part, digits): (&&str, &usize)| part.len() == *digits && part.bytes().all(|c| c.is_ascii_digit());

   if parts.len() != DIGITS.len() || !parts.iter().zip(&DIGITS).all(fits) {
      return None;
   }

   let mut version = Version::default();

   for (number, part) in version.iter_mut().zip(parts) {
      *number = part.parse().ok()?;
   }

   Some(version)
}

fn read(shown: &str, text: Option<&str>) -> Outcome<Version> {
   let Some(version) = text.and_then(parts_of) else {
      refuse!("version {shown} must be zero-padded YYYY.MM.DD.MMMM (UTC date, minutes since 00:00)");
   };
   let [year, month, day, minute] = version;
   let is_real =
      year > 0 && days_of(year, month).is_some_and(|days| (1..=days).contains(&day)) && minute <= LAST_MINUTE;

   if !is_real {
      refuse!("version {shown} is not a real UTC date and minute");
   }

   Ok(version)
}

/// Checks a plugin's version.
pub fn check(version: Option<&Json>) -> Outcome<()> {
   let shown = version.map_or("None".to_string(), repr);
   read(&shown, version.and_then(Json::as_text)).map(|_| ())
}

/// Whether a version meets a requirement: comparisons with commas between them, ">=2026.10.01.0000,
/// <2027.01.01.0000".
pub fn satisfies(version: &str, requirement: &str) -> Outcome<bool> {
   let own = read(&repr_text(version), Some(version))?;

   for clause in requirement.split(',') {
      let clause = stripped(clause);
      let sign = SIGNS.into_iter().find(|sign| clause.starts_with(sign));
      let other = sign.map(|sign| stripped(&clause[sign.len()..]));
      let (Some(sign), Some(other)) = (
         sign,
         other.filter(|other| !other.is_empty() && !other.contains(is_space)),
      ) else {
         refuse!(
            "requirement {}: each clause is an operator and a version",
            repr_text(requirement)
         );
      };
      let other = read(&repr_text(other), Some(other))?;
      let is_met = match sign {
         ">=" => own >= other,
         "<=" => own <= other,
         "==" => own == other,
         ">" => own > other,
         _ => own < other,
      };

      if !is_met {
         return Ok(false);
      }
   }

   Ok(true)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn a_requirement_can_have_several_parts() {
      let within = |version| satisfies(version, ">=2026.10.01.0000, <2027.01.01.0000").unwrap();
      assert!(within("2026.12.31.1439"));
      assert!(!within("2026.09.30.1439"));
      assert!(!within("2027.01.01.0000"));
   }

   #[test]
   fn a_version_is_a_real_day() {
      assert!(check(Some(&"2024.02.29.0000".into())).is_ok());
      assert!(check(Some(&"2026.02.29.0000".into())).is_err());
      assert!(check(Some(&"2026.2.3.0000".into())).is_err());
   }
}

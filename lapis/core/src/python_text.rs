//! Text read by Python's rules, where users can see the difference: which texts count as numbers, where lines end
//! and which characters are space.

/// Base of plain numbers.
pub const DECIMAL: u32 = 10;

/// The base that means "as the number's prefix says".
pub const BY_PREFIX: u32 = 0;

/// Prefixes that name a number's base.
const PREFIXES: [(&str, u32); 3] = [("0x", 16), ("0o", 8), ("0b", 2)];

/// Whether a character counts as space.
pub fn is_space(c: char) -> bool {
   c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// A text without the space around it.
pub fn stripped(text: &str) -> &str {
   text.trim_matches(is_space)
}

/// The words of a text, parted by runs of space.
pub fn words(text: &str) -> Vec<&str> {
   text.split(is_space).filter(|word| !word.is_empty()).collect()
}

/// A text whose line ends are all "\n", as Python reads text files.
pub fn plain_line_ends(text: &str) -> String {
   text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The lines of a text, without their ends. An end after the last line begins no new one.
pub fn lines(text: &str) -> Vec<&str> {
   let ends_line = |c: char| {
      matches!(
         c,
         '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
      )
   };
   let mut found = Vec::new();
   let mut rest = text;

   while let Some(at) = rest.find(ends_line) {
      found.push(&rest[..at]);
      let end = &rest[at..];
      let length = if end.starts_with("\r\n") {
         "\r\n".len()
      } else {
         end.chars().next().map_or(0, char::len_utf8)
      };
      rest = &end[length..];
   }

   if !rest.is_empty() {
      found.push(rest);
   }

   found
}

/// A number with or without a fraction or an exponent, "inf" and "nan" included. Space around it and single
/// underscores between digits are allowed.
pub fn decimal_number(text: &str) -> Option<f64> {
   let text = stripped(text);
   let bytes = text.as_bytes();
   let is_digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
   let is_misplaced = |at: usize| bytes[at] == b'_' && (at == 0 || !is_digit(at - 1) || !is_digit(at + 1));

   if (0..bytes.len()).any(is_misplaced) {
      return None;
   }

   text.replace('_', "").parse().ok()
}

/// A whole number written in a base, or in the base its prefix names ([`BY_PREFIX`]). Space around it, a sign and
/// single underscores between digits are allowed. Nothing for a text that is no number, or one far too large.
pub fn whole_number(text: &str, base: u32) -> Option<i128> {
   let text = stripped(text);
   let (negative, digits) = match text.strip_prefix(['-', '+']) {
      Some(rest) => (text.starts_with('-'), rest),
      None => (false, text),
   };
   let lower = digits.to_ascii_lowercase();
   let prefixed = PREFIXES.iter().find_map(|&(prefix, own)| {
      let rest = lower
         .strip_prefix(prefix)
         .filter(|_| base == own || base == BY_PREFIX)?;

      // One underscore may follow the prefix.
      Some((rest.strip_prefix('_').unwrap_or(rest), own))
   });
   let (digits, base) = match prefixed {
      Some(found) => found,
      None if base == BY_PREFIX => {
         // "010" is refused: it could be meant as a base 8 number. Zeros alone are fine.
         let is_zero = digits.chars().all(|c| matches!(c, '0' | '_'));

         if digits.starts_with('0') && !is_zero {
            return None;
         }

         (digits, DECIMAL)
      }
      None => (digits, base),
   };

   if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
      return None;
   }

   let mut value: i128 = 0;

   for c in digits.chars().filter(|&c| c != '_') {
      value = value
         .checked_mul(base.into())?
         .checked_add(c.to_digit(base)?.into())?;
   }

   Some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_numbers_as_python_does() {
      const HEX: u32 = 16;
      assert_eq!(whole_number(" 0x4_1 ", HEX), Some(0x41));
      assert_eq!(whole_number("41", HEX), Some(0x41));
      assert_eq!(whole_number("0x", HEX), None);
      assert_eq!(whole_number("-0b11", BY_PREFIX), Some(-3));
      assert_eq!(whole_number("010", BY_PREFIX), None);
      assert_eq!(whole_number("00", BY_PREFIX), Some(0));
      assert_eq!(whole_number("1__0", DECIMAL), None);
   }

   #[test]
   fn parts_lines_as_python_does() {
      assert_eq!(lines("a\r\nb\n\nc\u{2028}"), ["a", "b", "", "c"]);
      assert_eq!(words(" a \u{1c}b\n"), ["a", "b"]);
   }
}

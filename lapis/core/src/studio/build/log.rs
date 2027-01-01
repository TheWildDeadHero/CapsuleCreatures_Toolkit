//! What a build printed.

use std::collections::VecDeque;

use crate::studio::form::{Row, Tone};

/// Lines the log keeps; older ones are dropped.
const KEPT_LINES: usize = 20_000;

/// Lines the page shows; the others are in a copy of the log.
const SHOWN_LINES: usize = 5_000;

/// What makes a line an error or a warning: compilers write these words after the place.
const PROBLEM_WORDS: [&str; 4] = ["error:", "Error:", "FAILED:", "undefined reference"];
const WARNING_WORDS: [&str; 2] = ["warning:", "Warning:"];

/// The lines of a build.
#[derive(Debug, Default)]
pub struct BuildLog {
   lines: VecDeque<String>,
   /// Lines that are no longer kept.
   dropped: usize,
}

fn tone_of(line: &str) -> Tone {
   let has = |words: &[&str]| words.iter().any(|word| line.contains(word));

   if has(&PROBLEM_WORDS) {
      Tone::Problem
   } else if has(&WARNING_WORDS) {
      Tone::Warning
   } else {
      Tone::Plain
   }
}

impl BuildLog {
   /// Adds a line.
   pub fn add(&mut self, line: impl Into<String>) {
      self.lines.push_back(line.into());

      if self.lines.len() > KEPT_LINES {
         self.lines.pop_front();
         self.dropped += 1;
      }
   }

   /// Forgets every line.
   pub fn clear(&mut self) {
      self.dropped += self.lines.len();
      self.lines.clear();
   }

   /// Whether there is no line.
   pub fn is_empty(&self) -> bool {
      self.lines.is_empty()
   }

   /// Every line kept.
   pub fn lines(&self) -> impl Iterator<Item = &str> {
      self.lines.iter().map(String::as_str)
   }

   /// The last lines as rows. A line keeps its key while others are added.
   pub fn rows(&self) -> Vec<Row> {
      let hidden = self.hidden();
      let shown = self.lines.iter().enumerate().skip(hidden);
      shown
         .map(|(at, line)| Row::new((self.dropped + at).to_string(), [line.as_str()]).toned(tone_of(line)))
         .collect()
   }

   /// How many of the kept lines the rows leave out.
   pub fn hidden(&self) -> usize {
      self.lines.len().saturating_sub(SHOWN_LINES)
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn old_lines_go_and_rows_keep_their_keys() {
      let mut log = BuildLog::default();
      log.add("a.cpp:3: error: no");
      assert_eq!(log.rows()[0].tone, Tone::Problem);
      (0..KEPT_LINES).for_each(|number| log.add(number.to_string()));
      assert_eq!(log.lines().next(), Some("0"));
      let rows = log.rows();
      assert_eq!(
         (rows.len(), log.hidden()),
         (SHOWN_LINES, KEPT_LINES - SHOWN_LINES)
      );
      let last = rows.last().expect("a row");
      assert_eq!((last.key.as_str(), last.cells[0].as_str()), ("20000", "19999"));
      log.clear();
      log.add("again");
      assert_eq!(log.rows()[0].key, "20001");
   }
}

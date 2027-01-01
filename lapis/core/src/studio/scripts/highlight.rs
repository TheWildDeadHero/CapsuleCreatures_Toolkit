//! Colors of a script source.

use std::collections::HashSet;

use crate::compilers::script::diagnostics::{Diagnostic, Severity};
use crate::scripts::completion::route_help;
use crate::studio::form::{Mark, MarkStyle};

/// Words that are colored as names of types and lifetimes.
const TYPE_WORDS: [&str; 11] = [
   "u8",
   "u16",
   "u32",
   "permanent",
   "daily",
   "area",
   "map",
   "yes",
   "no",
   "true",
   "false",
];

fn is_word_part(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

/// Characters from a place on for which something holds.
fn run(text: &[char], from: usize, belongs: impl Fn(char) -> bool) -> usize {
   text[from..].iter().take_while(|c| belongs(**c)).count()
}

/// The length of a text in quotes; nothing when its line ends before it does.
fn quoted_length(text: &[char]) -> Option<usize> {
   let mut at = 1;

   while let Some(c) = text.get(at) {
      match c {
         '"' => return Some(at + 1),
         '\\' => at += 2,
         '\n' => return None,
         _ => at += 1,
      }
   }

   None
}

/// The length of a comment at the start of a text; nothing without one.
fn comment_length(text: &[char]) -> Option<usize> {
   match text {
      ['/', '/', ..] => Some(run(text, 0, |c| c != '\n')),
      ['/', '*', rest @ ..] => {
         let end = rest.windows(2).position(|pair| pair == ['*', '/']);
         Some(end.map_or(text.len(), |end| end + "/**/".len()))
      }
      _ => None,
   }
}

/// The length of what follows the ":" of a reference such as `text:"a b"` or `se:door`; nothing when nothing does.
fn reference_length(text: &[char]) -> Option<usize> {
   let rest = text.strip_prefix(&[':'])?;
   let length = match rest.first()? {
      '"' => quoted_length(rest)?,
      c if c.is_ascii_alphanumeric() || *c == '_' => {
         run(rest, 0, |c| c.is_ascii_alphanumeric() || "_.'-".contains(c))
      }
      _ => return None,
   };
   Some(1 + length)
}

fn is_number(word: &str) -> bool {
   let digits = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X"));
   match digits {
      Some(digits) => !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_hexdigit()),
      None => word.bytes().all(|c| c.is_ascii_digit()),
   }
}

/// The colored parts of a source: keywords (with what a route's steps do), references, texts, numbers and comments.
pub fn marks_of(source: &str, keywords: &HashSet<String>) -> Vec<Mark> {
   let text: Vec<char> = source.chars().collect();
   let bytes: Vec<usize> = source.char_indices().map(|(at, _)| at).collect();
   let help = route_help(source);
   let mut marks = Vec::new();
   let mut at = 0;

   while at < text.len() {
      let c = text[at];
      let mut tip = String::new();
      let (length, style) = if let Some(length) = comment_length(&text[at..]) {
         (length, Some(MarkStyle::Comment))
      } else if c == '"' {
         let length = quoted_length(&text[at..]);
         (length.unwrap_or(1), length.map(|_| MarkStyle::Text))
      } else if is_word_part(c) {
         let length = run(&text, at, is_word_part);
         let word: String = text[at..at + length].iter().collect();

         if let Some(name) = reference_length(&text[at + length..]).filter(|_| !c.is_ascii_digit()) {
            (length + name, Some(MarkStyle::Name))
         } else if is_number(&word) {
            (length, Some(MarkStyle::Number))
         } else if TYPE_WORDS.contains(&word.as_str()) {
            (length, Some(MarkStyle::Name))
         } else {
            tip = help.get(&bytes[at]).cloned().unwrap_or_default();
            (length, keywords.contains(&word).then_some(MarkStyle::Keyword))
         }
      } else {
         (1, None)
      };

      if let Some(style) = style {
         marks.push(Mark {
            start: at,
            length,
            style,
            tip,
         });
      }

      at += length;
   }

   marks
}

/// The place of something a compiler reports, in characters: from a line and a column, both from 1, to the end of its
/// word, or of its line.
pub fn reported_part(text: &[char], line: usize, column: usize) -> Option<(usize, usize)> {
   let breaks = text.iter().enumerate().filter(|(_, c)| **c == '\n');
   let mut starts = std::iter::once(0).chain(breaks.map(|(at, _)| at + 1));
   let line = starts.nth(line.checked_sub(1)?)?;
   let line_end = line + run(text, line, |c| c != '\n');
   let start = (line + column.saturating_sub(1)).min(line_end);
   let word = run(text, start, is_word_part);
   Some((start, if word == 0 { line_end - start } else { word }))
}

/// The parts of a source the compiler reports: from each place to the end of its word, or of its line.
pub fn problem_marks<'a>(source: &str, found: impl IntoIterator<Item = &'a Diagnostic>) -> Vec<Mark> {
   let text: Vec<char> = source.chars().collect();
   let mark = |problem: &Diagnostic| {
      let (start, length) = reported_part(&text, problem.place.line, problem.place.column)?;
      Some(Mark {
         start,
         length,
         style: if problem.severity == Severity::Error {
            MarkStyle::Problem
         } else {
            MarkStyle::Warning
         },
         tip: problem.message.clone(),
      })
   };
   found.into_iter().filter_map(mark).collect()
}

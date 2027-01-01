//! Expressions of the ruleset and of the effect logic as one line of colored code: what their parts are, what can
//! stand at the cursor, and what is typed but not right yet.

use crate::battle::expressions::{ExpressionNames, PartKind, parts, precedence_text};
use crate::compilers::ruleset::contract::SHIFT_MAX;
use crate::studio::form::{Element, Kind, Mark, MarkStyle};
use crate::studio::page::Completion;

/// An expression the user types. What is not right yet stays here until it is, so nothing typed is lost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
   /// What the expression belongs to.
   place: String,
   text: String,
}

impl Draft {
   /// The text typed for a place.
   pub fn new(place: impl Into<String>, text: impl Into<String>) -> Self {
      Self {
         place: place.into(),
         text: text.into(),
      }
   }

   /// The text to show for a place whose expression is `stored`: what was typed, while it says the same or is not
   /// stored because something is `wrong` with it.
   pub fn shown<'a>(&'a self, place: &str, stored: &'a str, wrong: impl Fn(&str) -> bool) -> &'a str {
      let is_own = self.place == place && (self.text.trim() == stored || wrong(self.text.trim()));
      if is_own { &self.text } else { stored }
   }
}

/// How the operators bind, as help.
pub fn precedence_tip() -> String {
   format!(
      "Operators, loosest first: {}\nThe bit operators & | ^ and the shifts << >> bind tighter than the comparisons \
       (a & MASK == 0 reads as (a & MASK) == 0); a shift amount stays within 0-{SHIFT_MAX}.",
      precedence_text()
   )
}

fn style_of(kind: PartKind) -> Option<MarkStyle> {
   match kind {
      PartKind::Number => Some(MarkStyle::Number),
      PartKind::Input | PartKind::SpeciesField => Some(MarkStyle::Name),
      PartKind::Constant => Some(MarkStyle::Text),
      PartKind::Function | PartKind::BitOperator => Some(MarkStyle::Keyword),
      PartKind::Operator => None,
      PartKind::Unknown | PartKind::Invalid => Some(MarkStyle::Problem),
   }
}

fn tip_of(kind: PartKind, word: &str) -> String {
   match kind {
      PartKind::Unknown => format!("Unknown here: {word}"),
      PartKind::Invalid => "Not part of an expression".to_string(),
      PartKind::BitOperator => "Binds tighter than the comparisons".to_string(),
      _ => String::new(),
   }
}

/// The colored parts of a ruleset expression.
pub fn expression_marks(text: &str, names: Option<&ExpressionNames>) -> Vec<Mark> {
   let parts = parts(text, names).into_iter();
   let mark = parts.filter_map(|part| {
      let word = &text[part.range.clone()];
      Some(Mark {
         start: text[..part.range.start].chars().count(),
         length: word.chars().count(),
         style: style_of(part.kind)?,
         tip: tip_of(part.kind, word),
      })
   });
   mark.collect()
}

/// One line of code.
pub fn code_line(id: &str, label: &str, text: &str, marks: Vec<Mark>) -> Element {
   Element {
      is_single: true,
      marks,
      ..Element::new(Kind::Code, id, label)
   }
   .with_value(text)
}

/// A ruleset expression as a line of code.
pub fn expression_line(id: &str, label: &str, text: &str, names: Option<&ExpressionNames>) -> Element {
   let unknown = names.map_or(Vec::new(), |names| names.unknown_in(text));
   let mut tip = precedence_tip();

   if !unknown.is_empty() {
      tip.push_str(&format!("\nUnknown here: {}", unknown.join(", ")));
   }

   code_line(id, label, text, expression_marks(text, names)).with_tip(tip)
}

/// The words that go on from the one before the cursor; a read such as `holder.hp` is one word.
pub fn complete_word<'a>(
   words: impl IntoIterator<Item = &'a String>,
   text: &str,
   cursor: usize,
) -> Completion {
   let before: Vec<char> = text.chars().take(cursor).collect();
   let is_part = |c: &&char| c.is_ascii_alphanumeric() || "_.".contains(**c);
   let run = before.iter().rev().take_while(is_part).count();
   let word = &before[before.len() - run..];
   // A word starts with a letter; what is before it belongs to a number.
   let skipped = word
      .iter()
      .take_while(|c| !c.is_ascii_alphabetic() && **c != '_')
      .count();
   let word: String = word[skipped..].iter().collect::<String>().to_lowercase();

   if word.is_empty() {
      return Completion::default();
   }

   let fitting = words
      .into_iter()
      .filter(|own| own.to_lowercase().starts_with(&word));
   Completion {
      replaced: word.chars().count(),
      words: fitting.map(|own| (own.clone(), String::new())).collect(),
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn completes_reads_and_marks_what_nothing_has() {
      let words = ["holder.hp", "holder.level", "HOLD"].map(str::to_string);
      let completion = complete_word(&words, "1 + holder.h", 12);
      assert_eq!(completion.replaced, 8);
      assert_eq!(completion.words, [("holder.hp".to_string(), String::new())]);
      assert_eq!(complete_word(&words, "1 + hold", 8).words.len(), 3);
      assert!(complete_word(&words, "1 + ", 4).words.is_empty());

      let names = ExpressionNames {
         inputs: vec!["level".to_string()],
         ..ExpressionNames::default()
      };
      let marks = expression_marks("level + 2 & odd", Some(&names));
      let styles: Vec<MarkStyle> = marks.iter().map(|mark| mark.style).collect();
      let expected = [
         MarkStyle::Name,
         MarkStyle::Number,
         MarkStyle::Keyword,
         MarkStyle::Problem,
      ];
      assert_eq!(styles, expected);
      assert_eq!((marks[3].start, marks[3].length), (12, 3));
   }
}

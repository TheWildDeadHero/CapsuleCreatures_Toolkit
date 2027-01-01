//! Effect logic as colored text: its words with what they are, what the compiler reports, and what can be typed.

use std::collections::{BTreeSet, HashMap};

use crate::battle::BattleProject;
use crate::battle::effect_catalog::{
   HookRow, function_catalog, hook_catalog, language_words, reference_catalog,
};
use crate::compilers::effects::references::BATTLER_SUBJECTS;
use crate::compilers::effects::{Diagnostic, Severity};
use crate::studio::form::{Mark, MarkStyle};
use crate::studio::scripts::highlight::reported_part;

/// Shown where the catalog has no value.
const NO_VALUE: &str = "-";

/// Words of expressions that no catalog lists.
const EXPRESSION_WORDS: [&str; 5] = ["and", "or", "not", "true", "false"];

/// Starts a comment, which goes on to the end of its line.
const COMMENT: char = '#';

/// The words of the language with how each looks and what hovering shows.
pub struct EffectWords(HashMap<&'static str, (MarkStyle, String)>);

/// What the catalog says of a hook or a phase, as lines.
pub fn hook_text(hook: &HookRow) -> String {
   let or_none = |text: String| {
      if text.is_empty() {
         NO_VALUE.to_string()
      } else {
         text
      }
   };
   let mut lines = vec![
      hook.binds.to_string(),
      match hook.value {
         Some((lowest, highest)) => format!("value: {lowest}..{highest}"),
         None => format!("value: {NO_VALUE} (no modify)"),
      },
      format!("verdicts: {}", or_none(hook.results.join(", "))),
      format!(
         "engine draws: {}",
         if hook.draws.is_empty() { "none" } else { hook.draws }
      ),
      format!("may yield / ask: {}", if hook.yields { "yes" } else { "no" }),
   ];

   if hook.per_foe {
      lines.push("per_foe: runs once per foe".to_string());
   }

   lines.push(format!("held by: {}", hook.owners.join(", ")));
   lines.join("\n")
}

impl Default for EffectWords {
   fn default() -> Self {
      let words = language_words();
      let mut known = HashMap::new();
      // A word of two kinds looks like the later one.
      let plain = [
         (words.context, MarkStyle::Name),
         (words.hooks, MarkStyle::Name),
         (words.primitives, MarkStyle::Name),
         (words.functions, MarkStyle::Name),
         (words.keywords, MarkStyle::Keyword),
         (words.modes, MarkStyle::Keyword),
         (words.owners, MarkStyle::Keyword),
      ];

      for (words, style) in plain {
         known.extend(words.into_iter().map(|word| (word, (style, String::new()))));
      }

      let hooks = hook_catalog(None).unwrap_or_default();
      let hooks = hooks.iter().map(|hook| (hook.name, hook_text(hook)));
      let functions = function_catalog().into_iter();
      let functions = functions.map(|own| (own.name, format!("{}: {}", own.signature, own.help)));

      for (word, text) in hooks.chain(functions) {
         if let Some((MarkStyle::Name, tip)) = known.get_mut(word) {
            *tip = text;
         }
      }

      Self(known)
   }
}

fn is_word_part(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

fn is_number(word: &str) -> bool {
   let digits = word.strip_prefix("0x").or_else(|| word.strip_prefix("0X"));
   match digits {
      Some(digits) => !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_hexdigit()),
      None => word.bytes().all(|c| c.is_ascii_digit()),
   }
}

/// The length of a text in quotes, or of the rest of its line when it does not end there.
fn quoted_length(text: &[char]) -> usize {
   let mut at = 1;

   while let Some(c) = text.get(at) {
      match c {
         '"' => return at + 1,
         '\n' => return at,
         '\\' => at += 2,
         _ => at += 1,
      }
   }

   text.len()
}

impl EffectWords {
   /// The colored parts of a text.
   pub fn marks(&self, source: &str) -> Vec<Mark> {
      let text: Vec<char> = source.chars().collect();
      let run = |from: usize, belongs: fn(char) -> bool| {
         let rest = text[from..].iter();
         rest.take_while(|c| belongs(**c)).count()
      };
      let mut marks = Vec::new();
      let mut at = 0;

      while at < text.len() {
         let c = text[at];
         let (length, style, tip) = match c {
            COMMENT => (run(at, |c| c != '\n'), Some(MarkStyle::Comment), ""),
            '"' => (quoted_length(&text[at..]), Some(MarkStyle::Text), ""),
            _ if is_word_part(c) => {
               let length = run(at, is_word_part);
               let word: String = text[at..at + length].iter().collect();

               match self.0.get(word.as_str()) {
                  Some((style, tip)) => (length, Some(*style), tip.as_str()),
                  None => (length, is_number(&word).then_some(MarkStyle::Number), ""),
               }
            }
            _ => (1, None, ""),
         };

         if let Some(style) = style {
            marks.push(Mark {
               start: at,
               length,
               style,
               tip: tip.to_string(),
            });
         }

         at += length;
      }

      marks
   }
}

/// The parts of a source the compiler reports.
pub fn reported_marks<'a>(source: &str, found: impl IntoIterator<Item = &'a Diagnostic>) -> Vec<Mark> {
   let text: Vec<char> = source.chars().collect();
   let mark = |own: &Diagnostic| {
      let line = usize::try_from(own.line).ok()?;
      let column = usize::try_from(own.column).unwrap_or(1);
      let (start, length) = reported_part(&text, line, column)?;
      Some(Mark {
         start,
         length,
         style: match own.severity {
            Severity::Error => MarkStyle::Problem,
            Severity::Warning => MarkStyle::Warning,
         },
         tip: own.message.clone(),
      })
   };
   found.into_iter().filter_map(mark).collect()
}

/// What an expression can name: words, reads such as `holder.hp`, functions and the battle's names.
pub fn completion_words(project: &BattleProject) -> Vec<String> {
   let words = language_words();
   let plain = words.context.into_iter().chain(words.functions);
   let mut found: BTreeSet<String> = plain.chain(EXPRESSION_WORDS).map(str::to_string).collect();

   for (group, references) in reference_catalog() {
      let subjects: &[&str] = match group {
         "battler" => &BATTLER_SUBJECTS,
         "move" => &["move"],
         "field" => &["field"],
         _ => continue,
      };

      for subject in subjects {
         found.extend(references.iter().map(|own| format!("{subject}.{}", own.name)));
      }
   }

   let is_word = |name: &String| {
      let starts = name
         .chars()
         .next()
         .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
      starts && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
   };
   let names = project.logic_name_lists().into_values().flatten();
   found.extend(names.filter(is_word));
   found.into_iter().collect()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn words_texts_and_comments_are_marked() {
      let source = "move \"tackle\" { # if\n  on hit { damage 0x1F; } }";
      let marks = EffectWords::default().marks(source);
      let at = |word: &str| {
         let start = source.find(word).expect("it is there");
         marks
            .iter()
            .find(|mark| mark.start == start)
            .map(|mark| mark.style)
      };
      assert_eq!(at("move"), Some(MarkStyle::Keyword));
      assert_eq!(at("\"tackle\""), Some(MarkStyle::Text));
      assert_eq!(at("# if"), Some(MarkStyle::Comment));
      assert_eq!(at("if"), None);
      assert_eq!(at("0x1F"), Some(MarkStyle::Number));
      assert_eq!(at("hit"), Some(MarkStyle::Name));
   }
}

//! The formula language as an editor shows it: what each part of an expression is, the names it can use, and what is
//! wrong with it.

use std::ops::Range;

use super::formulas::{formula_entry, named_formulas};
use super::project::BattleProject;
use crate::compilers::battle::progression::SPECIES_PREFIX;
use crate::compilers::ruleset::contract::{
   BATTLE_CONSTANTS, BIT_OPERATORS, FUNCTIONS, HELPERS, OPTIONAL_PIPELINES, PIPELINES, SHIFT_OPERATORS,
};
use crate::compilers::ruleset::{
   Constants, Names as ParserNames, PRECEDENCE, Token, default_step, first_token, parse_text,
};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The operators before a value.
pub const UNARY_OPERATORS: [&str; 3] = ["-", "!", "~"];

/// The operator that turns every bit over.
const INVERT: &str = "~";

/// Where a problem of an expression is said to be.
const PLACE: &str = "expression";

/// What a part of an expression is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartKind {
   /// A number.
   Number,
   /// A value the expression gets.
   Input,
   /// A field of the species.
   SpeciesField,
   /// A constant.
   Constant,
   /// A function that is called.
   Function,
   /// An operator on bits.
   BitOperator,
   /// Another operator, or punctuation.
   Operator,
   /// A name that nothing has here.
   Unknown,
   /// A character the language does not have.
   Invalid,
}

/// A part of an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
   /// Its bytes in the text.
   pub range: Range<usize>,
   /// What it is.
   pub kind: PartKind,
}

/// The names an expression can use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpressionNames {
   /// The values it gets.
   pub inputs: Vec<String>,
   /// The constants.
   pub constants: Vec<String>,
   /// The functions with how many arguments each takes.
   pub functions: Vec<(String, usize)>,
}

/// The functions of every expression.
pub fn functions() -> Vec<(String, usize)> {
   FUNCTIONS.map(|(name, count)| (name.to_string(), count)).to_vec()
}

/// The operators by how tightly they bind, loosest first, as text.
pub fn precedence_text() -> String {
   let levels = PRECEDENCE
      .iter()
      .map(|level| level.join(" "))
      .chain([UNARY_OPERATORS.join(" ")]);
   levels.collect::<Vec<_>>().join(" ; ")
}

/// Whether an operator works on bits.
fn is_bit_operator(operator: &str) -> bool {
   BIT_OPERATORS.contains(&operator) || SHIFT_OPERATORS.contains(&operator) || operator == INVERT
}

/// The steps of a pipeline: the ruleset's, or those the engine runs without them.
pub fn shown_steps(ruleset: &Json, pipeline: &str) -> Outcome<Vec<Json>> {
   check_pipeline(pipeline)?;

   if let Some(steps) = ruleset.get("pipelines").and_then(|given| given.list(pipeline)) {
      return Ok(steps.clone());
   }

   let missing = OPTIONAL_PIPELINES.iter().find(|(name, _)| *name == pipeline);
   Ok(missing.map_or(Vec::new(), |(_, steps)| steps.iter().map(default_step).collect()))
}

/// Refuses a pipeline the engine does not run.
fn check_pipeline(name: &str) -> Outcome<()> {
   if !PIPELINES.iter().any(|own| own.name == name) {
      refuse!(
         "unknown pipeline {} (pipelines: {})",
         repr_text(name),
         PIPELINES.map(|own| own.name).join(", ")
      );
   }

   Ok(())
}

impl ExpressionNames {
   /// The words to offer while typing.
   pub fn completion_words(&self) -> Vec<String> {
      let functions = self.functions.iter().map(|(name, _)| name);
      let mut words: Vec<String> = Vec::new();

      for word in self.inputs.iter().chain(&self.constants).chain(functions) {
         if !words.contains(word) {
            words.push(word.clone());
         }
      }

      words
   }

   fn kind_of(&self, name: &str, is_called: bool) -> PartKind {
      let has = |names: &[String]| names.iter().any(|own| own == name);

      match () {
         () if is_called && self.functions.iter().any(|(own, _)| own == name) => PartKind::Function,
         () if is_called => PartKind::Unknown,
         () if has(&self.inputs) => input_kind(name),
         () if has(&self.constants) => PartKind::Constant,
         () => PartKind::Unknown,
      }
   }

   /// What is wrong with an expression that uses these names.
   pub fn problem(&self, text: &str) -> Option<String> {
      let constants: Constants = self.constants.iter().map(|name| (name.clone(), 0)).collect();
      let is_own = |(name, _): &&(String, usize)| !FUNCTIONS.iter().any(|(known, _)| known == name);
      let functions: Vec<(String, usize)> = self.functions.iter().filter(is_own).cloned().collect();
      let names = ParserNames {
         inputs: &self.inputs,
         constants: &constants,
         functions: &functions,
      };
      parse_text(text, names, PLACE)
         .err()
         .map(|problem| problem.to_string())
   }

   /// The names of an expression that nothing has, each once.
   pub fn unknown_in(&self, text: &str) -> Vec<String> {
      let mut found: Vec<String> = Vec::new();

      for part in parts(text, Some(self)) {
         let word = &text[part.range];

         if part.kind == PartKind::Unknown && !found.iter().any(|own| own == word) {
            found.push(word.to_string());
         }
      }

      found
   }
}

/// What a value an expression gets is.
fn input_kind(name: &str) -> PartKind {
   if name.starts_with(SPECIES_PREFIX) {
      PartKind::SpeciesField
   } else {
      PartKind::Input
   }
}

/// The parts of an expression; without names every name is taken as one that is there.
pub fn parts(text: &str, names: Option<&ExpressionNames>) -> Vec<Part> {
   let mut parts = Vec::new();
   let mut at = 0;

   while at < text.len() {
      let rest = &text[at..];
      let start = at + rest.len() - rest.trim_start().len();

      if start == text.len() {
         // Line ends after the last space belong to nothing.
         let last_space = rest.rfind(|own: char| own != '\n').map_or(at, |last| {
            at + last + rest[last..].chars().next().map_or(0, char::len_utf8)
         });

         if last_space < text.len() {
            parts.push(Part {
               range: last_space..text.len(),
               kind: PartKind::Invalid,
            });
         }

         break;
      }

      let (length, kind) = first_part(&text[start..], names);
      at = start + length;
      parts.push(Part {
         range: start..at,
         kind,
      });
   }

   parts
}

/// The length and the kind of the part a text starts with.
fn first_part(text: &str, names: Option<&ExpressionNames>) -> (usize, PartKind) {
   let Some((token, length)) = first_token(text) else {
      return (text.chars().next().map_or(0, char::len_utf8), PartKind::Invalid);
   };
   let kind = match token {
      Token::Number(_) => PartKind::Number,
      Token::Operator(operator) if is_bit_operator(operator) => PartKind::BitOperator,
      Token::Operator(_) => PartKind::Operator,
      Token::Name(name) => {
         let is_called = text[length..].trim_start().starts_with('(');

         match names {
            Some(names) => names.kind_of(&name, is_called),
            None if is_called => PartKind::Function,
            None => input_kind(&name),
         }
      }
   };
   (length, kind)
}

/// The words of an expression that are of some kinds.
pub fn words_of(text: &str, kinds: &[PartKind]) -> Vec<String> {
   let wanted = parts(text, None)
      .into_iter()
      .filter(|part| kinds.contains(&part.kind));
   wanted.map(|part| text[part.range].to_string()).collect()
}

impl BattleProject {
   /// The ruleset's constants.
   pub fn ruleset_constants(&self) -> Vec<String> {
      let ruleset = self.ruleset().data();
      let constants = ruleset
         .get("constants")
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      constants.map(|(name, _)| name.clone()).collect()
   }

   /// The names a formula can use.
   pub fn formula_expression_names(&self, formula: &str) -> ExpressionNames {
      ExpressionNames {
         inputs: self
            .formula_inputs(formula)
            .into_iter()
            .map(|(name, _)| name)
            .collect(),
         constants: self.ruleset_constants(),
         functions: functions(),
      }
   }

   /// The names a pipeline's expressions can use: with a step's number, those that step can.
   pub fn pipeline_expression_names(
      &self,
      pipeline: &str,
      before: Option<usize>,
   ) -> Outcome<ExpressionNames> {
      let ruleset = self.ruleset().data();
      let steps = shown_steps(&ruleset, pipeline)?;
      let contract = PIPELINES.iter().find(|own| own.name == pipeline);
      let fixed = contract.map_or(&[][..], |own| own.inputs);
      let mut inputs: Vec<String> = fixed.iter().map(|name| name.to_string()).collect();

      for step in &steps[..before.unwrap_or(steps.len()).min(steps.len())] {
         for name in ["let", "roll"].iter().filter_map(|key| step.text(key)) {
            if !inputs.iter().any(|own| own == name) {
               inputs.push(name.to_string());
            }
         }
      }

      let mut constants = self.ruleset_constants();
      constants.extend(BATTLE_CONSTANTS.map(|(name, _)| name.to_string()));
      let mut all = functions();
      all.extend(HELPERS.map(|(name, count)| (name.to_string(), count)));
      all.extend(named_formulas(&ruleset).into_iter().map(|name| {
         let count = formula_entry(&ruleset, &name).map_or(0, |entry| entry.entries("args").len());
         (name, count)
      }));
      Ok(ExpressionNames {
         inputs,
         constants,
         functions: all,
      })
   }
}

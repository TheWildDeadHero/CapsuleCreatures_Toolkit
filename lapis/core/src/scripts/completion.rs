//! The words that can stand at the cursor of a script source.

use std::collections::HashMap;

use indexmap::IndexSet;

use super::language_words::{
   DECLARATION_WORDS, GLITCH_WORD, STATEMENT_TEMPLATES, statement_kinds, statement_words, trigger_kinds,
};
use super::outline::{CheckResult, OutlineKind};
use super::route_words::{STEPS, arguments, step_help};
use crate::compilers::script::Language;
use crate::compilers::script::language::{CONDITION_KINDS, OBJECT_WORDS, TYPES};

/// Statements that take an object first.
const OBJECT_STATEMENTS: [&str; 10] = [
   "move",
   "face",
   "hide",
   "show",
   "route",
   "wait_moves",
   "place",
   "remove",
   "visible",
   "set_template",
];

/// Statements whose next word is a script.
const SCRIPT_STATEMENTS: [&str; 2] = ["call", "goto"];

/// Operators of two characters: each is one word.
const OPERATORS: [&str; 9] = ["->", "==", "!=", "<=", ">=", "&&", "||", "+=", "-="];

/// Words before a statement's second operand.
const SECOND_OPERAND_AT: usize = 2;

/// The names that can be completed.
#[derive(Clone, Debug, Default)]
pub struct DeclaredNames {
   /// The declarations, by kind.
   names: HashMap<OutlineKind, Vec<String>>,
   /// The override sets of the scripts' world.
   override_sets: Vec<String>,
}

impl DeclaredNames {
   /// The names a check found.
   pub fn of(result: &CheckResult) -> Self {
      let names = |kind| (kind, result.outline.names(kind));
      Self {
         names: OutlineKind::ALL.into_iter().map(names).collect(),
         override_sets: result.compiled.override_sets.clone(),
      }
   }

   fn of_kind(&self, kind: OutlineKind) -> impl Iterator<Item = &str> {
      self.names.get(&kind).into_iter().flatten().map(String::as_str)
   }
}

/// What the text before the cursor is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
   /// Outside any block.
   Top,
   /// A script's body.
   Script,
   /// The steps of a route or a movement.
   Route,
   /// The scripts of a map.
   MapScripts,
   /// A list of goods.
   Mart,
}

/// Where a text ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
   /// The block it ends in.
   pub block: Block,
   /// The current statement's words before the one being written.
   pub words: Vec<String>,
   /// The word being written; empty between words.
   pub partial: String,
}

fn is_word_part(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

fn starts_word(c: char) -> bool {
   c.is_ascii_alphabetic() || c == '_'
}

impl Context {
   /// The block and the statement a text ends in. Texts in quotes and comments are skipped; the words before a "{"
   /// tell what block it opens.
   pub fn at_end_of(text: &str) -> Self {
      Self::walked(text, |_, _, _| ())
   }

   /// Reads a text to its end, telling every word with the block it is in and the byte it starts at.
   fn walked<'a>(text: &'a str, mut on_word: impl FnMut(usize, &'a str, Block)) -> Self {
      let mut blocks: Vec<Block> = Vec::new();
      let mut words: Vec<String> = Vec::new();
      let mut rest = text;

      while let Some(c) = rest.chars().next() {
         let step = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
         } else if let Some(comment) = rest.strip_prefix("/*") {
            comment.find("*/").map_or(rest.len(), |end| end + "/**/".len())
         } else if c == '"' {
            words.push("\"\"".to_string());
            quoted_length(rest)
         } else if is_word_part(c) {
            // A word is ASCII only; anything else counts as a number's characters.
            let in_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
            let end = if starts_word(c) {
               rest.find(|c| !in_word(c))
            } else {
               rest.find(|c| !is_word_part(c))
            };
            let end = end.unwrap_or(rest.len());
            let block = blocks.last().copied().unwrap_or(Block::Top);
            on_word(text.len() - rest.len(), &rest[..end], block);
            words.push(rest[..end].to_string());
            end
         } else if let Some(operator) = OPERATORS.iter().find(|operator| rest.starts_with(**operator)) {
            words.push(operator.to_string());
            operator.len()
         } else {
            match c {
               '{' => {
                  blocks.push(opened_block(blocks.last().copied(), &words));
                  words.clear();
               }
               '}' => {
                  blocks.pop();
                  words.clear();
               }
               ';' => words.clear(),
               _ if crate::python_text::is_space(c) => {}
               _ => words.push(c.to_string()),
            }

            c.len_utf8()
         };
         rest = &rest[step..];
      }

      let is_writing = text.ends_with(is_word_part)
         && words
            .last()
            .is_some_and(|word| word.starts_with(starts_word) && word.is_ascii());
      let partial = if is_writing { words.pop() } else { None };
      Self {
         block: blocks.last().copied().unwrap_or(Block::Top),
         words,
         partial: partial.unwrap_or_default(),
      }
   }
}

/// The bytes of a text in quotes at the start of a source, up to its end or the source's.
fn quoted_length(source: &str) -> usize {
   let mut is_escaped = false;

   for (at, c) in source.char_indices().skip(1) {
      if is_escaped {
         is_escaped = false;
      } else if c == '\\' {
         is_escaped = true;
      } else if c == '"' {
         return at + 1;
      }
   }

   source.len()
}

/// The block a "{" opens after some words.
fn opened_block(outer: Option<Block>, words: &[String]) -> Block {
   let head = words.first().map_or("", String::as_str);
   match (outer.unwrap_or(Block::Top), head) {
      (_, "route") | (Block::Top, "movement") => Block::Route,
      (Block::Top, "map_scripts") => Block::MapScripts,
      (Block::Top, "mart") => Block::Mart,
      (Block::Top, "script") => Block::Script,
      (outer, _) => outer,
   }
}

/// The words that may come at the end of a text, starting with the part that is written already, in a useful order.
pub fn completions(text: &str, names: &DeclaredNames, language: &Language) -> IndexSet<String> {
   let context = Context::at_end_of(text);
   let mut words = candidates(&context, names, language);
   words.retain(|word| word.starts_with(&context.partial) && *word != context.partial);
   words
}

/// What a word means under the mouse: what a step does, inside a route.
pub fn word_help(text_before: &str, word: &str) -> Option<String> {
   if word.is_empty() || Context::at_end_of(text_before).block != Block::Route {
      return None;
   }

   step_help(word)
}

/// What the words of a source's routes mean, by the byte each starts at.
pub fn route_help(text: &str) -> HashMap<usize, String> {
   let mut found = HashMap::new();
   Context::walked(text, |at, word, block| {
      if block == Block::Route
         && let Some(help) = step_help(word)
      {
         found.insert(at, help);
      }
   });
   found
}

/// Collects words, each once.
#[derive(Default)]
struct Words(IndexSet<String>);

impl Words {
   fn with<'a>(mut self, words: impl IntoIterator<Item = &'a str>) -> Self {
      self.0.extend(words.into_iter().map(str::to_string));
      self
   }
}

fn candidates(context: &Context, names: &DeclaredNames, language: &Language) -> IndexSet<String> {
   let words: Vec<&str> = context.words.iter().map(String::as_str).collect();
   let found = Words::default();
   let of = |kind| names.of_kind(kind);
   let found = match (context.block, words.as_slice()) {
      (Block::Top, []) => found.with(DECLARATION_WORDS),
      (Block::Top, ["when", ..]) => found.with(["not", "game", GLITCH_WORD]),
      (Block::Top, _) => declaration_words(&words, language),
      (Block::Mart, _) => found.with(of(OutlineKind::Constant)),
      (Block::MapScripts, []) => found.with(trigger_kinds(language).iter().map(String::as_str)),
      (Block::MapScripts, [.., "->"]) => found.with(of(OutlineKind::Script)),
      (Block::MapScripts, [kind, ..]) if CONDITION_KINDS.contains(kind) => {
         found.with(["flag", "var", "->"]).with(of(OutlineKind::Constant))
      }
      (Block::MapScripts, _) => found.with(["->"]),
      (Block::Route, []) => found.with(STEPS.map(|(step, _)| step)),
      (Block::Route, ["set" | "clear", ..]) => found.with(of(OutlineKind::Flag)),
      (Block::Route, ["step", ..]) => found.with(of(OutlineKind::Step)),
      (Block::Route, [step]) => found.with(arguments(step).iter().copied()),
      (Block::Route, _) => found,
      (Block::Script, _) => return statement_candidates(&words, names, language),
   };
   found.0
}

/// The words after the name of a flag's or variable's declaration.
fn declaration_words(words: &[&str], language: &Language) -> Words {
   let lifetimes = || language.lifetimes().iter().map(String::as_str);
   let is_type = |word: &str| TYPES.iter().any(|(name, ..)| *name == word);
   let found = Words::default();

   match words {
      ["flag" | "var", _] => found.with([":"]),
      ["flag", _, .., ":"] => found.with(lifetimes()),
      ["var", _, .., ":"] => found.with(TYPES.map(|(name, ..)| name)),
      ["var", _, .., last] if is_type(last) => found.with(lifetimes()),
      _ => found,
   }
}

fn statement_candidates(words: &[&str], names: &DeclaredNames, language: &Language) -> IndexSet<String> {
   let of = |kind| names.of_kind(kind);
   let constants = || of(OutlineKind::Constant);
   let found = Words::default();
   let kinds = |first: &str| statement_kinds(language).swap_remove(first);
   let known_kinds = |first: &str| Words(kinds(first).unwrap_or_default());
   let Some(first) = words.first().copied() else {
      let mut statements = statement_words(language);
      statements.extend(STATEMENT_TEMPLATES.map(|(word, _)| word.to_string()));
      return statements;
   };
   let found = if SCRIPT_STATEMENTS.contains(&first) {
      if words.len() == 1 {
         found.with(of(OutlineKind::Script))
      } else {
         known_kinds(first)
      }
   } else if let [.., before, "("] = words {
      match *before {
         "flag" => found.with(of(OutlineKind::Flag)),
         "var" => found.with(of(OutlineKind::Variable)),
         "script" => found.with(of(OutlineKind::Script)),
         _ => found,
      }
   } else if first == "override" {
      match words.len() {
         1 => known_kinds(first),
         SECOND_OPERAND_AT => found.with(names.override_sets.iter().map(String::as_str)),
         _ => found,
      }
   } else if first == "mart" && words.len() == 1 {
      found.with(of(OutlineKind::Mart))
   } else if OBJECT_STATEMENTS.contains(&first) && words.len() == 1 {
      found
         .with(["self", "player"])
         .with(OBJECT_WORDS.map(|(word, _)| word))
         .with(constants())
   } else if first == "route" && words.len() == SECOND_OPERAND_AT {
      found.with(["{"]).with(of(OutlineKind::Movement))
   } else if first == "set_warp" && words.len() == SECOND_OPERAND_AT || first == "warp" && words.len() == 1 {
      found.with(of(OutlineKind::Map))
   } else if ["if", "while", "set", "clear"].contains(&first) {
      found.with(["flag", "var"]).with(constants())
   } else {
      known_kinds(first).with(constants())
   };
   found.0
}

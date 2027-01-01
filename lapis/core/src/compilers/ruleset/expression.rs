//! The formula language: tokens, the parser and the tree it makes.

use super::contract::{BIT_OPERATORS, FUNCTIONS, SHIFT_OPERATORS};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// Two-character operators.
const DOUBLE_OPERATORS: [&str; 8] = ["<<", ">>", "<=", ">=", "==", "!=", "&&", "||"];

/// Single-character operators and punctuation.
pub const SINGLE_OPERATORS: &str = "+-*/%()<>!,&|^~";

/// Binary operators by how tightly they bind, loosest first.
pub const PRECEDENCE: [&[&str]; 10] = [
   &["||"],
   &["&&"],
   &["==", "!="],
   &["<", "<=", ">", ">="],
   &["|"],
   &["^"],
   &["&"],
   &["<<", ">>"],
   &["+", "-"],
   &["*", "/", "%"],
];

/// Deepest nesting of parentheses, calls and unary operators: a damaged file cannot exhaust the stack.
const MAX_NESTING: usize = 200;

/// A token of a formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
   /// Digits.
   Number(String),
   /// A name; its parts may be joined by dots.
   Name(String),
   /// An operator or punctuation.
   Operator(&'static str),
}

impl Token {
   /// The token as a message quotes it.
   fn quoted(&self) -> String {
      match self {
         Token::Number(digits) => {
            let shown = digits.trim_start_matches('0');
            if shown.is_empty() { "0" } else { shown }.to_string()
         }
         Token::Name(name) => repr_text(name),
         Token::Operator(operator) => repr_text(operator),
      }
   }
}

/// A formula's tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expression {
   /// A whole number.
   Number(i64),
   /// A number no analysis accepts, as its digits.
   HugeNumber(String),
   /// An input or a variable.
   Variable(String),
   /// A constant of the ruleset.
   Constant(String),
   /// `-a`.
   Negate(Box<Expression>),
   /// `!a`.
   Not(Box<Expression>),
   /// `~a`.
   Invert(Box<Expression>),
   /// `a op b`.
   Binary(&'static str, Box<Expression>, Box<Expression>),
   /// `function(a, ...)`.
   Call(String, Vec<Expression>),
}

impl Expression {
   /// The names of the variables the tree reads, each once, in the order they are read.
   pub fn variables(&self) -> Vec<&str> {
      let mut found = Vec::new();
      self.collect_variables(&mut found);
      found
   }

   fn collect_variables<'a>(&'a self, found: &mut Vec<&'a str>) {
      match self {
         Expression::Variable(name) => {
            if !found.contains(&name.as_str()) {
               found.push(name);
            }
         }
         Expression::Negate(a) | Expression::Not(a) | Expression::Invert(a) => a.collect_variables(found),
         Expression::Binary(_, a, b) => {
            a.collect_variables(found);
            b.collect_variables(found);
         }
         Expression::Call(_, arguments) => arguments.iter().for_each(|a| a.collect_variables(found)),
         _ => {}
      }
   }

   /// The functions the tree calls, each once.
   pub fn calls(&self) -> Vec<&str> {
      let mut found = Vec::new();
      self.collect_calls(&mut found);
      found
   }

   fn collect_calls<'a>(&'a self, found: &mut Vec<&'a str>) {
      match self {
         Expression::Negate(a) | Expression::Not(a) | Expression::Invert(a) => a.collect_calls(found),
         Expression::Binary(_, a, b) => {
            a.collect_calls(found);
            b.collect_calls(found);
         }
         Expression::Call(function, arguments) => {
            if !found.contains(&function.as_str()) {
               found.push(function);
            }

            arguments.iter().for_each(|a| a.collect_calls(found));
         }
         _ => {}
      }
   }
}

/// Whether an operator works on bits.
pub fn is_bit_operator(operator: &str) -> bool {
   BIT_OPERATORS.contains(&operator)
}

/// Whether an operator shifts.
pub fn is_shift_operator(operator: &str) -> bool {
   SHIFT_OPERATORS.contains(&operator)
}

/// Whether a character starts a name.
fn starts_name(c: char) -> bool {
   c.is_ascii_alphabetic() || c == '_'
}

/// Whether a character goes on a name.
fn continues_name(c: char) -> bool {
   c.is_ascii_alphanumeric() || c == '_'
}

/// The length of the longest start of a text whose characters all fit.
fn run_length(text: &str, fits: fn(char) -> bool) -> usize {
   text.find(|c| !fits(c)).unwrap_or(text.len())
}

/// The length of the name a text starts with; its later parts, after dots, may be numbers.
fn name_length(text: &str) -> usize {
   let mut length = run_length(text, continues_name);

   while let Some(rest) = text[length..].strip_prefix('.') {
      let part = if rest.starts_with(starts_name) {
         run_length(rest, continues_name)
      } else {
         run_length(rest, |c| c.is_ascii_digit())
      };

      if part == 0 {
         break;
      }

      length += 1 + part;
   }

   length
}

/// The operator written like a piece of text, as a constant.
fn operator_named(text: &str, among: &[&'static str]) -> Option<&'static str> {
   among.iter().copied().find(|operator| text.starts_with(operator))
}

/// The token a text starts with and its length; nothing when the language does not have it.
pub fn first_token(text: &str) -> Option<(Token, usize)> {
   const SINGLES: [&str; 15] = [
      "+", "-", "*", "/", "%", "(", ")", "<", ">", "!", ",", "&", "|", "^", "~",
   ];
   let first = text.chars().next()?;

   if first.is_ascii_digit() {
      let length = run_length(text, |c| c.is_ascii_digit());
      return Some((Token::Number(text[..length].to_string()), length));
   }

   if starts_name(first) {
      let length = name_length(text);
      return Some((Token::Name(text[..length].to_string()), length));
   }

   let operator = operator_named(text, &DOUBLE_OPERATORS).or_else(|| operator_named(text, &SINGLES))?;
   Some((Token::Operator(operator), operator.len()))
}

/// Splits an expression into tokens. `at` says where it is, for messages.
pub fn tokenize(text: &str, at: &str) -> Outcome<Vec<Token>> {
   let mut tokens = Vec::new();
   let mut rest = text.trim();

   while let Some(first) = rest.chars().next() {
      let Some((token, length)) = first_token(rest) else {
         refuse!("{at}: character {} is not allowed", repr_text(&first.to_string()));
      };
      tokens.push(token);
      rest = rest[length..].trim_start();
   }

   Ok(tokens)
}

/// What an expression may name.
#[derive(Clone, Copy)]
pub struct Names<'a> {
   /// Whether a name is an input or a variable.
   pub inputs: &'a [String],
   /// The constants.
   pub constants: &'a super::Constants,
   /// Functions besides [`FUNCTIONS`] (pipeline helpers, named formulas), and how many arguments each takes.
   pub functions: &'a [(String, usize)],
}

/// Parses an expression a manifest gives. `at` says where it is, for messages.
pub fn parse(text: Option<&Json>, names: Names<'_>, at: &str) -> Outcome<Expression> {
   match text.and_then(Json::as_text) {
      Some(text) => parse_text(text, names, at),
      None => refuse!("{at}: expression must be a non-empty string"),
   }
}

/// Parses an expression.
pub fn parse_text(text: &str, names: Names<'_>, at: &str) -> Outcome<Expression> {
   if text.trim().is_empty() {
      refuse!("{at}: expression must be a non-empty string");
   }

   let mut parser = Parser {
      tokens: tokenize(text, at)?,
      position: 0,
      nesting: 0,
      names,
      at,
   };
   let tree = parser.binary(0)?;

   match parser.peek() {
      Some(token) => refuse!("{at}: unexpected {}", token.quoted()),
      None => Ok(tree),
   }
}

struct Parser<'a> {
   tokens: Vec<Token>,
   position: usize,
   nesting: usize,
   names: Names<'a>,
   at: &'a str,
}

impl Parser<'_> {
   fn peek(&self) -> Option<&Token> {
      self.tokens.get(self.position)
   }

   fn is_next(&self, operator: &str) -> bool {
      matches!(self.peek(), Some(Token::Operator(found)) if *found == operator)
   }

   fn take_if(&mut self, operator: &str) -> bool {
      let found = self.is_next(operator);
      self.position += usize::from(found);
      found
   }

   fn expected(&self, what: &str) -> StudioError {
      let got = self.peek().map_or(" at the end".to_string(), |token| {
         format!(", got {}", token.quoted())
      });
      StudioError::new(format!("{}: expected {what}{got}", self.at))
   }

   fn expect(&mut self, operator: &str) -> Outcome<()> {
      if self.take_if(operator) {
         Ok(())
      } else {
         Err(self.expected(operator))
      }
   }

   fn binary(&mut self, level: usize) -> Outcome<Expression> {
      let Some(operators) = PRECEDENCE.get(level) else {
         return self.unary();
      };
      let mut left = self.binary(level + 1)?;

      while let Some(Token::Operator(operator)) = self.peek().cloned() {
         if !operators.contains(&operator) {
            break;
         }

         self.position += 1;
         let right = self.binary(level + 1)?;
         left = Expression::Binary(operator, Box::new(left), Box::new(right));
      }

      Ok(left)
   }

   fn unary(&mut self) -> Outcome<Expression> {
      self.nesting += 1;

      if self.nesting > MAX_NESTING {
         refuse!("{}: nested too deeply", self.at);
      }

      let tree = if self.take_if("-") {
         Expression::Negate(Box::new(self.unary()?))
      } else if self.take_if("!") {
         Expression::Not(Box::new(self.unary()?))
      } else if self.take_if("~") {
         Expression::Invert(Box::new(self.unary()?))
      } else {
         self.atom()?
      };
      self.nesting -= 1;
      Ok(tree)
   }

   fn atom(&mut self) -> Outcome<Expression> {
      let Some(token) = self.peek().cloned() else {
         return Err(self.expected("a value"));
      };
      self.position += 1;

      match token {
         Token::Number(digits) => Ok(digits
            .parse()
            .map_or_else(|_| Expression::HugeNumber(digits), Expression::Number)),
         Token::Operator("(") => {
            let tree = self.binary(0)?;
            self.expect(")")?;
            Ok(tree)
         }
         Token::Name(name) if self.is_next("(") => self.call(name),
         Token::Name(name) => self.named(name),
         Token::Operator(_) => refuse!("{}: unexpected {}", self.at, token.quoted()),
      }
   }

   fn call(&mut self, function: String) -> Outcome<Expression> {
      let known = FUNCTIONS.iter().map(|(name, count)| (*name, *count));
      let more = self
         .names
         .functions
         .iter()
         .map(|(name, count)| (name.as_str(), *count));
      let found = known.chain(more).find(|(name, _)| *name == function);
      let Some((_, count)) = found else {
         refuse!("{}: unknown function {}", self.at, repr_text(&function));
      };

      self.position += 1;
      let mut arguments = vec![self.binary(0)?];

      while self.take_if(",") {
         arguments.push(self.binary(0)?);
      }

      self.expect(")")?;

      if arguments.len() != count {
         refuse!("{}: {function}() takes {count} argument(s)", self.at);
      }

      Ok(Expression::Call(function, arguments))
   }

   fn named(&self, name: String) -> Outcome<Expression> {
      if self.names.inputs.contains(&name) {
         return Ok(Expression::Variable(name));
      }

      if self.names.constants.contains_key(&name) {
         return Ok(Expression::Constant(name));
      }

      let mut inputs: Vec<&str> = self.names.inputs.iter().map(String::as_str).collect();
      inputs.sort_unstable();
      inputs.dedup();
      refuse!(
         "{}: unknown name {} (inputs: {})",
         self.at,
         repr_text(&name),
         inputs.join(", ")
      )
   }
}

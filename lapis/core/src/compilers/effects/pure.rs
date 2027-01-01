//! The handlers of modifier points: functions of a value that change nothing else.

use std::collections::{HashMap, HashSet};

use super::arithmetic::{Q8_ONE, binary, decimal_factor, saturate, scale};
use super::catalog::Catalog;
use super::compiler::{Compiler, Context, ContextKind};
use super::formatter::format_expression;
use super::messages::SourceError;
use super::primitives::{MODIFY_MODES, RNG_FUNCTIONS};
use super::references::{BATTLER_SUBJECTS, TRANSFORMS_WITH_REF, reference_index};
use super::statements::word_index;
use super::values::{Read, part};
use crate::json::{Json, repr_text};

/// What a point's handler computes with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PureValue {
   /// A number.
   Constant(i64),
   /// A local.
   Local(String),
   /// The point's value.
   Value,
   /// Something of the battle.
   Get(PureRead),
   /// A test of the battle.
   Has(PureRead),
   /// An operator.
   Operator(&'static str, Vec<PureValue>),
   /// A function.
   Call(String, Vec<PureValue>),
}

/// Something of the battle a point's handler reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PureRead {
   /// The number of the reference, or of the kind of test.
   pub index: i64,
   /// Whose it is.
   pub subject: i64,
   /// The number of its argument, or of the name that is tested.
   pub argument: i64,
}

/// A statement of a point's handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PureStatement {
   /// A new local.
   Let(String, PureValue),
   /// A local's new value.
   Set(String, PureValue),
   /// A choice.
   If(PureValue, Vec<PureStatement>, Vec<PureStatement>),
   /// A change of the point's value, by the number of its mode.
   Modify(i64, PureValue),
   /// The end.
   Return,
}

/// What a point's handler does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PureHandler {
   /// The condition it runs under.
   pub when: Option<PureValue>,
   /// Its statements.
   pub body: Vec<PureStatement>,
}

/// The operators of these handlers.
const OPERATORS: [&str; 15] = [
   "and", "or", "+", "-", "*", "/", "%", "<<", ">>", "==", "!=", "<", "<=", ">", ">=",
];

/// Builds a point's handler with a compiler's names and findings.
struct Builder<'c, 'a> {
   /// The compiler.
   compiler: &'c mut Compiler<'a>,
   /// The locals of each block, outermost first.
   blocks: Vec<HashSet<String>>,
}

impl Compiler<'_> {
   /// What a point's handler does.
   pub(super) fn pure_handler(&mut self, node: &Json) -> PureHandler {
      let mut builder = Builder {
         compiler: self,
         blocks: vec![HashSet::new()],
      };
      let when = node.get("when").map(|condition| builder.value(condition, None));
      PureHandler {
         when,
         body: builder.body(node.entries("body")),
      }
   }
}

impl Builder<'_, '_> {
   /// Whether a local is declared.
   fn is_local(&self, name: &str) -> bool {
      self.blocks.iter().any(|block| block.contains(name))
   }

   /// A block's statements.
   fn body(&mut self, statements: &[Json]) -> Vec<PureStatement> {
      self.blocks.push(HashSet::new());
      let mut found = Vec::new();

      for node in statements {
         let word = node.text("stmt").unwrap_or_default();

         match word {
            "comment" => {}
            "let" => {
               let name = node.text("name").unwrap_or_default();

               if self.is_local(name) {
                  let message = format!("{} is already declared here", repr_text(name));
                  self.compiler.error("redeclared", node, message);
               }

               let value = self.value(part(node, "value"), None);

               if let Some(block) = self.blocks.last_mut() {
                  block.insert(name.to_string());
               }

               found.push(PureStatement::Let(name.to_string(), value));
            }
            "assign" => {
               let Some(name) = part(node, "target").text("name") else {
                  self.compiler.pure_error(node, "writing a ref");
                  continue;
               };

               if !self.is_local(name) {
                  let message = format!(
                     "assignment to {}, which is not declared (use let)",
                     repr_text(name)
                  );
                  self.compiler.error("undeclared", node, message);
                  continue;
               }

               let value = self.value(part(node, "value"), None);
               let operator = match node.text("op") {
                  Some("+=") => Some("+"),
                  Some("-=") => Some("-"),
                  _ => None,
               };
               let value = match operator {
                  Some(operator) => {
                     PureValue::Operator(operator, vec![PureValue::Local(name.to_string()), value])
                  }
                  None => value,
               };
               found.push(PureStatement::Set(name.to_string(), value));
            }
            "if" => {
               let condition = self.value(part(node, "cond"), None);
               let then = self.body(node.entries("then"));
               let other = self.body(node.entries("else"));
               found.push(PureStatement::If(condition, then, other));
            }
            "modify" => {
               let mode = node.text("mode").unwrap_or_default();
               let value = part(node, "value");
               let value = match value.as_integer() {
                  Some(number) if mode == "by" => PureValue::Constant(number.saturating_mul(Q8_ONE)),
                  _ => self.value(value, None),
               };
               let mode = word_index(&MODIFY_MODES, mode).unwrap_or_default();
               found.push(PureStatement::Modify(mode, value));
            }
            "return" => found.push(PureStatement::Return),
            _ => self.compiler.pure_error(node, &format!("`{word}`")),
         }
      }

      self.blocks.pop();
      found
   }

   /// An expression. What cannot be read is 0, with an error.
   fn value(&mut self, node: &Json, expected: Option<&'static str>) -> PureValue {
      if let Some(number) = node.as_integer() {
         return PureValue::Constant(saturate(number.into()));
      }

      if node.as_object().is_none() {
         self.compiler.expression_error(node);
         return PureValue::Constant(0);
      }

      if let Some(decimal) = node.text("dec") {
         return PureValue::Constant(decimal_factor(decimal));
      }

      if let Some(name) = node.text("name") {
         if self.is_local(name) {
            return PureValue::Local(name.to_string());
         }

         return PureValue::Constant(self.compiler.name_number(node, expected));
      }

      if let Some(subject) = node.text("subject") {
         return PureValue::Get(PureRead {
            index: reference_index("battler") as i64,
            subject: word_index(&BATTLER_SUBJECTS, subject).unwrap_or_default(),
            argument: 0,
         });
      }

      if node.has("ref") {
         return self.reference(node).unwrap_or(PureValue::Constant(0));
      }

      if node.has("call") {
         return self.call(node, expected).unwrap_or(PureValue::Constant(0));
      }

      match (node.text("op").unwrap_or_default(), node.entries("args")) {
         ("not", [value]) => PureValue::Operator("not", vec![self.value(value, None)]),
         ("neg", [value]) => PureValue::Operator("neg", vec![self.value(value, None)]),
         (operator, [left, right]) if OPERATORS.contains(&operator) => {
            let operator = OPERATORS
               .iter()
               .find(|own| **own == operator)
               .copied()
               .unwrap_or_default();
            let kinds = (self.compiler.static_kind(left), self.compiler.static_kind(right));
            let values = vec![self.value(left, kinds.1), self.value(right, kinds.0)];
            // Warns when the result can leave 32 bits.
            self.compiler.range_of(node);
            PureValue::Operator(operator, values)
         }
         (operator, _) => {
            let message = format!("unknown operator {}", repr_text(operator));
            self.compiler.error("syntax", node, message);
            PureValue::Constant(0)
         }
      }
   }

   /// A read of the battle.
   fn reference(&mut self, node: &Json) -> Option<PureValue> {
      let path = node.text("ref").unwrap_or_default();

      if path == "value" {
         return Some(PureValue::Value);
      }

      let is_known = |name: &str| BATTLER_SUBJECTS.contains(&name);

      if let Some((head, _)) = path.split_once('.')
         && !is_known(head)
         && !matches!(head, "move" | "field" | "side")
      {
         self.compiler.point_subject_error(head, node);
         return None;
      }

      if let Some(of) = node.text("of").filter(|of| !is_known(of)) {
         self.compiler.point_subject_error(of, node);
         return None;
      }

      let read = self.compiler.resolve(node)?;
      let subject = read.subject;

      match read.how {
         Read::Has { kind, id } => Some(PureValue::Has(PureRead {
            index: kind,
            subject,
            argument: id,
         })),
         Read::Get { argument } => Some(PureValue::Get(PureRead {
            index: read.code(),
            subject,
            argument,
         })),
         Read::Role { .. } => {
            self.compiler.pure_error(node, "record roles");
            None
         }
         Read::TransformsWith { .. } => {
            let what = format!("{TRANSFORMS_WITH_REF}() (transformation rules)");
            self.compiler.pure_error(node, &what);
            None
         }
      }
   }

   /// A function.
   fn call(&mut self, node: &Json, expected: Option<&'static str>) -> Option<PureValue> {
      let name = node.text("call").unwrap_or_default();
      let arguments = node.entries("args");

      if !self.compiler.check_function(node) {
         return None;
      }

      if RNG_FUNCTIONS.contains(&name) {
         self.compiler.pure_error(node, &format!("{name}() (it draws)"));
         return None;
      }

      if !matches!(name, "is_foe" | "is_ally") {
         let values = arguments
            .iter()
            .map(|argument| self.value(argument, expected))
            .collect();
         return Some(PureValue::Call(name.to_string(), values));
      }

      let mut sides = Vec::new();

      for argument in arguments {
         let Some(subject) = argument.text("subject") else {
            let shown = format_expression(argument).unwrap_or_default();
            self.compiler.point_subject_error(&shown, node);
            return None;
         };
         sides.push(PureValue::Get(PureRead {
            index: reference_index("side") as i64,
            subject: word_index(&BATTLER_SUBJECTS, subject).unwrap_or_default(),
            argument: 0,
         }));
      }

      let operator = if name == "is_foe" { "!=" } else { "==" };
      Some(PureValue::Operator(operator, sides))
   }
}

/// What a running handler reads of the battle: whether it is a test, and what.
pub type PureReader<'a> = &'a dyn Fn(bool, PureRead) -> i64;

/// A handler as it runs.
struct Run<'a> {
   /// Its locals.
   locals: HashMap<&'a str, i64>,
   /// The point's value.
   value: i64,
   /// Reads the battle.
   read: PureReader<'a>,
}

impl<'a> Run<'a> {
   /// The value of an expression.
   fn evaluate(&self, value: &PureValue) -> i64 {
      match value {
         PureValue::Constant(number) => *number,
         PureValue::Local(name) => self.locals.get(name.as_str()).copied().unwrap_or_default(),
         PureValue::Value => self.value,
         PureValue::Get(what) => saturate((self.read)(false, *what).into()),
         PureValue::Has(what) => ((self.read)(true, *what) != 0).into(),
         PureValue::Operator(operator, values) => match (*operator, &values[..]) {
            ("and", [a, b]) => (self.evaluate(a) != 0 && self.evaluate(b) != 0).into(),
            ("or", [a, b]) => (self.evaluate(a) != 0 || self.evaluate(b) != 0).into(),
            ("not", [a]) => (self.evaluate(a) == 0).into(),
            ("neg", [a]) => saturate(-i128::from(self.evaluate(a))),
            (operator, [a, b]) => binary(operator, self.evaluate(a), self.evaluate(b)).unwrap_or_default(),
            _ => 0,
         },
         PureValue::Call(name, values) => {
            let values: Vec<i64> = values.iter().map(|value| self.evaluate(value)).collect();

            match (name.as_str(), &values[..]) {
               ("min", [a, b]) => *a.min(b),
               ("max", [a, b]) => *a.max(b),
               ("clamp", [value, low, high]) => *low.max(high.min(value)),
               ("abs", [a]) => saturate(i128::from(*a).abs()),
               ("scale", [a, b]) => scale(*a, *b),
               (_, [index, table @ ..]) if !table.is_empty() => {
                  table[(*index).clamp(0, table.len() as i64 - 1) as usize]
               }
               _ => 0,
            }
         }
      }
   }

   /// Runs statements. True when the handler has ended.
   fn run(&mut self, statements: &'a [PureStatement]) -> bool {
      for statement in statements {
         match statement {
            PureStatement::Let(name, value) | PureStatement::Set(name, value) => {
               let value = self.evaluate(value);
               self.locals.insert(name, value);
            }
            PureStatement::If(condition, then, other) => {
               let chosen = if self.evaluate(condition) != 0 {
                  then
               } else {
                  other
               };

               if self.run(chosen) {
                  return true;
               }
            }
            PureStatement::Modify(mode, value) => {
               let argument = self.evaluate(value);
               self.value = match MODIFY_MODES[*mode as usize] {
                  "by" => scale(self.value, argument),
                  "add" => saturate(i128::from(self.value) + i128::from(argument)),
                  _ => argument,
               };
            }
            PureStatement::Return => return true,
         }
      }

      false
   }
}

impl PureHandler {
   /// The value this handler makes of a value.
   pub fn run(&self, value: i64, read: PureReader<'_>) -> i64 {
      let mut run = Run {
         locals: HashMap::new(),
         value,
         read,
      };

      if self.when.as_ref().is_some_and(|when| run.evaluate(when) == 0) {
         return value;
      }

      run.run(&self.body);
      run.value
   }

   /// Reads a point's handler that stands alone.
   pub fn read(node: &Json, catalog: &Catalog) -> Result<Self, SourceError> {
      let point = node.text("point").unwrap_or_default();
      let mut compiler = Compiler::new(&[], catalog, "");
      compiler.context = Context {
         label: format!("point {point}"),
         hook: point,
         kind: ContextKind::Point,
         ..Context::default()
      };
      let handler = compiler.pure_handler(node);
      let errors: Vec<String> = compiler
         .errors()
         .map(|error| format!("error: {}", error.message))
         .collect();

      if errors.is_empty() {
         Ok(handler)
      } else {
         Err(SourceError::placeless(errors.join("; ")))
      }
   }
}

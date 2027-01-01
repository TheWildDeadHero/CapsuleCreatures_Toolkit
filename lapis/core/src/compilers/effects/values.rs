//! The code of expressions: subjects, references, names, operators, functions and conditions.

use super::arithmetic::{COMPARISONS, Q8_ONE, decimal_factor};
use super::assembler::{Label, SUBJECT_LOCAL, SUBJECT_SIDE};
use super::compiler::{Compiler, PROGRAM_DRAWS};
use super::hooks::{COMBINE_HOOK, MAX_COMBINE_INPUTS, STEPS_HOOK};
use super::opcodes::Op;
use super::primitives::{MAX_ACTION_ARGS, MAX_ID8, MAX_ID16, ODDS_OPERAND_MAX, RNG_FUNCTIONS, function};
use super::references::{
   BATTLER_REFS, BATTLER_SUBJECTS, COMBINE_INPUTS_REF, COMBINE_ITEM_REF, COMBINE_ITEMS_LIST,
   COMBINE_METHOD_REF, FIELD_REFS, GLOBAL_REFS, HAS_KINDS, HAS_LOOKUP, INPUT_SUBJECT, MOVE_REFS, NONE_VALUES,
   NONE_WORD, Reference, SIDE_REFS, STEP_EFFECT_REF, TRANSFORMS_WITH_REF, VALUE_KINDS, reference,
   reference_index,
};
use super::statements::word_index;
use crate::compilers::ruleset::Range;
use crate::json::{Json, repr, repr_text};

mod reads;

/// The move as a subject.
const SUBJECT_MOVE: i64 = 4;

/// The field as a subject.
const SUBJECT_FIELD: i64 = 5;

/// No subject.
pub(super) const SUBJECT_NONE: i64 = 6;

/// A battler of a combination by its number: the result, then the inputs.
const SUBJECT_BATTLER: i64 = 0x20;

/// The number of a combination's first input.
const FIRST_INPUT: i64 = 1;

/// The bits of a role's number.
pub(super) const BYTE_MASK: i64 = 0xFF;

/// The arguments of `odds()` before its battlers.
const ODDS_NUMBERS: [&str; 2] = ["n", "m"];

/// The battlers of `odds()` when none are given.
const ODDS_SUBJECTS: [&str; 2] = ["user", "target"];

/// A test whose kind the name's list decides.
const BY_NAME: &str = "?";

/// The operators with an instruction.
const OPERATORS: [(&str, Op); 13] = [
   ("+", Op::Add),
   ("-", Op::Sub),
   ("*", Op::Mul),
   ("/", Op::Div),
   ("%", Op::Mod),
   ("<<", Op::Shl),
   (">>", Op::Shr),
   ("==", Op::Eq),
   ("!=", Op::Ne),
   ("<", Op::Lt),
   ("<=", Op::Le),
   (">", Op::Gt),
   (">=", Op::Ge),
];

/// How a reference is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Read {
   /// A plain value, with its argument.
   Get {
      /// The number of the argument.
      argument: i64,
   },
   /// A test, of a kind and a name.
   Has {
      /// The number of the kind.
      kind: i64,
      /// The number of the name.
      id: i64,
   },
   /// A role of the battler's record.
   Role {
      /// The role's number.
      role: i64,
      /// The element, for a role with several.
      element: i64,
   },
   /// Whether an item makes the battler transform.
   TransformsWith {
      /// The item's number.
      item: i64,
   },
}

/// A reference that was understood.
#[derive(Clone, Copy, Debug)]
pub(super) struct Resolved {
   /// How it is read.
   pub how: Read,
   /// What it is.
   pub reference: &'static Reference,
   /// Whose it is.
   pub subject: i64,
}

impl Resolved {
   /// The number the engine knows the reference by.
   pub fn code(&self) -> i64 {
      reference_index(self.reference.code.unwrap_or_default()) as i64
   }
}

/// What a name stands for.
struct NameValue {
   /// The kind of its value.
   kind: &'static str,
   /// Its value; none for a local.
   id: Option<i64>,
}

/// The table of a reference's first part.
fn table_of(head: &str) -> &'static [Reference] {
   match head {
      "move" => &MOVE_REFS,
      "field" => &FIELD_REFS,
      "side" => &SIDE_REFS,
      _ => &BATTLER_REFS,
   }
}

/// The list a kind of value is a name of.
fn list_of(kind: &str) -> Option<&'static str> {
   VALUE_KINDS
      .iter()
      .find(|(own, _)| *own == kind)
      .map(|(_, list)| *list)
}

/// A part of a node; `null` when it has none.
pub(super) fn part<'a>(node: &'a Json, key: &str) -> &'a Json {
   node.get(key).unwrap_or(&Json::Null)
}

impl Compiler<'_> {
   /// The number of a battler: a word, a local or an input of a combination.
   pub(super) fn subject(&mut self, name: &str, node: &Json) -> i64 {
      if let Some(number) = word_index(&BATTLER_SUBJECTS, name) {
         return number;
      }

      if let Some(input) = name
         .strip_prefix(INPUT_SUBJECT)
         .and_then(|rest| rest.strip_prefix('.'))
      {
         return self.input_subject(name, input, node);
      }

      if let Some(local) = self.scope.find(name) {
         if self.context.is_point() {
            self.point_subject_error(name, node);
         }

         return SUBJECT_LOCAL + local.slot;
      }

      self.error(
         "unknown-subject",
         node,
         format!("unknown subject {}", repr_text(name)),
      );
      0
   }

   /// Notes that a point's handler reads something but the four battlers.
   pub(super) fn point_subject_error(&mut self, name: &str, node: &Json) {
      let message = format!(
         "point handlers read holder, other, user or target only (not {})",
         repr_text(name)
      );
      self.error("point-subject", node, message);
   }

   /// Notes that something belongs to combinations.
   pub(super) fn combine_error(&mut self, node: &Json, what: &str) {
      let message = format!("{what} only in a combine handler (a combination out of battle)");
      self.error("combine-context", node, message);
   }

   /// The slots of a list that are inputs, for a message.
   fn known_slots(&self, list: &str) -> String {
      let slots = self.catalog.slot_inputs(list);
      let mut names: Vec<&str> = slots
         .iter()
         .filter(|(_, input)| input.is_some())
         .map(|(name, _)| *name)
         .collect();
      names.sort_unstable();

      if names.is_empty() {
         "none".to_string()
      } else {
         names.join(", ")
      }
   }

   /// The number of an input of a combination.
   fn input_subject(&mut self, name: &str, input: &str, node: &Json) -> i64 {
      if self.context.hook != COMBINE_HOOK {
         self.combine_error(node, name);
      }

      let is_number = !input.is_empty() && input.chars().all(|c| c.is_ascii_digit());
      let index = if is_number {
         input.parse().ok()
      } else {
         self
            .catalog
            .slot_inputs("combine_slots")
            .get(input)
            .copied()
            .flatten()
      };

      match index {
         Some(index) if (0..MAX_COMBINE_INPUTS).contains(&index) => SUBJECT_BATTLER + FIRST_INPUT + index,
         _ => {
            let message = format!(
               "unknown input {} (input.N with N below {MAX_COMBINE_INPUTS}, or a slot role of the methods: {})",
               repr_text(name),
               self.known_slots("combine_slots")
            );
            self.error("unknown-input", node, message);
            SUBJECT_BATTLER + FIRST_INPUT
         }
      }
   }

   /// The number of an item slot of a combination.
   fn item_slot(&mut self, name: &str, node: &Json) -> i64 {
      if self.context.hook != COMBINE_HOOK {
         self.combine_error(node, &format!("field.{COMBINE_ITEM_REF}"));
      }

      let slots = self.catalog.slot_inputs(COMBINE_ITEMS_LIST);

      if let Some(index) = slots.get(name).copied().flatten() {
         return index;
      }

      let message = format!(
         "unknown item slot {} (one of the methods' item slots, or METHOD.ROLE: {})",
         repr_text(name),
         self.known_slots(COMBINE_ITEMS_LIST)
      );
      self.error("unknown-item-slot", node, message);
      0
   }

   /// The kind of an expression's value, when it can be told without its code.
   pub(super) fn static_kind(&self, node: &Json) -> Option<&'static str> {
      if node.as_integer().is_some() {
         return Some("int");
      }

      if node.has("subject") {
         return Some("battler");
      }

      if let Some(name) = node.text("name") {
         return self.scope.find(name).map(|local| local.kind);
      }

      if let Some(path) = node.text("ref") {
         return self.known_reference(path).map(|found| found.kind);
      }

      match (node.text("call")?, node.entries("args")) {
         ("min" | "max" | "clamp", [first, ..]) => self.static_kind(first),
         _ => None,
      }
   }

   /// What a name stands for where a kind of value is expected.
   fn name_value(&mut self, node: &Json, expected: Option<&'static str>) -> NameValue {
      let name = node.text("name").unwrap_or_default();
      let shown = repr_text(name);

      if let Some(local) = self.scope.find(name) {
         return NameValue {
            kind: local.kind,
            id: None,
         };
      }

      if name == NONE_WORD {
         let none = NONE_VALUES.iter().find(|(kind, _)| Some(*kind) == expected);

         if let Some((kind, id)) = none {
            return NameValue { kind, id: Some(*id) };
         }

         let kinds: Vec<&str> = NONE_VALUES.iter().map(|(kind, _)| *kind).collect();
         let message = format!(
            "none stands for no {}: compare it with one (or give it where one is expected)",
            kinds.join(", ")
         );
         self.error("none-kind", node, message);
         return NameValue {
            kind: "int",
            id: Some(0),
         };
      }

      if let Some((kind, list)) = expected.and_then(|kind| Some((kind, list_of(kind)?))) {
         return NameValue {
            kind,
            id: Some(self.lookup(list, name, node, kind, MAX_ID16)),
         };
      }

      let matches: Vec<(&'static str, i64)> = VALUE_KINDS
         .iter()
         .filter_map(|(kind, list)| Some((*kind, self.catalog.lookup(list, name)?)))
         .collect();

      match matches[..] {
         [(kind, id)] => {
            return NameValue { kind, id: Some(id) };
         }
         [] => self.error("unknown-name", node, format!("unknown name {shown}")),
         _ => {
            let kinds: Vec<&str> = matches.iter().map(|(kind, _)| *kind).collect();
            let message = format!(
               "{shown} is ambiguous ({}); compare it with a value of the kind meant",
               kinds.join(", ")
            );
            self.error("ambiguous-name", node, message);
         }
      }

      NameValue {
         kind: "int",
         id: Some(0),
      }
   }

   /// The number a name stands for in a point's handler.
   pub(super) fn name_number(&mut self, node: &Json, expected: Option<&'static str>) -> i64 {
      self.name_value(node, expected).id.unwrap_or_default()
   }

   /// Notes that something is no expression.
   pub(super) fn expression_error(&mut self, node: &Json) {
      self.error("syntax", None, format!("not an expression: {}", repr(node)));
   }

   /// Adds the code of an expression: its value comes on the stack. Gives the kind of the value.
   pub(super) fn value(&mut self, node: &Json, expected: Option<&'static str>) -> &'static str {
      if let Some(number) = node.as_integer() {
         self.assembler.push(number);
         return "int";
      }

      if node.as_object().is_none() {
         self.expression_error(node);
         return "int";
      }

      if let Some(decimal) = node.text("dec") {
         self.assembler.push(decimal_factor(decimal));
         return "int";
      }

      if let Some(name) = node.text("name") {
         let NameValue { kind, id } = self.name_value(node, expected);

         match (id, self.scope.find(name)) {
            (None, Some(local)) => self.assembler.emit(Op::Load, &[local.slot]),
            _ => self.assembler.push(id.unwrap_or_default()),
         }

         return kind;
      }

      if let Some(subject) = node.text("subject") {
         let subject = self.subject(subject, node);
         self.assembler.emit(Op::Subj, &[subject]);
         return "battler";
      }

      if node.has("ref") {
         let Some(read) = self.resolve(node) else {
            self.assembler.push(0);
            return "int";
         };
         self.emit_read(&read);
         return read.reference.kind;
      }

      if node.has("call") {
         return self.call(node, expected);
      }

      self.operator(node)
   }

   /// Adds the code of an operator with its values.
   fn operator(&mut self, node: &Json) -> &'static str {
      let operator = node.text("op").unwrap_or_default();
      let arguments = node.entries("args");

      match (operator, arguments) {
         ("and" | "or", _) => {
            let is_false = self.assembler.label();
            let end = self.assembler.label();
            self.jump_if_false(node, is_false);
            self.assembler.push(1);
            self.assembler.jump(Op::Jmp, &[], end);
            self.assembler.place(is_false);
            self.assembler.push(0);
            self.assembler.place(end);
            "bool"
         }
         ("not", [value]) => {
            self.value(value, None);
            self.assembler.emit(Op::Not, &[]);
            "bool"
         }
         ("neg", [value]) => {
            self.value(value, None);
            self.assembler.emit(Op::Neg, &[]);
            "int"
         }
         (_, [left, right]) => {
            let Some((_, op)) = OPERATORS.iter().find(|(own, _)| *own == operator) else {
               self.operator_error(node, operator);
               return "int";
            };
            self.value(left, self.static_kind(right));
            self.value(right, self.static_kind(left));
            self.assembler.emit(*op, &[]);
            // Warns when the result can leave 32 bits.
            self.range_of(node);

            if COMPARISONS.contains(&operator) {
               "bool"
            } else {
               "int"
            }
         }
         _ => {
            self.operator_error(node, operator);
            "int"
         }
      }
   }

   /// Notes an operator nobody knows.
   fn operator_error(&mut self, node: &Json, operator: &str) {
      let message = format!("unknown operator {}", repr_text(operator));
      self.error("syntax", node, message);
   }

   /// A battler an expression gives, as a subject.
   fn battler_subject(&mut self, value: &Json, node: &Json) -> i64 {
      if let Some(subject) = value.text("subject") {
         return self.subject(subject, node);
      }

      if let Some(local) = value.text("name").and_then(|name| self.scope.find(name)) {
         return SUBJECT_LOCAL + local.slot;
      }

      self.value(value, None);
      let slot = self.scope.take(1);
      self.assembler.emit(Op::Store, &[slot]);
      SUBJECT_LOCAL + slot
   }

   /// Notes a function nobody knows or with a wrong number of arguments. True when it is fine.
   pub(super) fn check_function(&mut self, node: &Json) -> bool {
      let name = node.text("call").unwrap_or_default();
      let count = node.entries("args").len();

      let Some((fewest, most)) = function(name) else {
         let message = format!("unknown function {}", repr_text(name));
         self.error("unknown-function", node, message);
         return false;
      };

      if (fewest..=most).contains(&count) {
         return true;
      }

      let want = if fewest == most {
         fewest.to_string()
      } else {
         format!("{fewest}-{most}")
      };
      let message = format!("{name}() takes {want} argument(s), got {count}");
      self.error("arity", node, message);
      false
   }

   /// Adds the code of a function.
   fn call(&mut self, node: &Json, expected: Option<&'static str>) -> &'static str {
      let name = node.text("call").unwrap_or_default();
      let arguments = node.entries("args");

      if !self.check_function(node) {
         self.assembler.push(0);
         return "int";
      }

      if RNG_FUNCTIONS.contains(&name) {
         let what = format!("{name}() (it draws)");

         if self.context.is_point() {
            self.pure_error(node, &what);
         } else if self.context.is_pure {
            self.pure_hook_error(node, &what);
         }

         self.flags |= PROGRAM_DRAWS;
      }

      let op = match name {
         "odds" => return self.odds(node),
         "is_foe" | "is_ally" => {
            let first = self.battler_subject(&arguments[0], node);
            let second = self.battler_subject(&arguments[1], node);
            let side = reference_index("side") as i64;
            self.assembler.emit(Op::Get, &[side, first, 0]);
            self.assembler.emit(Op::Get, &[side, second, 0]);
            let op = if name == "is_foe" { Op::Ne } else { Op::Eq };
            self.assembler.emit(op, &[]);
            return "bool";
         }
         "min" => Op::Min,
         "max" => Op::Max,
         "clamp" => Op::Clamp,
         "abs" => Op::Abs,
         "scale" => Op::MulQ8,
         "chance" => Op::Chance,
         "between" => Op::Between,
         "rand" => Op::Rand,
         _ => Op::Pick,
      };
      let keeps_kind = matches!(op, Op::Min | Op::Max | Op::Clamp);
      let mut kind = "int";

      for (index, argument) in arguments.iter().enumerate() {
         let passes_kind = keeps_kind || (op == Op::Pick && index > 0);
         let own = self.value(argument, expected.filter(|_| passes_kind));

         if index == 0 {
            kind = own;
         }
      }

      if op == Op::Pick {
         self.assembler.emit(op, &[arguments.len() as i64 - 1]);
         return "int";
      }

      self.assembler.emit(op, &[]);
      self.range_of(node);

      match op {
         Op::Chance => "bool",
         _ if keeps_kind => kind,
         _ => "int",
      }
   }

   /// Adds the code of `odds(n, m, battler, battler)`.
   fn odds(&mut self, node: &Json) -> &'static str {
      let arguments = node.entries("args");

      for (which, operand) in ODDS_NUMBERS.iter().zip(arguments) {
         if let Some((_, high)) = self.range_of(operand).filter(|range| range.1 > ODDS_OPERAND_MAX) {
            let message = format!(
               "odds() operand {which} can reach {high}; the engine takes 1-{ODDS_OPERAND_MAX} (it would clamp it)"
            );
            self.error("odds-range", operand, message);
         }
      }

      self.value(&arguments[0], None);
      self.value(&arguments[1], None);

      for (index, default) in ODDS_SUBJECTS.iter().enumerate() {
         match arguments.get(ODDS_NUMBERS.len() + index) {
            Some(battler) => {
               self.value(battler, Some("battler"));
            }
            None => {
               let subject = self.subject(default, node);
               self.assembler.emit(Op::Subj, &[subject]);
            }
         }
      }

      self.assembler.emit(Op::Odds, &[]);
      "bool"
   }

   /// Adds the draw of a `chance` statement.
   pub(super) fn chance(&mut self, n: &Json, m: &Json) {
      if self.context.is_pure {
         self.pure_hook_error(None, "chance (it draws)");
      }

      self.value(n, None);
      self.value(m, None);
      self.assembler.emit(Op::Chance, &[]);
      self.flags |= PROGRAM_DRAWS;
   }

   /// Adds a jump to a label when a condition does not hold.
   pub(super) fn jump_if_false(&mut self, node: &Json, label: Label) {
      match (node.text("op"), node.entries("args")) {
         (Some("and"), [a, b]) => {
            self.jump_if_false(a, label);
            self.jump_if_false(b, label);
         }
         (Some("or"), [a, b]) => {
            let is_true = self.assembler.label();
            self.jump_if_true(a, is_true);
            self.jump_if_false(b, label);
            self.assembler.place(is_true);
         }
         (Some("not"), [value]) => self.jump_if_true(value, label),
         _ => {
            self.value(node, None);
            self.assembler.jump(Op::Jz, &[], label);
         }
      }
   }

   /// Adds a jump to a label when a condition holds.
   fn jump_if_true(&mut self, node: &Json, label: Label) {
      match (node.text("op"), node.entries("args")) {
         (Some("or"), [a, b]) => {
            self.jump_if_true(a, label);
            self.jump_if_true(b, label);
         }
         (Some("and"), [a, b]) => {
            let is_false = self.assembler.label();
            self.jump_if_false(a, is_false);
            self.jump_if_true(b, label);
            self.assembler.place(is_false);
         }
         (Some("not"), [value]) => self.jump_if_false(value, label),
         _ => {
            self.value(node, None);
            self.assembler.jump(Op::Jnz, &[], label);
         }
      }
   }

   /// Adds a factor: a whole number means that many times.
   pub(super) fn factor(&mut self, node: &Json) {
      match node.as_integer() {
         Some(number) => self.assembler.push(number.saturating_mul(Q8_ONE)),
         None => {
            self.value(node, None);
         }
      }
   }

   /// What values a name can have.
   pub(super) fn name_range(&self, node: &Json) -> Option<Range> {
      let name = node.text("name").unwrap_or_default();

      if let Some(local) = self.scope.find(name) {
         return local.range;
      }

      // A name says nothing of its kind by itself.
      Some(if name == NONE_WORD {
         (0, super::references::U16_MAX)
      } else {
         (0, MAX_ID16)
      })
   }
}

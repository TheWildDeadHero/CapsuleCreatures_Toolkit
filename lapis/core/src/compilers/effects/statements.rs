//! The code of statements.

use super::compiler::{Compiler, ContextKind, Local, PROGRAM_ASKS, PROGRAM_YIELDS, is_comment};
use super::formatter::is_context_word;
use super::hooks::ENCOUNTER_TARGETLESS_HOOK;
use super::opcodes::Op;
use super::primitives::{ASK_KINDS, BATTLER_SETS, MAX_REPEAT, STATEMENT_WORDS, function, primitive};
use super::references::{BATTLER_SUBJECTS, MAX_BATTLERS, NONE_WORD};
use super::values::Read;
use crate::compilers::ruleset::Range;
use crate::json::{Json, repr, repr_text};

/// Slots of a loop over battlers: the battler and where the loop is.
const LOOP_SLOTS: i64 = 2;

/// The number of a word in a list of words.
pub(super) fn word_index(words: &[&str], word: &str) -> Option<i64> {
   words
      .iter()
      .position(|own| *own == word)
      .map(|index| index as i64)
}

impl<'a> Compiler<'a> {
   /// Makes a block's code. True when no way through it goes on behind it.
   pub(super) fn body(&mut self, statements: &'a [Json]) -> bool {
      let mark = self.scope.open();
      let mut has_ended = false;
      let mut has_warned = false;

      for statement in statements.iter().filter(|statement| !is_comment(statement)) {
         if has_ended && !has_warned {
            self.warn("unreachable", statement, "unreachable statement");
            has_warned = true;
         }

         self.present = Some(statement);
         has_ended |= self.statement(statement);
      }

      self.scope.close(mark);
      has_ended
   }

   /// Declares a local.
   pub(crate) fn declare(
      &mut self,
      name: &str,
      node: &Json,
      kind: &'static str,
      range: Option<Range>,
      slots: i64,
   ) -> i64 {
      let is_reserved = is_context_word(name)
         || STATEMENT_WORDS.contains(&name)
         || primitive(name).is_some()
         || function(name).is_some()
         || name == NONE_WORD;

      if is_reserved {
         let message = format!("{} is a reserved word", repr_text(name));
         self.error("reserved", node, message);
      } else if self.scope.find(name).is_some() {
         let message = format!("{} is already declared here", repr_text(name));
         self.error("redeclared", node, message);
      }

      let slot = self.scope.take(slots);
      self.scope.insert(name, Local { slot, kind, range });
      slot
   }

   /// Notes that something suspends where nothing may.
   pub(super) fn yield_error(&mut self, node: &Json, what: &str) {
      let message = format!(
         "{what} only in a top-level phase (a move's use / hit / after_move, a condition's residual)"
      );
      self.error("yield-context", node, message);
   }

   /// Notes that something changes the battle in a hook whose handlers may not.
   pub(super) fn pure_hook_error<'n>(&mut self, node: impl Into<Option<&'n Json>>, what: &str) {
      let message = format!(
         "{} handlers are pure (the AI runs them to score moves): {what} is not allowed",
         self.context.hook
      );
      self.error("pure-hook", node, message);
   }

   /// Notes that a point's handler does more than compute.
   pub(super) fn pure_error<'n>(&mut self, node: impl Into<Option<&'n Json>>, what: &str) {
      let message = format!("point handlers are pure: {what} is not allowed");
      self.error("pure", node, message);
   }

   /// Makes a statement's code. True when nothing behind it runs.
   fn statement(&mut self, node: &'a Json) -> bool {
      let word = node.text("stmt").unwrap_or_default();
      let part = |key: &str| node.get(key).unwrap_or(&Json::Null);
      let text = |key: &str| node.text(key).unwrap_or_default();

      if self.context.is_pure && matches!(word, "assign" | "call") {
         let what = if word == "assign" {
            "writing a ref"
         } else {
            "calling a sub"
         };
         self.pure_hook_error(node, what);
         return false;
      }

      match word {
         "let" => {
            let kind = self.value(part("value"), None);
            let range = self.range_of(part("value"));
            let slot = self.declare(text("name"), node, kind, range, 1);
            self.assembler.emit(Op::Store, &[slot]);
            false
         }
         "assign" => {
            self.assign(node);
            false
         }
         "if" => {
            let other = self.assembler.label();
            let end = self.assembler.label();
            self.jump_if_false(part("cond"), other);
            let then_ends = self.body(node.entries("then"));

            if !node.has("else") {
               self.assembler.place(other);
               return false;
            }

            self.assembler.jump(Op::Jmp, &[], end);
            self.assembler.place(other);
            let else_ends = self.body(node.entries("else"));
            self.assembler.place(end);
            then_ends && else_ends
         }
         "chance" => {
            self.chance(part("n"), part("m"));
            let other = self.assembler.label();
            let end = self.assembler.label();
            self.assembler.jump(Op::Jz, &[], other);
            let then_ends = self.body(node.entries("body"));

            if node.has("else") {
               self.assembler.jump(Op::Jmp, &[], end);
            }

            self.assembler.place(other);
            let else_ends = node.has("else") && self.body(node.entries("else"));
            self.assembler.place(end);
            then_ends && else_ends
         }
         "repeat" => {
            self.repeat(node);
            false
         }
         "for" => {
            self.for_each(node);
            false
         }
         "call" => {
            let sub = text("sub");

            if let Some(&target) = self.subs.get(&(self.context.owner, sub)) {
               if self.programs[target].yields && !self.context.may_yield {
                  self.yield_error(node, &format!("sub {sub} suspends; it can be called"));
               }

               self.assembler.emit(Op::Call, &[target as i64]);
            }

            false
         }
         "yield" => {
            if !self.context.may_yield {
               self.yield_error(node, "yield");
            }

            self.assembler.emit(Op::Yield, &[]);
            self.flags |= PROGRAM_YIELDS;
            false
         }
         "stop" | "fail" => {
            let op = if word == "stop" { Op::Stop } else { Op::Fail };
            self.assembler.emit(op, &[]);
            true
         }
         "return" => {
            let op = self.program_end();
            self.assembler.emit(op, &[]);
            true
         }
         "ask" => {
            self.ask(node);
            false
         }
         _ if primitive(word).is_some() => self.primitive(node),
         _ => {
            self.error("syntax", node, format!("unknown statement {}", repr_text(word)));
            false
         }
      }
   }

   /// A loop that runs a number of times.
   fn repeat(&mut self, node: &'a Json) {
      let bound = node.integer("max");

      if !bound.is_some_and(|bound| (1..=MAX_REPEAT).contains(&bound)) {
         let shown = repr(node.get("max").unwrap_or(&Json::Null));
         let message = format!("repeat max must be 1-{MAX_REPEAT}, got {shown}");
         self.error("repeat-bound", node, message);
      }

      self.value(node.get("count").unwrap_or(&Json::Null), None);
      self.assembler.push(0);
      self.assembler.push(bound.unwrap_or(1));
      self.assembler.emit(Op::Clamp, &[]);
      self.assembler.emit(Op::Dup, &[]);
      let mark = self.scope.open();
      let counter = self.scope.take(1);
      self.assembler.emit(Op::Store, &[counter]);
      let end = self.assembler.label();
      self.assembler.jump(Op::Jz, &[], end);
      let top = self.assembler.here();
      self.context.repeats += 1;
      self.body(node.entries("body"));
      self.context.repeats -= 1;
      self.assembler.emit(Op::Loop, &[counter, top]);
      self.assembler.place(end);
      self.scope.close(mark);
   }

   /// A loop over battlers.
   fn for_each(&mut self, node: &'a Json) {
      let set = node.text("set").unwrap_or_default();
      let number = word_index(&BATTLER_SETS, set);

      if number.is_none() {
         let message = format!("unknown battler set {}", repr_text(set));
         self.error("unknown-id", node, message);
      }

      let subject = self.subject(node.text("of").unwrap_or_default(), node);
      let mark = self.scope.open();
      let variable = self.declare(
         node.text("var").unwrap_or_default(),
         node,
         "battler",
         Some((0, MAX_BATTLERS - 1)),
         LOOP_SLOTS,
      );
      let end = self.assembler.label();
      let operands = [number.unwrap_or_default(), subject, variable];
      self.assembler.jump(Op::ForEach, &operands, end);
      let top = self.assembler.here();
      self.body(node.entries("body"));
      self.assembler.emit(Op::Next, &[variable, top]);
      self.assembler.place(end);
      self.scope.close(mark);
   }

   /// A request to a player or the AI, with a local for the answer.
   fn ask(&mut self, node: &'a Json) {
      if !self.context.may_yield {
         self.yield_error(node, "ask");
      }

      let kind = node.text("kind").unwrap_or_default();
      let number = word_index(&ASK_KINDS, kind);

      if number.is_none() {
         let message = format!("unknown request kind {}", repr_text(kind));
         self.error("unknown-id", node, message);
      }

      let subject = self.subject(node.text("who").unwrap_or_default(), node);
      self
         .assembler
         .emit(Op::Ask, &[number.unwrap_or_default(), subject]);
      let slot = self.declare(node.text("into").unwrap_or_default(), node, "int", None, 1);
      self.assembler.emit(Op::Store, &[slot]);
      self.flags |= PROGRAM_ASKS | PROGRAM_YIELDS;
   }

   /// A value written to a local or a reference.
   fn assign(&mut self, node: &'a Json) {
      let target = node.get("target").unwrap_or(&Json::Null);
      let value = node.get("value").unwrap_or(&Json::Null);
      let change = match node.text("op") {
         Some("+=") => Some(Op::Add),
         Some("-=") => Some(Op::Sub),
         _ => None,
      };

      if let Some(name) = target.text("name") {
         let Some(local) = self.scope.find(name) else {
            let message = format!(
               "assignment to {}, which is not declared (use let)",
               repr_text(name)
            );
            self.error("undeclared", node, message);
            return;
         };

         if change.is_some() {
            self.assembler.emit(Op::Load, &[local.slot]);
         }

         self.value(value, Some(local.kind));

         if let Some(change) = change {
            self.assembler.emit(change, &[]);
         }

         self.assembler.emit(Op::Store, &[local.slot]);
         self.scope.forget_range(name);
         return;
      }

      let path = target.text("ref").unwrap_or_default();
      let Some(read) = self.resolve(target) else {
         return;
      };
      let is_role = matches!(read.how, Read::Role { .. });

      if !read.reference.writable && !is_role {
         let message = format!(
            "{} cannot be written (writable: counters, words, status_counter, status_aux, roles)",
            repr_text(path)
         );
         self.error("not-writable", node, message);
         return;
      }

      let role = target.text("arg").unwrap_or_default();

      if is_role && self.catalog.unstored_roles.contains(role) {
         let message = format!(
            "role {} is not stored (\"stored\": false: computed on read); it cannot be written",
            repr_text(role)
         );
         self.error("unstored-role", node, message);
         return;
      }

      let holder = word_index(&BATTLER_SUBJECTS, "target");

      if self.context.hook == ENCOUNTER_TARGETLESS_HOOK && Some(read.subject) == holder {
         let message = format!(
            "on encounter has no creature yet: target is the holder itself, so {path} is not written there (write \
             it in on encounter_made, or through holder on purpose)"
         );
         self.error("encounter-target", node, message);
         return;
      }

      if change.is_some() {
         self.emit_read(&read);
      }

      self.value(value, None);

      if let Some(change) = change {
         self.assembler.emit(change, &[]);
      }

      match read.how {
         Read::Role { role, element } => {
            self.assembler.emit(Op::RoleSet, &[read.subject, role, element]);
         }
         Read::Get { argument } => {
            self
               .assembler
               .emit(Op::Set, &[read.code(), read.subject, argument]);
         }
         Read::Has { .. } | Read::TransformsWith { .. } => {}
      }
   }

   /// Whether the present code is a whole handler.
   pub(super) fn is_handler(&self) -> bool {
      self.context.kind == ContextKind::Handler
   }
}

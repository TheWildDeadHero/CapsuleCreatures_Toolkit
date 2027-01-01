//! The statements of the language itself: scripts, conditions, loops, flags, variables, messages and moves.

use std::collections::HashSet;

use super::{Compiler, Script};
use crate::compilers::script::declarations::number_of;
use crate::compilers::script::diagnostics::Place;
use crate::compilers::script::emitter::Emitter;
use crate::compilers::script::language::{DIRECTIONS, FACE_WORDS, MESSAGE_FLAGS, index_in};
use crate::compilers::script::tree::{Action, Case, Condition, Operand, Statement, Test, Text};
use crate::json::repr_text;

/// Most scripts of a call table.
const MAX_CALL_TABLE: usize = 255;

/// The highest bound of a random number.
const MAX_RANDOM_BOUND: i64 = 65536;

/// Most steps of a move.
const MAX_MOVE_STEPS: i64 = 65535;

/// The operators of `VarOp`, whose names the engine lists.
const VARIABLE_OPERATORS: &str = "VarOpKind";

/// What a function of the game takes and does.
struct Signature {
   number: i64,
   parameters: usize,
   returns: bool,
   waits: bool,
}

impl Compiler<'_> {
   /// Writes some statements. Gives whether the script may go on after the last.
   pub(super) fn statements(&mut self, out: &mut Emitter, body: &[Statement], script: &mut Script) -> bool {
      let mut goes_on = true;

      for statement in body {
         if !goes_on && !matches!(statement.action, Action::Label(_)) {
            self.warn(&statement.place, "unreachable statement");
         }

         goes_on = self.statement(out, statement, script);
      }

      goes_on
   }

   /// Writes a statement. Gives whether the script goes on after it.
   fn statement(&mut self, out: &mut Emitter, statement: &Statement, script: &mut Script) -> bool {
      let place = &statement.place;

      match &statement.action {
         Action::Label(name) => {
            if out.labels.contains_key(name) {
               self.error(place, format!("label {} appears twice", repr_text(name)));
            }

            out.place(name);
         }
         Action::Goto(label) => {
            out.op("Goto");
            out.goto(label, place);
            return false;
         }
         Action::Call {
            script: name,
            is_loose,
         } => {
            let (number, is_known) = self.script(name, place);

            if is_known {
               let reached = if *is_loose {
                  &mut script.follows
               } else {
                  &mut script.calls
               };
               reached.insert(name.clone());
            }

            out.op(if *is_loose { "CallLoose" } else { "Call" });
            out.u16(number);
         }
         Action::CallTable { selector, scripts } => {
            out.op("CallTable");
            self.emit_operand(out, selector);

            if scripts.len() > MAX_CALL_TABLE {
               self.error(place, "a call table names at most 255 scripts");
            }

            out.u8(scripts.len() as i64);

            for name in scripts {
               let (number, is_known) = self.script(name, place);

               if is_known {
                  script.calls.insert(name.clone());
               }

               out.u16(number);
            }
         }
         Action::Return => {
            out.op("Return");
            return false;
         }
         Action::End => {
            out.op("End");
            return false;
         }
         Action::If {
            condition,
            then,
            other,
         } => {
            return self.branch(out, place, condition, then, other.as_deref(), script);
         }
         Action::While { condition, body } => {
            let top = out.new_label();
            let done = out.new_label();
            out.place(&top);
            self.jump(out, condition, &done, false);
            self.statements(out, body, script);
            out.op("Goto");
            out.target(&top, place);
            out.place(&done);
         }
         Action::Switch {
            value,
            cases,
            default,
         } => self.switch(out, place, value, cases, default.as_deref(), script),
         Action::When { variant, body, other } => {
            let chosen = if self.is_selected(variant) { body } else { other };
            return self.statements(out, chosen, script);
         }
         Action::SetFlag { name, on } => {
            out.op(if *on { "SetFlag" } else { "ClearFlag" });
            let number = self.flag(name, place);
            out.u16(number);
         }
         Action::SetSelf { letter, on } => {
            out.op("SelfSwitch");
            out.u8(i64::from(*letter));
            out.u8(i64::from(*on));
            self.uses_self = true;
         }
         Action::Assign {
            name,
            operator,
            value,
         } => self.assign(out, place, name, operator, value),
         Action::Random { name, bound } => {
            let number = self.variable(name, place);

            match self.value(bound) {
               Some(value) if !(1..=MAX_RANDOM_BOUND).contains(&value) => {
                  self.error(place, "random(n) takes n from 1 to 65536");
               }
               Some(value) => self.check_span(name, place, (0, value - 1), &format!("random({value})")),
               None => {}
            }

            out.op("Random");
            out.u16(number);
            self.emit_operand(out, bound);
         }
         Action::Message {
            text,
            is_box,
            kind,
            flags,
            result,
         } => {
            self.message(
               out,
               place,
               text,
               (*is_box, kind.as_deref(), *flags),
               result.as_deref(),
            );
            let goes_on = *flags & self.constant(MESSAGE_FLAGS[0].1) != 0;
            script.waits |= !goes_on || *is_box;
         }
         Action::WaitButton => {
            out.op("WaitButton");
            script.waits = true;
         }
         Action::CloseMessage => out.op("CloseMessage"),
         Action::YesNo(result) => {
            self.yes_no(out, place, result, "yesno");
            script.waits = true;
         }
         Action::Choice {
            options,
            cancel,
            result,
         } => {
            self.choice(out, place, options, *cancel, result);
            script.waits = true;
         }
         Action::Delay(frames) => {
            out.op("Delay");

            if self.value(frames).is_some_and(|frames| frames < 0) {
               self.error(place, "delay frames cannot be negative");
            }

            self.emit_operand(out, frames);
            script.waits = true;
         }
         Action::Native {
            name,
            arguments,
            result,
         } => {
            script.waits |= self.native(out, place, name, arguments, result.as_ref());
         }
         Action::Move {
            object,
            direction,
            steps,
            is_checked,
            result,
         } => {
            self.check_object(object, place, false);
            out.op(if *is_checked {
               "ObjectMoveChecked"
            } else {
               "ObjectMove"
            });
            self.emit_operand(out, object);
            out.u8(i64::from(*direction));

            if self
               .value(steps)
               .is_some_and(|steps| !(0..=MAX_MOVE_STEPS).contains(&steps))
            {
               self.error(place, "move takes 0-65535 steps");
            }

            self.emit_operand(out, steps);

            if *is_checked {
               let number = self.variable_or_none(result.as_ref(), place);
               out.u16(number);
            }

            script.waits = true;
         }
         Action::Face { object, direction } => {
            self.check_object(object, place, false);

            if object.is_object(direction) {
               self.error(place, format!("{direction} cannot face itself"));
            }

            out.op("ObjectFace");
            self.emit_operand(out, object);
            out.u8(self.facing(direction));
         }
         Action::Show { object, on } => {
            self.check_object(object, place, false);

            if object.is_object("player") {
               self.error(place, "the player cannot be hidden or shown (only map objects)");
            }

            out.op(if *on { "ObjectShow" } else { "ObjectHide" });
            self.emit_operand(out, object);
         }
         _ => return self.other_statement(out, statement, script),
      }

      true
   }

   /// Tries the statements of the scene, the game's systems and its ports.
   fn other_statement(&mut self, out: &mut Emitter, statement: &Statement, script: &mut Script) -> bool {
      if let Action::Encounter(kind) = &statement.action
         && kind.text == "continue"
      {
         self.system_statement(out, statement, script);
         return false;
      }

      if !self.scene_statement(out, statement, script) && !self.system_statement(out, statement, script) {
         self.port_statement(out, statement, script);
      }

      true
   }

   /// The byte of what an object faces.
   fn facing(&self, word: &str) -> i64 {
      match FACE_WORDS.iter().find(|(known, _)| *known == word) {
         Some((_, constant)) => self.constant(constant),
         None => index_in(&DIRECTIONS, word).unwrap_or(0) as i64,
      }
   }

   fn branch(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      condition: &Condition,
      then: &[Statement],
      other: Option<&[Statement]>,
      script: &mut Script,
   ) -> bool {
      let otherwise = out.new_label();
      let done = out.new_label();
      self.jump(out, condition, &otherwise, false);
      let mut goes_on = self.statements(out, then, script);

      if let Some(other) = other {
         if goes_on {
            out.op("Goto");
            out.target(&done, place);
         }

         out.place(&otherwise);
         goes_on |= self.statements(out, other, script);
      } else {
         out.place(&otherwise);
         goes_on = true;
      }

      out.place(&done);
      goes_on
   }

   fn switch(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      value: &Operand,
      cases: &[Case],
      default: Option<&[Statement]>,
      script: &mut Script,
   ) {
      let done = out.new_label();
      let mut labels = Vec::new();
      let mut seen = HashSet::new();

      for case in cases {
         let label = out.new_label();

         for choice in &case.values {
            let at = &choice.place;
            let Some(known) = self.value(choice) else {
               self.error(at, "case values are constants");
               continue;
            };

            if !seen.insert(known) {
               self.error(at, format!("case {known} appears twice"));
            }

            let test = Test::Compare(
               "==".to_string(),
               Box::new(value.clone()),
               Box::new(Operand::number(at, known)),
            );
            let condition = Condition {
               place: at.clone(),
               test,
            };
            self.jump(out, &condition, &label, true);
         }

         labels.push(label);
      }

      if let Some(default) = default {
         self.statements(out, default, script);
      }

      out.op("Goto");
      out.target(&done, place);

      for (case, label) in cases.iter().zip(labels) {
         out.place(&label);

         if self.statements(out, &case.body, script) {
            out.op("Goto");
            out.target(&done, &case.place);
         }
      }

      out.place(&done);
   }

   fn assign(&mut self, out: &mut Emitter, place: &Place, name: &str, operator: &str, value: &Operand) {
      let number = self.variable(name, place);

      if self.language.index(VARIABLE_OPERATORS, operator).is_some() {
         if matches!(operator, "/=" | "%=") && self.value(value) == Some(0) {
            self.error(place, format!("{operator} 0 divides by zero"));
         }

         out.op("VarOp");
         out.word(VARIABLE_OPERATORS, operator);
         out.u16(number);
      } else {
         out.op(match operator {
            "=" => "SetVar",
            "+=" => "AddVar",
            _ => "SubVar",
         });
         out.u16(number);

         if operator == "=" {
            let known = self.value(value);
            self.check_range(name, place, known);
         }
      }

      self.emit_operand(out, value);
   }

   /// A message, or a `msgbox` with what its kind adds. The way is whether it is a box, its kind and its flags.
   fn message(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      text: &Text,
      way: (bool, Option<&str>, i64),
      result: Option<&str>,
   ) {
      let (is_box, kind, flags) = way;
      let lock = self.constant(if kind == Some("sign") {
         "kLockAll"
      } else {
         "kLockSelf"
      });

      if matches!(kind, Some("npc" | "sign")) {
         out.op("Lock");
         out.u8(lock);
      }

      if kind == Some("npc") {
         out.op("ObjectFace");
         self.emit_number(out, self.constant("kObjectSelf"));
         out.u8(self.constant("kFacePlayer"));
      }

      if flags != 0 {
         out.op("MessageEx");
         out.u8(flags);
      } else {
         out.op("Message");
      }

      self.emit_text(out, text);

      if let Some(result) = result.filter(|_| kind == Some("yesno")) {
         self.yes_no(out, place, result, "msgbox yesno");
      } else if is_box {
         out.op("WaitButton");
      }

      if matches!(kind, Some("npc" | "sign" | "autoclose")) {
         out.op("Release");
         out.u8(lock);
      }
   }

   fn yes_no(&mut self, out: &mut Emitter, place: &Place, result: &str, what: &str) {
      out.op("YesNo");
      let number = self.variable(result, place);
      out.u16(number);
      self.check_span(result, place, (0, 1), what);
   }

   fn choice(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      options: &[Text],
      cancel: Option<i64>,
      result: &str,
   ) {
      let count = options.len() as i64;
      let most = self.constant("kMaxChoices");

      if count > most {
         self.error(place, format!("a choice has at most {most} options"));
      }

      if cancel.is_some_and(|cancel| !(0..count).contains(&cancel)) {
         self.error(place, format!("cancel must be an option index 0-{}", count - 1));
      }

      out.op("Choice");
      let number = self.variable(result, place);
      out.u16(number);
      self.check_span(result, place, (0, count - 1), &format!("a choice of {count}"));
      out.u8(cancel.unwrap_or(self.constant("kNoCancel")));
      out.u8(count);

      for option in options {
         self.emit_text(out, option);
      }
   }

   /// A call of a function of the game. Gives whether the script waits for it.
   fn native(
      &mut self,
      out: &mut Emitter,
      place: &Place,
      name: &str,
      arguments: &[Operand],
      result: Option<&String>,
   ) -> bool {
      let declared = self.declarations.natives.get(name).map(|native| Signature {
         number: number_of(&self.declarations.natives, name).unwrap_or(0),
         parameters: native.value.parameters.len(),
         returns: native.value.returns,
         waits: native.value.waits,
      });
      let native = declared.unwrap_or_else(|| {
         let shown = repr_text(name);
         self.error(
            place,
            format!("unknown native {shown} (declare it with 'native {name}(...);')"),
         );
         Signature {
            number: 0,
            parameters: arguments.len(),
            returns: true,
            waits: false,
         }
      });

      if arguments.len() != native.parameters {
         self.error(
            place,
            format!(
               "{name} takes {} argument(s), not {}",
               native.parameters,
               arguments.len()
            ),
         );
      }

      if result.is_some() && !native.returns {
         self.error(place, format!("{name} returns no value"));
      }

      out.op("Native");
      out.u16(native.number);
      out.u8(arguments.len() as i64);
      self.emit_operands(out, arguments);
      let answer = self.variable_or_none(result, place);
      out.u16(answer);
      native.waits
   }
}

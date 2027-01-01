//! The finished effect logic of a battle, as the engine reads it.

use std::fmt::Write as _;

use super::assembler::instructions;
use super::compiler::{
   Compiler, HANDLER_PER_FOE, HANDLER_POINT, Handler, PROGRAM_ASKS, PROGRAM_DRAWS, PROGRAM_YIELDS,
};
use super::hooks::{HOOKS, PER_FOE_WORD, owner_kind_index};
use super::opcodes::Op;
use super::pure::PureHandler;

/// Most events the engine's table can hold.
const MAX_EVENTS: i64 = 0xFF;

/// A program in the bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankProgram {
   /// What messages call it.
   pub label: String,
   /// Its hook or phase; empty for a sub.
   pub hook: String,
   /// Where its code begins.
   pub offset: usize,
   /// How long its code is.
   pub length: usize,
   /// The operand stack it needs.
   pub stack: i64,
   /// The locals it needs.
   pub locals: i64,
   /// What it does: suspend, ask, draw.
   pub flags: i64,
   /// The most events it can emit.
   pub events: i64,
}

/// An owner in the bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankOwner {
   /// Its kind and name.
   pub name: String,
   /// The hooks it handles, a bit each.
   pub hooks: u128,
   /// The points it handles, a bit each.
   pub points: u128,
   /// Its number in its kind's list.
   pub id: i64,
   /// Its first handler.
   pub first: usize,
   /// Its tags, a bit each.
   pub tags: i64,
   /// How many handlers it has.
   pub count: usize,
   /// The number of its kind.
   pub kind: usize,
   /// Whether it is announced.
   pub flags: i64,
}

/// A point's handler in the bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BankPoint {
   /// What messages call it.
   pub label: String,
   /// The point.
   pub point: String,
   /// What it computes.
   pub handler: PureHandler,
}

/// The effect logic of a battle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bank {
   /// The code of all programs.
   pub code: Vec<u8>,
   /// The programs.
   pub programs: Vec<BankProgram>,
   /// The handlers, owner by owner.
   pub handlers: Vec<Handler>,
   /// The owners.
   pub owners: Vec<BankOwner>,
   /// The points' handlers.
   pub points: Vec<BankPoint>,
   /// The names of the points, by number.
   pub point_names: Vec<String>,
}

/// The bit of a number in a mask.
fn bit(number: i64) -> u128 {
   1_u128.checked_shl(number as u32).unwrap_or_default()
}

impl Bank {
   /// Whether a program puts something off to a later turn.
   pub fn delays(&self) -> bool {
      let mut found = instructions(&self.code).into_iter();
      found.any(|instruction| matches!(instruction.op, Op::Delay | Op::DelayHit))
   }

   /// The bank of what was compiled without an error.
   pub fn new(compiler: &Compiler<'_>) -> Self {
      let mut bank = Self {
         point_names: compiler.catalog.points.keys().cloned().collect(),
         ..Self::default()
      };

      for program in &compiler.programs {
         bank.programs.push(BankProgram {
            label: program.label.clone(),
            hook: program.hook.to_string(),
            offset: bank.code.len(),
            length: program.code.len(),
            stack: program.max_stack,
            locals: program.locals,
            flags: program.flags,
            events: program.events.min(MAX_EVENTS),
         });
         bank.code.extend(&program.code);
      }

      for owner in &compiler.owners {
         let masks = |is_point: bool| {
            owner
               .handlers
               .iter()
               .filter(|handler| (handler.flags & HANDLER_POINT != 0) == is_point)
               .fold(0, |mask, handler| mask | bit(handler.hook))
         };
         bank.owners.push(BankOwner {
            name: format!("{} {}", owner.kind, owner.name),
            hooks: masks(false),
            points: masks(true),
            id: owner.id,
            first: bank.handlers.len(),
            tags: owner.tags,
            count: owner.handlers.len(),
            kind: owner_kind_index(owner.kind).unwrap_or_default(),
            flags: owner.flags,
         });
         bank.handlers.extend(&owner.handlers);
      }

      bank.points = compiler
         .points
         .iter()
         .map(|point| BankPoint {
            label: point.label.clone(),
            point: point.point.to_string(),
            handler: point.handler.clone(),
         })
         .collect();
      bank
   }

   /// The code of a program.
   pub fn code_of(&self, program: &BankProgram) -> &[u8] {
      &self.code[program.offset..program.offset + program.length]
   }

   /// The bank in words, for reading.
   pub fn listing(&self) -> String {
      let mut out = String::new();

      for (index, program) in self.programs.iter().enumerate() {
         let BankProgram {
            label,
            length,
            stack,
            locals,
            events,
            ..
         } = program;
         let words = [
            (PROGRAM_YIELDS, "yields"),
            (PROGRAM_ASKS, "asks"),
            (PROGRAM_DRAWS, "rng"),
         ];
         let marks: String = words
            .iter()
            .filter(|(bit, _)| program.flags & bit != 0)
            .map(|(_, word)| format!(", {word}"))
            .collect();
         let _ = writeln!(
            out,
            "program {index}: {label} (bytes {length}, stack {stack}, locals {locals}, events {events}{marks})"
         );

         for instruction in instructions(self.code_of(program)) {
            let values: Vec<String> = instruction.values.iter().map(i64::to_string).collect();
            let gap = if values.is_empty() { "" } else { "  " };
            let _ = writeln!(
               out,
               "   {:04}  {:?}{gap}{}",
               instruction.at,
               instruction.op,
               values.join(" ")
            );
         }
      }

      for owner in &self.owners {
         let handlers: Vec<String> = self.handlers[owner.first..owner.first + owner.count]
            .iter()
            .map(|handler| self.handler_shown(handler))
            .collect();
         let _ = writeln!(
            out,
            "owner {} (id {}, tags 0x{:04X}, flags {}): {}",
            owner.name,
            owner.id,
            owner.tags,
            owner.flags,
            handlers.join("; ")
         );
      }

      if out.is_empty() {
         out.push('\n');
      }

      out
   }

   /// A handler in words.
   fn handler_shown(&self, handler: &Handler) -> String {
      let hook = handler.hook as usize;

      if handler.flags & HANDLER_POINT != 0 {
         let point = self.point_names.get(hook).map_or("", String::as_str);
         return format!("point {point} -> fn {}", handler.program);
      }

      let mark = if handler.flags & HANDLER_PER_FOE != 0 {
         format!(" {PER_FOE_WORD}")
      } else {
         String::new()
      };
      format!("{}{mark} -> program {}", HOOKS[hook].name, handler.program)
   }
}

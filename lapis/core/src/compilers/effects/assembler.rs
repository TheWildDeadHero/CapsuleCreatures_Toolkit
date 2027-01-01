//! Puts bytecode together, and reads it back.

use std::collections::HashMap;

use super::arithmetic::saturate;
use super::messages::SourceError;
use super::opcodes::{INSTRUCTIONS, Op, Operand};
use super::primitives::EFFECT_LOCALS;
use super::references::{INT8_MAX, INT8_MIN};

/// A subject that is a local starts here.
pub(super) const SUBJECT_LOCAL: i64 = 0x10;

/// The bit of a subject that means its side.
pub const SUBJECT_SIDE: i64 = 0x80;

/// The bits of a subject without its side.
pub const SUBJECT_MASK: i64 = 0x7F;

/// The numbers two bytes can hold.
const MEDIUM_RANGE: std::ops::RangeInclusive<i64> = i16::MIN as i64..=i16::MAX as i64;

/// A place in a program that is not known yet.
#[derive(Clone, Copy, Debug)]
pub(super) struct Label(usize);

/// The code of a program while it grows.
#[derive(Debug, Default)]
pub(super) struct Assembler {
   /// The code so far.
   code: Vec<u8>,
   /// Where the labels are, once they are placed.
   labels: Vec<Option<usize>>,
   /// Where labels are to be written, and which.
   patches: Vec<(usize, Label)>,
   /// Where the code names locals.
   pub local_places: Vec<usize>,
}

impl Assembler {
   /// A new label.
   pub fn label(&mut self) -> Label {
      self.labels.push(None);
      Label(self.labels.len() - 1)
   }

   /// Places a label at the present end of the code.
   pub fn place(&mut self, label: Label) {
      self.labels[label.0] = Some(self.code.len());
   }

   /// Adds an instruction.
   pub fn emit(&mut self, op: Op, operands: &[i64]) {
      self.code.push(op as u8);
      self.write_operands(op, operands);
   }

   /// Adds an instruction that ends with a jump to a label.
   pub fn jump(&mut self, op: Op, operands: &[i64], target: Label) {
      self.emit(op, operands);
      self.patches.push((self.code.len(), target));
      self.code.extend([0; 2]);
   }

   /// The end of the code: a place to jump back to.
   pub fn here(&self) -> i64 {
      self.code.len() as i64
   }

   /// Adds an instruction's operands.
   fn write_operands(&mut self, op: Op, operands: &[i64]) {
      for (kind, &value) in op.info().operands.iter().zip(operands) {
         let local_subjects = SUBJECT_LOCAL..SUBJECT_LOCAL + EFFECT_LOCALS;
         let names_local = match kind {
            Operand::Local => true,
            Operand::Subject => local_subjects.contains(&(value & SUBJECT_MASK)),
            _ => false,
         };

         if names_local {
            self.local_places.push(self.code.len());
         }

         self.code.extend(value.to_le_bytes().iter().take(kind.size()));
      }
   }

   /// Adds the push of a number, in as few bytes as it needs.
   pub fn push(&mut self, value: i64) {
      let value = saturate(value.into());
      let op = if (INT8_MIN..=INT8_MAX).contains(&value) {
         Op::Push8
      } else if MEDIUM_RANGE.contains(&value) {
         Op::Push16
      } else {
         Op::Push32
      };
      self.emit(op, &[value]);
   }

   /// The finished code, with its jumps.
   pub fn finish(&mut self) -> Vec<u8> {
      for (at, label) in &self.patches {
         let target = self.labels[label.0].unwrap_or_default() as u16;
         self.code[*at..at + 2].copy_from_slice(&target.to_le_bytes());
      }

      std::mem::take(&mut self.code)
   }
}

/// An instruction in finished code.
pub(super) struct Decoded {
   /// Where it is.
   pub at: usize,
   /// Which one it is.
   pub op: Op,
   /// Its operands.
   pub values: Vec<i64>,
}

/// The instructions of finished code.
pub(super) fn instructions(code: &[u8]) -> Vec<Decoded> {
   let mut found = Vec::new();
   let mut at = 0;

   while let Some(info) = code.get(at).and_then(|&op| INSTRUCTIONS.get(usize::from(op))) {
      let mut next = at + 1;
      let mut values = Vec::new();

      for kind in info.operands {
         let bytes = code.get(next..next + kind.size()).unwrap_or_default();
         let is_negative = kind.is_signed() && bytes.last().is_some_and(|&byte| byte >= 0x80);
         let mut wide = if is_negative { [u8::MAX; 8] } else { [0; 8] };
         wide[..bytes.len()].copy_from_slice(bytes);
         values.push(i64::from_le_bytes(wide));
         next += kind.size();
      }

      found.push(Decoded {
         at,
         op: info.op,
         values,
      });
      at = next;
   }

   found
}

/// An error of the compiler itself.
fn internal(message: String) -> SourceError {
   SourceError::placeless(format!("internal: {message}"))
}

/// The most operand stack a program uses with the programs it calls. Refuses code whose stack does not come out the
/// same on every way through it.
pub(super) fn prove_stack(code: &[u8], callee_stack: &HashMap<i64, i64>) -> Result<i64, SourceError> {
   let decoded = instructions(code);
   let index: HashMap<usize, usize> = decoded
      .iter()
      .enumerate()
      .map(|(index, instruction)| (instruction.at, index))
      .collect();
   let mut depths = HashMap::from([(0, 0_i64)]);
   let mut waiting = vec![0];
   let mut peak = 0;

   while let Some(at) = waiting.pop() {
      let depth = depths[&at];
      let position = *index
         .get(&at)
         .ok_or_else(|| internal(format!("no instruction at {at}")))?;
      let Decoded { op, values, .. } = &decoded[position];
      let info = op.info();
      let pops = match op {
         Op::Pick => info.pops + values[0],
         Op::SetTypes => info.pops + values[1],
         _ => info.pops,
      };

      if depth < pops {
         return Err(internal(format!("stack underflow at {at} ({op:?})")));
      }

      let after = depth - pops + info.pushes;
      peak = peak.max(after);

      if *op == Op::Call {
         peak = peak.max(depth + callee_stack.get(&values[0]).copied().unwrap_or_default());
      }

      let following = decoded
         .get(position + 1)
         .filter(|_| !op.ends_run() && *op != Op::Jmp)
         .map(|next| next.at);
      let target = info
         .operands
         .iter()
         .position(|kind| *kind == Operand::Offset)
         .map(|operand| values[operand] as usize);

      for next in following.into_iter().chain(target) {
         match depths.get(&next) {
            Some(known) if *known != after => {
               let message = format!("stack depth {known} and {after} meet at {next}");
               return Err(internal(message));
            }
            Some(_) => {}
            None => {
               depths.insert(next, after);
               waiting.push(next);
            }
         }
      }
   }

   Ok(peak)
}

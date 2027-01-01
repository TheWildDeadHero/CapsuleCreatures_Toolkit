//! The effect bytecode's instructions, in the engine's order, and the sizes of their operands.

/// What an operand holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operand {
   /// A number of one byte with a sign.
   Small,
   /// A number of two bytes with a sign.
   Medium,
   /// A number of four bytes with a sign.
   Large,
   /// A local's slot.
   Local,
   /// The place of an instruction.
   Offset,
   /// A battler, the move, the field or a side.
   Subject,
   /// The number of a program.
   Program,
   /// A number of one byte.
   Byte,
   /// The number of a text.
   Text,
}

impl Operand {
   /// How many bytes it takes.
   pub fn size(self) -> usize {
      match self {
         Operand::Large => 4,
         Operand::Medium | Operand::Offset | Operand::Program | Operand::Text => 2,
         _ => 1,
      }
   }

   /// Whether it has a sign.
   pub fn is_signed(self) -> bool {
      matches!(self, Operand::Small | Operand::Medium | Operand::Large)
   }
}

/// An instruction. The order is the engine's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "the engine also has instructions no logic compiles to")]
pub(super) enum Op {
   End,
   Push8,
   Push16,
   Push32,
   Dup,
   Drop,
   Swap,
   Load,
   Store,
   Add,
   Sub,
   Mul,
   Div,
   Mod,
   Neg,
   Abs,
   Min,
   Max,
   Clamp,
   MulQ8,
   Shl,
   Shr,
   Pick,
   Eq,
   Ne,
   Lt,
   Le,
   Gt,
   Ge,
   Not,
   Jmp,
   Jz,
   Jnz,
   Loop,
   ForEach,
   Next,
   Call,
   Ret,
   Yield,
   Stop,
   Fail,
   Get,
   Has,
   Subj,
   RoleGet,
   Set,
   RoleSet,
   Rand,
   Between,
   Chance,
   Damage,
   DamageHp,
   SelfHit,
   Heal,
   Inflict,
   Cure,
   Stage,
   VolOn,
   VolOff,
   SideOn,
   SideOff,
   FieldOn,
   FieldOff,
   Weather,
   Switch,
   Lock,
   Unlock,
   UseMove,
   SetTarget,
   Credit,
   ConsumeItem,
   SetItem,
   SetPassive,
   SetTypes,
   Modify,
   Immune,
   Block,
   Text,
   Say,
   Announce,
   Cue,
   Ask,
   SayAt,
   Restore,
   Raise,
   Odds,
   ResetStages,
   Delay,
   Reward,
   EndBattle,
   Teach,
   CallMove,
   DelayHit,
   Absorb,
   Recruit,
   Form,
   Transform,
   Train,
   Encounter,
   FieldEffect,
   Inherit,
   RecruitRate,
   TransformsWith,
   KeepItem,
}

/// How an instruction reads and changes the operand stack.
pub(super) struct Instruction {
   /// Which one it is.
   pub op: Op,
   /// Its operands in the code.
   pub operands: &'static [Operand],
   /// Values it takes from the stack.
   pub pops: i64,
   /// Values it leaves on the stack.
   pub pushes: i64,
}

/// Every instruction by its number.
pub(super) const INSTRUCTIONS: [Instruction; 104] = [
   Instruction {
      op: Op::End,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Push8,
      operands: &[Operand::Small],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Push16,
      operands: &[Operand::Medium],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Push32,
      operands: &[Operand::Large],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Dup,
      operands: &[],
      pops: 1,
      pushes: 2,
   },
   Instruction {
      op: Op::Drop,
      operands: &[],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Swap,
      operands: &[],
      pops: 2,
      pushes: 2,
   },
   Instruction {
      op: Op::Load,
      operands: &[Operand::Local],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Store,
      operands: &[Operand::Local],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Add,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Sub,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Mul,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Div,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Mod,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Neg,
      operands: &[],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Abs,
      operands: &[],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Min,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Max,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Clamp,
      operands: &[],
      pops: 3,
      pushes: 1,
   },
   Instruction {
      op: Op::MulQ8,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Shl,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Shr,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Pick,
      operands: &[Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Eq,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Ne,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Lt,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Le,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Gt,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Ge,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Not,
      operands: &[],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Jmp,
      operands: &[Operand::Offset],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Jz,
      operands: &[Operand::Offset],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Jnz,
      operands: &[Operand::Offset],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Loop,
      operands: &[Operand::Local, Operand::Offset],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::ForEach,
      operands: &[Operand::Byte, Operand::Subject, Operand::Local, Operand::Offset],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Next,
      operands: &[Operand::Local, Operand::Offset],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Call,
      operands: &[Operand::Program],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Ret,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Yield,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Stop,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Fail,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Get,
      operands: &[Operand::Byte, Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Has,
      operands: &[Operand::Byte, Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Subj,
      operands: &[Operand::Subject],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::RoleGet,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Set,
      operands: &[Operand::Byte, Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::RoleSet,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Rand,
      operands: &[],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Between,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Chance,
      operands: &[],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Damage,
      operands: &[],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::DamageHp,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::SelfHit,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Heal,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Inflict,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Cure,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Stage,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::VolOn,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::VolOff,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::SideOn,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::SideOff,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::FieldOn,
      operands: &[Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::FieldOff,
      operands: &[Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Weather,
      operands: &[Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Switch,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Lock,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Unlock,
      operands: &[Operand::Subject],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::UseMove,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::SetTarget,
      operands: &[],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Credit,
      operands: &[],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::ConsumeItem,
      operands: &[Operand::Subject],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::SetItem,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::SetPassive,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::SetTypes,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Modify,
      operands: &[Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Immune,
      operands: &[],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Block,
      operands: &[Operand::Text],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Text,
      operands: &[Operand::Text],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Say,
      operands: &[Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Announce,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Cue,
      operands: &[Operand::Byte],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Ask,
      operands: &[Operand::Byte, Operand::Subject],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::SayAt,
      operands: &[Operand::Byte, Operand::Subject, Operand::Subject],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::Restore,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Raise,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Odds,
      operands: &[],
      pops: 4,
      pushes: 1,
   },
   Instruction {
      op: Op::ResetStages,
      operands: &[Operand::Subject],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Delay,
      operands: &[Operand::Subject],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::Reward,
      operands: &[],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::EndBattle,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Teach,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::CallMove,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 0,
   },
   Instruction {
      op: Op::DelayHit,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Absorb,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
   Instruction {
      op: Op::Recruit,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Form,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Transform,
      operands: &[Operand::Subject],
      pops: 0,
      pushes: 1,
   },
   Instruction {
      op: Op::Train,
      operands: &[Operand::Subject, Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Encounter,
      operands: &[Operand::Byte, Operand::Byte],
      pops: 3,
      pushes: 0,
   },
   Instruction {
      op: Op::FieldEffect,
      operands: &[Operand::Byte],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::Inherit,
      operands: &[Operand::Subject, Operand::Byte, Operand::Byte],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::RecruitRate,
      operands: &[Operand::Subject],
      pops: 2,
      pushes: 1,
   },
   Instruction {
      op: Op::TransformsWith,
      operands: &[Operand::Subject],
      pops: 1,
      pushes: 1,
   },
   Instruction {
      op: Op::KeepItem,
      operands: &[],
      pops: 0,
      pushes: 0,
   },
];

impl Op {
   /// What the instruction does with the stack, and its operands.
   pub fn info(self) -> &'static Instruction {
      &INSTRUCTIONS[self as usize]
   }

   /// Whether the program never goes on after it.
   pub fn ends_run(self) -> bool {
      matches!(
         self,
         Op::End | Op::Ret | Op::Stop | Op::Fail | Op::Immune | Op::Block
      )
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn instructions_are_at_their_numbers() {
      for (number, instruction) in INSTRUCTIONS.iter().enumerate() {
         assert_eq!(instruction.op as usize, number);
      }
   }
}

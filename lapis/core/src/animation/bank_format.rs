//! The layout of an animation script bank: header, symbols, commands and their operands.

use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// "CANM" as a little-endian u32.
pub const MAGIC: u32 = 0x4D4E_4143;
/// Format version.
pub const VERSION: u16 = 1;
/// Bytes of the header.
pub const HEADER_BYTES: usize = 44;
/// Header flag: every symbol carries its game index.
pub const FLAG_INDEXED: u16 = 1;
/// Sections start on a multiple of this.
pub const SECTION_ALIGN: usize = 4;
/// Bytes of a script entry.
pub const SCRIPT_ENTRY_BYTES: usize = 8;
/// Bytes of a symbol.
pub const SYMBOL_BYTES: usize = 8;
/// Bytes of an opcode entry.
pub const OPCODE_BYTES: usize = 12;
/// A string offset that names nothing.
pub const NO_NAME: u32 = 0xFFFF_FFFF;
/// A symbol index before binding.
pub const UNBOUND: u16 = 0xFFFF;
/// Arguments a command passes at most.
pub const MAX_ARGS: usize = 8;
/// First opcode of a game's own commands.
pub const FIRST_GAME_OPCODE: u8 = 0x40;

/// Symbol kinds in bank order.
pub const KINDS: [&str; 5] = ["template", "task", "sound_task", "callback", "data"];
/// The operand letter of each symbol kind.
const KIND_LETTERS: [char; 5] = ['T', 'K', 'S', 'C', 'D'];

/// The engine's own commands in opcode order: name and operand letters.
pub const GENERIC_COMMANDS: [(&str, &str); 20] = [
   ("end", ""),
   ("delay", "b"),
   ("wait_visual", ""),
   ("wait_sound", ""),
   ("jump", "a"),
   ("call", "a"),
   ("return", ""),
   ("set_arg", "bs"),
   ("jump_if_arg_eq", "bsa"),
   ("create_sprite", "Tbv"),
   ("create_task", "Kbv"),
   ("create_sound_task", "Sbv"),
   ("load_gfx", "h"),
   ("unload_gfx", "h"),
   ("play_se", "hc"),
   ("set_blend", "bbbbb"),
   ("blend_off", ""),
   ("bg_show", "bb"),
   ("bg_scroll", "bss"),
   ("nop", ""),
];

/// What one operand letter stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperandKind {
   /// A number.
   Number {
      /// Its bytes.
      bytes: usize,
      /// Whether it can be below 0.
      signed: bool,
   },
   /// An address in the code.
   Address,
   /// A symbol of a kind ([`KINDS`]).
   Symbol(u8),
   /// A list of numbers.
   Arguments,
}

impl OperandKind {
   /// The operand of a signature letter.
   pub fn of(letter: char) -> Option<Self> {
      let number = |bytes, signed| Some(Self::Number { bytes, signed });

      match letter {
         'b' => number(1, false),
         'c' => number(1, true),
         'h' => number(2, false),
         's' => number(2, true),
         'w' => number(4, false),
         'a' => Some(Self::Address),
         'v' => Some(Self::Arguments),
         _ => {
            let kind = KIND_LETTERS.iter().position(|&own| own == letter)?;
            Some(Self::Symbol(kind as u8))
         }
      }
   }

   /// Bytes of an operand; an argument list has no fixed size.
   pub fn bytes(self) -> Option<usize> {
      match self {
         Self::Number { bytes, .. } => Some(bytes),
         Self::Address => Some(4),
         Self::Symbol(_) => Some(2),
         Self::Arguments => None,
      }
   }

   /// The smallest and the largest value.
   pub fn limits(self) -> (i128, i128) {
      let (bytes, signed) = match self {
         Self::Number { bytes, signed } => (bytes, signed),
         Self::Address => (4, false),
         Self::Symbol(_) => (2, false),
         Self::Arguments => (2, true),
      };
      let count = 1i128 << (bytes * 8);

      if signed {
         (-count / 2, count / 2 - 1)
      } else {
         (0, count - 1)
      }
   }
}

/// The letter of a symbol kind.
pub fn kind_letter(kind: u8) -> char {
   KIND_LETTERS[usize::from(kind)]
}

/// The opcode of one of the engine's own commands.
pub fn generic_opcode(name: &str) -> Option<u8> {
   GENERIC_COMMANDS
      .iter()
      .position(|(known, _)| *known == name)
      .map(|at| at as u8)
}

/// Rounds a byte count up to where the next section starts.
pub fn aligned(size: usize) -> usize {
   size.next_multiple_of(SECTION_ALIGN)
}

/// Refuses a signature with unknown letters.
pub fn check_signature(signature: &str) -> Outcome<()> {
   match signature
      .chars()
      .find(|&letter| OperandKind::of(letter).is_none())
   {
      Some(letter) => refuse!(
         "unknown operand letter {} in signature {}",
         repr_text(&letter.to_string()),
         repr_text(signature)
      ),
      None => Ok(()),
   }
}

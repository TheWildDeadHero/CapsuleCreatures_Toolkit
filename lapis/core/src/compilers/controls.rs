//! The controls a text may hold: what a printer does besides drawing glyphs.

use super::text_encoder::{CODE_CONTROL, CODE_END, CODE_PAGE_BREAK, CODE_PROMPT};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::python_text::{BY_PREFIX, stripped, whole_number};
use crate::refuse;

/// Controls that are a code of their own, by their names in markup.
pub const CONTROLS: [(&str, u8); 2] = [("prompt", CODE_PROMPT), ("page", CODE_PAGE_BREAK)];

/// Codes of a control before its arguments.
pub const CONTROL_HEAD: usize = 2;

/// Codes of a placeholder.
pub const PLACEHOLDER_CODES: usize = 2;

/// Parts the arguments of a control.
const ARGUMENT_SEPARATOR: char = ',';

/// Bits of an argument's byte.
const BYTE_BITS: usize = 8;

/// A control written as [`CODE_CONTROL`], its byte and its arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
   /// Name in markup.
   pub name: &'static str,
   /// The byte that names it in a text.
   pub byte: u8,
   /// Bytes of each argument.
   pub widths: &'static [usize],
}

impl Control {
   const fn new(name: &'static str, byte: u8, widths: &'static [usize]) -> Self {
      Self { name, byte, widths }
   }

   /// Bytes of all its arguments.
   pub fn argument_bytes(&self) -> usize {
      self.widths.iter().sum()
   }
}

/// Every control with a byte of its own.
pub const CONTROL_CODES: [Control; 28] = [
   Control::new("color", 0x01, &[1]),
   Control::new("highlight", 0x02, &[1]),
   Control::new("shadow", 0x03, &[1]),
   Control::new("colors", 0x04, &[1, 1, 1]),
   Control::new("palette", 0x05, &[1]),
   Control::new("font", 0x06, &[1]),
   Control::new("reset_font", 0x07, &[]),
   Control::new("pause", 0x08, &[1]),
   Control::new("wait_button", 0x09, &[]),
   Control::new("wait_se", 0x0A, &[]),
   Control::new("bgm", 0x0B, &[2]),
   Control::new("escape", 0x0C, &[1]),
   Control::new("shift_right", 0x0D, &[1]),
   Control::new("shift_down", 0x0E, &[1]),
   Control::new("fill", 0x0F, &[]),
   Control::new("se", 0x10, &[2]),
   Control::new("clear", 0x11, &[1]),
   Control::new("skip_to", 0x12, &[1]),
   Control::new("clear_to", 0x13, &[1]),
   Control::new("min_spacing", 0x14, &[1]),
   Control::new("lang_jp", 0x15, &[]),
   Control::new("lang_en", 0x16, &[]),
   Control::new("pause_music", 0x17, &[]),
   Control::new("resume_music", 0x18, &[]),
   Control::new("scroll", 0x19, &[]),
   Control::new("icon", 0x1A, &[1]),
   Control::new("name_end", 0x1B, &[]),
   Control::new("dynamic", 0x1C, &[1]),
];

/// The codes of a control with its arguments as written ("2,1,3"), each argument's low byte first.
pub fn control_codes(control: &Control, arguments: &str, place: &str) -> Outcome<Vec<u8>> {
   let name = control.name;
   let values: Vec<&str> = if arguments.is_empty() {
      Vec::new()
   } else {
      arguments.split(ARGUMENT_SEPARATOR).map(stripped).collect()
   };

   if values.len() != control.widths.len() {
      refuse!("{place}: {{{name}}} takes {} argument(s)", control.widths.len());
   }

   let mut codes = vec![CODE_CONTROL, control.byte];

   for (value, &width) in values.into_iter().zip(control.widths) {
      let Some(number) = whole_number(value, BY_PREFIX) else {
         refuse!("{place}: {{{name}}}: {} is not a number", repr_text(value));
      };

      if !(0..1 << (BYTE_BITS * width)).contains(&number) {
         refuse!("{place}: {{{name}}}: {number} does not fit {width} byte(s)");
      }

      for byte in number.to_le_bytes().into_iter().take(width) {
         if byte == CODE_END {
            refuse!("{place}: {{{name}}}: an argument byte of 0xFF would read as the end of the text");
         }

         codes.push(byte);
      }
   }

   Ok(codes)
}

/// How many codes the control at a position takes.
pub fn control_length(codes: &[u8], at: usize) -> usize {
   let Some(&byte) = codes.get(at + 1) else {
      return 1;
   };
   let control = CONTROL_CODES.iter().find(|control| control.byte == byte);
   CONTROL_HEAD + control.map_or(0, Control::argument_bytes)
}

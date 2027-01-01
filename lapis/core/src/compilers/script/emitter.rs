//! The bytecode of one script while it is written, with its labels and the branches to them.

use std::collections::HashMap;

use super::diagnostics::Place;
use super::language::Language;

/// Mask of a byte operand.
const U8_MASK: i64 = 0xFF;

/// Mask of a 16-bit operand.
const U16_MASK: i64 = 0xFFFF;

/// Mask of a 32-bit operand.
const U32_MASK: i64 = 0xFFFF_FFFF;

/// A branch to patch once its label is placed.
pub struct Branch {
   /// Where its 16-bit target stands.
   pub at: usize,
   /// The label.
   pub label: String,
   /// The statement it belongs to.
   pub place: Place,
   /// Whether a `goto` made it: one that names a script becomes a jump.
   pub is_goto: bool,
}

/// The bytecode of one script.
pub struct Emitter<'a> {
   language: &'a Language,
   /// The bytes so far.
   pub code: Vec<u8>,
   /// The labels and where they stand.
   pub labels: HashMap<String, usize>,
   /// The branches.
   pub branches: Vec<Branch>,
   made: usize,
}

impl<'a> Emitter<'a> {
   /// An empty script.
   pub fn new(language: &'a Language) -> Self {
      Self {
         language,
         code: Vec::new(),
         labels: HashMap::new(),
         branches: Vec::new(),
         made: 0,
      }
   }

   /// A label of its own; no source can write its name.
   pub fn new_label(&mut self) -> String {
      self.made += 1;
      format!(".L{}", self.made)
   }

   /// Places a label here.
   pub fn place(&mut self, label: &str) {
      self.labels.insert(label.to_string(), self.code.len());
   }

   /// Writes an opcode.
   pub fn op(&mut self, name: &str) {
      self.code.push(self.language.opcode(name));
   }

   /// Turns the opcode at a place into another.
   pub fn replace_op(&mut self, at: usize, name: &str) {
      self.code[at] = self.language.opcode(name);
   }

   /// Writes a byte.
   pub fn u8(&mut self, value: i64) {
      self.code.push((value & U8_MASK) as u8);
   }

   /// Writes 16 bits.
   pub fn u16(&mut self, value: i64) {
      self.code.extend(((value & U16_MASK) as u16).to_le_bytes());
   }

   /// Writes 32 bits.
   pub fn u32(&mut self, value: i64) {
      self.code.extend(((value & U32_MASK) as u32).to_le_bytes());
   }

   /// Writes a branch target.
   pub fn target(&mut self, label: &str, place: &Place) {
      self.branch(label, place, false);
   }

   /// Writes the target of a `goto`, which may name another script.
   pub fn goto(&mut self, label: &str, place: &Place) {
      self.branch(label, place, true);
   }

   fn branch(&mut self, label: &str, place: &Place, is_goto: bool) {
      self.branches.push(Branch {
         at: self.code.len(),
         label: label.to_string(),
         place: place.clone(),
         is_goto,
      });
      self.u16(0);
   }

   /// Writes a 16-bit value over the one at a place.
   pub fn patch(&mut self, at: usize, value: usize) {
      self.code[at..at + 2].copy_from_slice(&((value as i64 & U16_MASK) as u16).to_le_bytes());
   }

   /// The place of a word in a kind enum, written as a byte.
   pub fn word(&mut self, kind: &str, word: &str) {
      let index = self.language.index(kind, word);
      debug_assert!(index.is_some(), "{kind} has no word {word}");
      self.code.push(index.unwrap_or_default());
   }
}

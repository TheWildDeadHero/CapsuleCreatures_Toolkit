//! Writes animation script banks: symbols, a game's commands, scripts, labels and commands.

use std::collections::BTreeMap;

use indexmap::IndexMap;

use super::bank_format::*;
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// Scripts and symbols a bank holds at most.
const MAX_ENTRIES: usize = 0xFFFF;

/// An operand to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operand {
   /// A number, or an address.
   Number(i128),
   /// A label, or a symbol's name.
   Name(String),
   /// An argument list.
   Arguments(Vec<i128>),
}

struct Symbol {
   kind: u8,
   name: String,
   index: Option<i128>,
}

/// A bank being written.
#[derive(Default)]
pub struct BankWriter {
   symbols: Vec<Symbol>,
   commands: BTreeMap<u8, (String, String)>,
   command_names: IndexMap<String, u8>,
   scripts: Vec<(String, String)>,
   labels: IndexMap<String, usize>,
   code: Vec<u8>,
   label_uses: Vec<(usize, String)>,
}

fn ranged(value: i128, kind: OperandKind) -> Outcome<i128> {
   let (low, high) = kind.limits();

   if !(low..=high).contains(&value) {
      refuse!("value {value} outside {low}..{high}");
   }

   Ok(value)
}

fn push_number(out: &mut Vec<u8>, value: i128, bytes: usize) {
   out.extend(&value.to_le_bytes()[..bytes]);
}

/// The strings section: each text once.
#[derive(Default)]
struct Strings {
   bytes: Vec<u8>,
   offsets: IndexMap<String, u32>,
}

impl Strings {
   fn add(&mut self, text: &str) -> Outcome<u32> {
      if let Some(&known) = self.offsets.get(text) {
         return Ok(known);
      }

      if let Some((at, c)) = text.chars().enumerate().find(|(_, c)| !c.is_ascii()) {
         let shown = match c as u32 {
            code @ ..=0xFF => format!("\\x{code:02x}"),
            code @ ..=0xFFFF => format!("\\u{code:04x}"),
            code => format!("\\U{code:08x}"),
         };
         refuse!(
            "'ascii' codec can't encode character '{shown}' in position {at}: ordinal not in range(128)"
         );
      }

      let offset = self.bytes.len() as u32;
      self.offsets.insert(text.to_string(), offset);
      self.bytes.extend(text.bytes());
      self.bytes.push(0);
      Ok(offset)
   }
}

impl BankWriter {
   /// A symbol, made on first use; a later call may give its game index. Gives its position.
   pub fn symbol(&mut self, kind: &str, name: &str, index: Option<i128>) -> Outcome<usize> {
      match KINDS.iter().position(|known| *known == kind) {
         Some(kind) => self.symbol_of(kind as u8, name, index),
         None => refuse!("tuple.index(x): x not in tuple"),
      }
   }

   fn symbol_of(&mut self, kind: u8, name: &str, index: Option<i128>) -> Outcome<usize> {
      let known = self
         .symbols
         .iter()
         .position(|symbol| symbol.kind == kind && symbol.name == name);

      if let Some(at) = known {
         match (self.symbols[at].index, index) {
            (Some(known), Some(index)) if known != index => {
               refuse!("symbol {} given two indices ({known}, {index})", repr_text(name))
            }
            (_, Some(index)) => self.symbols[at].index = Some(index),
            _ => {}
         }

         return Ok(at);
      }

      if self.symbols.len() > MAX_ENTRIES {
         refuse!("too many symbols");
      }

      self.symbols.push(Symbol {
         kind,
         name: name.to_string(),
         index,
      });
      Ok(self.symbols.len() - 1)
   }

   /// Declares a command of the game.
   pub fn command(&mut self, opcode: i128, name: &str, signature: &str) -> Outcome<()> {
      let first = i128::from(FIRST_GAME_OPCODE);
      let last = i128::from(u8::MAX);

      if !(first..=last).contains(&opcode) {
         let shown = if opcode < 0 {
            format!("-{:#x}", -opcode)
         } else {
            format!("{opcode:#x}")
         };
         refuse!("game opcode {shown} outside {first:#x}-{last:#x}");
      }

      if generic_opcode(name).is_some() {
         refuse!("game opcode name {} is a generic command's", repr_text(name));
      }

      check_signature(signature)?;
      let opcode = opcode as u8;
      let command = (name.to_string(), signature.to_string());

      if self.commands.get(&opcode).is_some_and(|known| *known != command) {
         refuse!("opcode {opcode:#x} declared twice");
      }

      self.commands.insert(opcode, command);
      self.command_names.insert(name.to_string(), opcode);
      Ok(())
   }

   /// Names the address of the next command.
   pub fn label(&mut self, name: &str) -> Outcome<()> {
      if self.labels.contains_key(name) {
         refuse!("label {} defined twice", repr_text(name));
      }

      self.labels.insert(name.to_string(), self.code.len());
      Ok(())
   }

   /// A script that starts at a label, or at the next command, which then gets the script's name as its label.
   pub fn script(&mut self, name: &str, label: Option<&str>) -> Outcome<()> {
      if label.is_none() && !self.labels.contains_key(name) {
         self.label(name)?;
      }

      if self.scripts.len() >= MAX_ENTRIES {
         refuse!("too many scripts");
      }

      self
         .scripts
         .push((name.to_string(), label.unwrap_or(name).to_string()));
      Ok(())
   }

   /// The opcode and the operand letters of a command.
   pub fn signature_of(&self, name: &str) -> Outcome<(u8, String)> {
      if let Some(opcode) = generic_opcode(name) {
         return Ok((opcode, GENERIC_COMMANDS[usize::from(opcode)].1.to_string()));
      }

      match self.command_names.get(name) {
         Some(opcode) => Ok((*opcode, self.commands[opcode].1.clone())),
         None => refuse!("unknown command {}", repr_text(name)),
      }
   }

   /// Writes a command with an operand for each letter of its signature. Gives its address.
   pub fn emit(&mut self, name: &str, operands: &[Operand]) -> Outcome<usize> {
      let (opcode, signature) = self.signature_of(name)?;

      if operands.len() != signature.chars().count() {
         refuse!(
            "{} takes {} operands ({}), got {}",
            repr_text(name),
            signature.chars().count(),
            repr_text(&signature),
            operands.len()
         );
      }

      let address = self.code.len();
      let mut bytes = vec![opcode];

      for (kind, operand) in signature.chars().filter_map(OperandKind::of).zip(operands) {
         self.write_operand(&mut bytes, address, kind, operand)?;
      }

      self.code.extend(bytes);
      Ok(address)
   }

   fn write_operand(
      &mut self,
      out: &mut Vec<u8>,
      address: usize,
      kind: OperandKind,
      operand: &Operand,
   ) -> Outcome<()> {
      match (kind, operand) {
         (OperandKind::Arguments, Operand::Arguments(values)) if values.len() <= MAX_ARGS => {
            out.push(values.len() as u8);

            for &value in values {
               push_number(out, ranged(value, kind)?, size_of::<i16>());
            }
         }
         (OperandKind::Arguments, Operand::Arguments(values)) => {
            let shown: Vec<String> = values.iter().map(i128::to_string).collect();
            refuse!(
               "argument list must be a list of at most {MAX_ARGS} values, got [{}]",
               shown.join(", ")
            );
         }
         (OperandKind::Address, Operand::Name(label)) => {
            self.label_uses.push((address + out.len(), label.clone()));
            push_number(out, 0, size_of::<u32>());
         }
         (OperandKind::Symbol(kind), Operand::Name(name)) => {
            let position = self.symbol_of(kind, name, None)?;
            push_number(out, position as i128, size_of::<u16>());
         }
         (kind, Operand::Number(value)) if kind.bytes().is_some() => {
            push_number(out, ranged(*value, kind)?, kind.bytes().unwrap_or_default());
         }
         _ => refuse!("an operand of another kind"),
      }

      Ok(())
   }

   /// Gives every symbol a game index: known ones stay, the others count up within their kind.
   fn give_indices(&mut self) {
      for kind in 0..KINDS.len() as u8 {
         let mut taken: Vec<i128> = self
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == kind)
            .filter_map(|symbol| symbol.index)
            .collect();
         let mut next = 0;

         for symbol in self
            .symbols
            .iter_mut()
            .filter(|symbol| symbol.kind == kind && symbol.index.is_none())
         {
            while taken.contains(&next) {
               next += 1;
            }

            symbol.index = Some(next);
            taken.push(next);
         }
      }
   }

   /// The bank's bytes. An indexed bank gives every symbol its game index.
   pub fn build(mut self, indexed: bool) -> Outcome<Vec<u8>> {
      for (at, label) in &self.label_uses {
         let Some(&address) = self.labels.get(label) else {
            refuse!("undefined label {}", repr_text(label));
         };
         self.code[*at..at + size_of::<u32>()].copy_from_slice(&(address as u32).to_le_bytes());
      }

      if indexed {
         self.give_indices();
      }

      let mut strings = Strings::default();
      let mut scripts = Vec::new();

      for (name, label) in &self.scripts {
         let Some(&address) = self.labels.get(label) else {
            refuse!(
               "script {} starts at undefined label {}",
               repr_text(name),
               repr_text(label)
            );
         };
         scripts.extend((address as u32).to_le_bytes());
         scripts.extend(strings.add(name)?.to_le_bytes());
      }

      let mut symbols = Vec::new();

      for symbol in &self.symbols {
         let index = symbol.index.unwrap_or(UNBOUND.into());
         let Ok(index) = u16::try_from(index) else {
            refuse!("'H' format requires 0 <= number <= 65535");
         };
         symbols.extend([symbol.kind, 0]);
         symbols.extend(index.to_le_bytes());
         symbols.extend(strings.add(&symbol.name)?.to_le_bytes());
      }

      let mut commands = Vec::new();

      for (opcode, (name, signature)) in &self.commands {
         commands.extend([*opcode, 0, 0, 0]);
         commands.extend(strings.add(name)?.to_le_bytes());
         commands.extend(strings.add(signature)?.to_le_bytes());
      }

      let scripts_at = HEADER_BYTES;
      let symbols_at = aligned(scripts_at + scripts.len());
      let commands_at = aligned(symbols_at + symbols.len());
      let code_at = aligned(commands_at + commands.len());
      let strings_at = aligned(code_at + self.code.len());

      let mut out = Vec::new();
      out.extend(MAGIC.to_le_bytes());
      let counts = [
         VERSION,
         if indexed { FLAG_INDEXED } else { 0 },
         self.scripts.len() as u16,
         self.symbols.len() as u16,
         self.commands.len() as u16,
         0,
      ];
      out.extend(counts.iter().flat_map(|count| count.to_le_bytes()));
      let places = [
         scripts_at,
         symbols_at,
         commands_at,
         code_at,
         self.code.len(),
         strings_at,
         strings.bytes.len(),
      ];
      out.extend(places.iter().flat_map(|&place| (place as u32).to_le_bytes()));

      for section in [scripts, symbols, commands, self.code, strings.bytes] {
         out.resize(aligned(out.len()), 0);
         out.extend(section);
      }

      out.resize(aligned(out.len()), 0);
      Ok(out)
   }
}

//! Reads animation script banks: scripts, symbols and commands, and lists a bank's problems.

use std::collections::{BTreeMap, BTreeSet};

use super::bank_format::*;
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// Bits of a byte.
const BYTE_BITS: usize = 8;

/// A symbol of a bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
   /// Its kind, a position in [`KINDS`].
   pub kind: u8,
   /// Its game index, or [`UNBOUND`].
   pub index: u16,
   /// Its name.
   pub name: String,
}

/// A bank as read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bank {
   /// The header's flags.
   pub flags: u16,
   /// Scripts: name and address.
   pub scripts: Vec<(String, usize)>,
   /// Symbols.
   pub symbols: Vec<Symbol>,
   /// The game's commands: name and operand letters by opcode.
   pub commands: BTreeMap<u8, (String, String)>,
   /// The code.
   pub code: Vec<u8>,
}

/// An operand as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
   /// A number, an address or a symbol's position.
   Number(i64),
   /// An argument list.
   Arguments(Vec<i16>),
}

impl Value {
   /// The number, or 0 for an argument list.
   pub fn number(&self) -> i64 {
      match self {
         Self::Number(value) => *value,
         Self::Arguments(_) => 0,
      }
   }
}

/// One command of a bank's code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
   /// Its address.
   pub address: usize,
   /// Its opcode.
   pub opcode: u8,
   /// Its name.
   pub name: String,
   /// Its operand letters.
   pub signature: String,
   /// Its operands.
   pub operands: Vec<Value>,
   /// Its bytes.
   pub size: usize,
}

impl Command {
   /// The operands with their kinds.
   pub fn typed_operands(&self) -> impl Iterator<Item = (OperandKind, &Value)> {
      self
         .signature
         .chars()
         .filter_map(OperandKind::of)
         .zip(&self.operands)
   }

   /// The address of the next command.
   pub fn end(&self) -> usize {
      self.address + self.size
   }
}

fn number_at(bytes: &[u8], at: usize, size: usize) -> usize {
   let own = &bytes[at..at + size];
   own.iter()
      .rev()
      .fold(0, |value, &byte| value << BYTE_BITS | usize::from(byte))
}

fn string_at(strings: &[u8], offset: usize) -> Outcome<String> {
   if offset == NO_NAME as usize {
      return Ok(String::new());
   }

   let text = strings
      .get(offset..)
      .and_then(|rest| Some(&rest[..rest.iter().position(|&byte| byte == 0)?]));

   match text {
      None => refuse!("string offset {offset} past the strings"),
      Some(bytes) => match bytes.iter().position(|byte| !byte.is_ascii()) {
         Some(at) => refuse!(
            "'ascii' codec can't decode byte {:#04x} in position {at}: ordinal not in range(128)",
            bytes[at]
         ),
         None => Ok(String::from_utf8_lossy(bytes).into_owned()),
      },
   }
}

impl Bank {
   /// Reads a bank.
   pub fn read(data: &[u8]) -> Outcome<Self> {
      if data.len() < HEADER_BYTES {
         refuse!("shorter than the header");
      }

      const LONG: usize = size_of::<u32>();
      const SHORT: usize = size_of::<u16>();
      const COUNTS_AT: usize = LONG + 2 * SHORT;
      const PLACES_AT: usize = COUNTS_AT + 4 * SHORT;
      let count = |number: usize| number_at(data, COUNTS_AT + number * SHORT, SHORT);
      let place = |number: usize| number_at(data, PLACES_AT + number * LONG, LONG);

      if number_at(data, 0, LONG) != MAGIC as usize {
         refuse!("not an animation bank (magic)");
      }

      let version = number_at(data, LONG, SHORT);

      if version != usize::from(VERSION) {
         refuse!("version {version}, this tool reads {VERSION}");
      }

      let sections = [
         (place(0), count(0) * SCRIPT_ENTRY_BYTES),
         (place(1), count(1) * SYMBOL_BYTES),
         (place(2), count(2) * OPCODE_BYTES),
         (place(3), place(4)),
         (place(5), place(6)),
      ];

      for (at, size) in sections {
         if !at.is_multiple_of(SECTION_ALIGN) || at + size > data.len() {
            refuse!("section at {at} ({size} bytes) misaligned or past the bank");
         }
      }

      let [scripts, symbols, commands, code, strings] = sections.map(|(at, size)| &data[at..at + size]);
      let name = |entry: &[u8], at: usize| string_at(strings, number_at(entry, at, LONG));
      let mut bank = Bank {
         flags: number_at(data, LONG + SHORT, SHORT) as u16,
         code: code.to_vec(),
         ..Bank::default()
      };

      for entry in scripts.as_chunks::<SCRIPT_ENTRY_BYTES>().0 {
         bank.scripts.push((name(entry, LONG)?, number_at(entry, 0, LONG)));
      }

      for entry in symbols.as_chunks::<SYMBOL_BYTES>().0 {
         bank.symbols.push(Symbol {
            kind: entry[0],
            index: number_at(entry, SHORT, SHORT) as u16,
            name: name(entry, LONG)?,
         });
      }

      for entry in commands.as_chunks::<OPCODE_BYTES>().0 {
         bank
            .commands
            .insert(entry[0], (name(entry, LONG)?, name(entry, 2 * LONG)?));
      }

      Ok(bank)
   }

   /// A command's name and operand letters.
   pub fn signature(&self, opcode: u8) -> Option<(&str, &str)> {
      match GENERIC_COMMANDS.get(usize::from(opcode)) {
         Some(&command) => Some(command),
         None => self
            .commands
            .get(&opcode)
            .map(|(name, signature)| (name.as_str(), signature.as_str())),
      }
   }

   /// Reads the command at an address.
   pub fn decode(&self, address: usize) -> Outcome<Command> {
      let code = &self.code;
      let Some(&opcode) = code.get(address) else {
         refuse!("address {address} past the code");
      };
      let Some((name, signature)) = self.signature(opcode) else {
         refuse!("unknown opcode {opcode:#x} at {address}");
      };
      let mut at = address + 1;
      let mut operands = Vec::new();

      for letter in signature.chars() {
         let Some(kind) = OperandKind::of(letter) else {
            refuse!(
               "opcode {opcode:#x} has unknown operand letter {}",
               repr_text(&letter.to_string())
            );
         };

         if let Some(size) = kind.bytes() {
            if at + size > code.len() {
               refuse!("command at {address} runs past the code");
            }

            let value = number_at(code, at, size) as i64;
            let (_, high) = kind.limits();
            let is_negative = i128::from(value) > high;
            operands.push(Value::Number(if is_negative {
               value - (1 << (size * BYTE_BITS))
            } else {
               value
            }));
            at += size;
            continue;
         }

         let Some(&count) = code.get(at) else {
            refuse!("argument list past the code at {address}");
         };
         at += 1;
         let end = at + usize::from(count) * size_of::<i16>();

         if usize::from(count) > MAX_ARGS || end > code.len() {
            refuse!("bad argument list at {address}");
         }

         let values = code[at..end].as_chunks().0.iter();
         operands.push(Value::Arguments(
            values.map(|pair| i16::from_le_bytes(*pair)).collect(),
         ));
         at = end;
      }

      Ok(Command {
         address,
         opcode,
         name: name.to_string(),
         signature: signature.to_string(),
         operands,
         size: at - address,
      })
   }

   /// Every command of the code, in order.
   pub fn listing(&self) -> Outcome<Vec<Command>> {
      let mut found: Vec<Command> = Vec::new();
      let mut at = 0;

      while at < self.code.len() {
         let command = self.decode(at)?;
         at = command.end();
         found.push(command);
      }

      Ok(found)
   }

   /// What is wrong with the bank; nothing for a good one.
   pub fn problems(&self) -> Vec<String> {
      let commands = match self.listing() {
         Ok(commands) => commands,
         Err(problem) => return vec![problem.message().to_string()],
      };
      let starts: BTreeSet<i64> = commands.iter().map(|command| command.address as i64).collect();
      let mut problems = Vec::new();

      for (name, address) in &self.scripts {
         if !starts.contains(&(*address as i64)) {
            problems.push(format!(
               "script {} starts at {address}, not on a command",
               repr_text(name)
            ));
         }
      }

      for command in &commands {
         let at = format!("{} at {}", command.name, command.address);

         for (kind, value) in command.typed_operands() {
            let value = value.number();

            match kind {
               OperandKind::Address if !starts.contains(&value) => {
                  problems.push(format!("{at}: address {value} is not on a command"));
               }
               OperandKind::Symbol(kind) => match self.symbols.get(value as usize) {
                  None => problems.push(format!("{at}: symbol {value} past the symbol table")),
                  Some(symbol) if symbol.kind != kind => {
                     problems.push(format!(
                        "{at}: symbol {value} is not a {}",
                        KINDS[usize::from(kind)]
                     ));
                  }
                  Some(_) => {}
               },
               _ => {}
            }
         }
      }

      if self.flags & FLAG_INDEXED != 0 {
         for (at, symbol) in self.symbols.iter().enumerate() {
            if symbol.index == UNBOUND {
               let kind = KINDS.get(usize::from(symbol.kind)).copied().unwrap_or("?");
               problems.push(format!(
                  "indexed bank: symbol {at} ({kind} {}) has no index",
                  repr_text(&symbol.name)
               ));
            }
         }
      }

      problems
   }

   /// A symbol operand as text ("T:name"), or its number when the bank has no such symbol.
   pub fn symbol_text(&self, kind: u8, value: i64) -> String {
      match self.symbols.get(value as usize) {
         Some(symbol) => format!("{}:{}", kind_letter(kind), symbol.name),
         None => value.to_string(),
      }
   }

   /// A command's operands as text, addresses as "@0x001c".
   pub fn operand_text(&self, command: &Command) -> String {
      let texts: Vec<String> = command
         .typed_operands()
         .map(|(kind, value)| match (kind, value) {
            (OperandKind::Address, value) => format!("@{:#06x}", value.number()),
            (OperandKind::Symbol(kind), value) => self.symbol_text(kind, value.number()),
            (_, value) => value_text(value),
         })
         .collect();
      texts.join(" ")
   }
}

/// A number, or an argument list in brackets.
pub fn value_text(value: &Value) -> String {
   match value {
      Value::Number(number) => number.to_string(),
      Value::Arguments(values) => {
         let shown: Vec<String> = values.iter().map(i16::to_string).collect();
         format!("[{}]", shown.join(", "))
      }
   }
}

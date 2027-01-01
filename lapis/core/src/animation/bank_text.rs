//! Animation script banks as text (`.canim`): the assembler and the disassembler.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::bank::{Bank, value_text};
use super::bank_format::*;
use super::bank_writer::{BankWriter, Operand};
use crate::error::{Outcome, StudioError};
use crate::json::repr_text;
use crate::python_text::{self, BY_PREFIX};
use crate::refuse;
use crate::vm_extensions::animation_commands;

fn number(text: &str) -> Outcome<i128> {
   match python_text::whole_number(text, BY_PREFIX) {
      Some(value) => Ok(value),
      None => refuse!("invalid literal for int() with base 0: {}", repr_text(text)),
   }
}

/// Whether a word is a number, not a label.
fn is_number(word: &str) -> bool {
   let digits = word.strip_prefix('-').unwrap_or(word);
   let hex = digits.strip_prefix("0x").or(digits.strip_prefix("0X"));
   let all = |text: &str, fits: fn(&char) -> bool| !text.is_empty() && text.chars().all(|c| fits(&c));
   hex.is_some_and(|hex| all(hex, char::is_ascii_hexdigit)) || all(digits, char::is_ascii_digit)
}

/// The words of a line: argument lists, quoted texts and words.
fn tokens(line: &str) -> Vec<&str> {
   let mut found = Vec::new();
   let mut rest = line.trim_start_matches(python_text::is_space);

   while let Some(first) = rest.chars().next() {
      let closing = match first {
         '[' => rest.find(']'),
         '"' => rest[1..].find('"').map(|at| at + 1),
         _ => None,
      };
      let end = match closing {
         Some(at) => at + 1,
         None => rest.find(python_text::is_space).unwrap_or(rest.len()),
      };
      found.push(&rest[..end]);
      rest = rest[end..].trim_start_matches(python_text::is_space);
   }

   found
}

fn unquoted(word: &str) -> &str {
   word.trim_matches('"')
}

/// Assembles a text to a bank's bytes. An error names its line.
pub fn assemble(text: &str, indexed: bool, folder: &Path) -> Outcome<Vec<u8>> {
   let mut writer = BankWriter::default();
   let mut indexed = indexed;

   for (at, raw) in python_text::lines(text).into_iter().enumerate() {
      let line = python_text::stripped(raw.split('#').next().unwrap_or_default());

      match line {
         "" => {}
         ".indexed" => indexed = true,
         _ => assemble_line(&mut writer, line, folder)
            .map_err(|problem| StudioError::new(format!("line {}: {problem}", at + 1)))?,
      }
   }

   writer.build(indexed)
}

fn assemble_line(writer: &mut BankWriter, line: &str, folder: &Path) -> Outcome<()> {
   if let Some(label) = line.strip_suffix(':').filter(|label| !label.contains(' ')) {
      return writer.label(label);
   }

   let tokens = tokens(line);
   let (head, rest) = tokens
      .split_first()
      .map_or(("", &[][..]), |(head, rest)| (*head, rest));

   match head {
      ".manifest" => {
         let paths: Vec<PathBuf> = rest.iter().map(|path| folder.join(unquoted(path))).collect();

         for (opcode, name, signature) in animation_commands(&paths)? {
            writer.command(opcode.into(), &name, &signature)?;
         }

         Ok(())
      }
      ".opcode" => {
         let [opcode, name, signature @ ..] = rest else {
            refuse!("{}", too_few(rest.len(), 2, true));
         };
         let signature = signature.first().map_or("", |word| unquoted(word));
         writer.command(number(opcode)?, name, signature)
      }
      ".symbol" => {
         let [kind, name, index @ ..] = rest else {
            refuse!("{}", too_few(rest.len(), 2, true));
         };
         let index = index.first().map(|word| number(word)).transpose()?;
         writer.symbol(kind, name, index).map(|_| ())
      }
      ".script" => match rest.first() {
         Some(name) => writer.script(name, None),
         None => refuse!("list index out of range"),
      },
      ".entry" => match rest {
         [name, label] => writer.script(unquoted(name), Some(label)),
         [] | [_] => refuse!("{}", too_few(rest.len(), 2, false)),
         _ => refuse!("too many values to unpack (expected 2)"),
      },
      _ => assemble_command(writer, head, rest),
   }
}

fn too_few(found: usize, expected: usize, more: bool) -> String {
   let least = if more { "at least " } else { "" };
   format!("not enough values to unpack (expected {least}{expected}, got {found})")
}

fn assemble_command(writer: &mut BankWriter, name: &str, words: &[&str]) -> Outcome<()> {
   let (_, signature) = writer.signature_of(name)?;
   let mut operands = Vec::new();

   for (letter, word) in signature.chars().zip(words) {
      let operand = match OperandKind::of(letter) {
         Some(OperandKind::Arguments) => {
            let inner = python_text::stripped(word.trim_matches(['[', ']']));
            let values = inner.split(',').filter(|_| !inner.is_empty());
            Operand::Arguments(
               values
                  .map(|value| number(python_text::stripped(value)))
                  .collect::<Outcome<_>>()?,
            )
         }
         Some(OperandKind::Address) if !is_number(word) => Operand::Name(word.to_string()),
         Some(OperandKind::Symbol(_)) => match word.split_once(':') {
            Some((prefix, name)) if prefix == letter.to_string() && !name.is_empty() => {
               Operand::Name(name.to_string())
            }
            _ => refuse!("operand {} must be {letter}:name", repr_text(word)),
         },
         _ => Operand::Number(number(word)?),
      };
      operands.push(operand);
   }

   if words.len() != signature.chars().count() {
      refuse!(
         "{name} takes {} operands, got {}",
         signature.chars().count(),
         words.len()
      );
   }

   writer.emit(name, &operands).map(|_| ())
}

/// A bank as text; assembling it gives the same bank.
pub fn disassemble(bank: &Bank) -> Outcome<String> {
   let commands = bank.listing()?;
   let addresses = commands.iter().flat_map(|command| {
      command
         .typed_operands()
         .filter(|(kind, _)| *kind == OperandKind::Address)
         .map(|(_, value)| value.number() as usize)
   });
   let labels: BTreeMap<usize, String> = bank
      .scripts
      .iter()
      .map(|(_, address)| *address)
      .chain(addresses)
      .map(|address| (address, format!("L_{address:04x}")))
      .collect();
   let mut lines = vec![format!(
      "# animation bank: {} scripts, {} symbols, {} commands",
      bank.scripts.len(),
      bank.symbols.len(),
      commands.len()
   )];

   for (opcode, (name, signature)) in &bank.commands {
      lines.push(format!(".opcode {opcode:#04x} {name} \"{signature}\""));
   }

   let indexed = bank.flags & FLAG_INDEXED != 0;

   if indexed {
      lines.push(".indexed".to_string());
   }

   for symbol in &bank.symbols {
      let Some(kind) = KINDS.get(usize::from(symbol.kind)) else {
         refuse!("tuple index out of range");
      };
      let index = if indexed && symbol.index != UNBOUND {
         format!(" {}", symbol.index)
      } else {
         String::new()
      };
      lines.push(format!(".symbol {kind} {}{index}", symbol.name));
   }

   for (name, address) in &bank.scripts {
      lines.push(format!(".entry \"{name}\" {}", labels[address]));
   }

   for command in &commands {
      if let Some(label) = labels.get(&command.address) {
         lines.push(format!("{label}:"));
      }

      let mut words = vec![command.name.clone()];
      words.extend(command.typed_operands().map(|(kind, value)| match kind {
         OperandKind::Address => labels[&(value.number() as usize)].clone(),
         OperandKind::Symbol(kind) => bank.symbol_text(kind, value.number()),
         _ => value_text(value),
      }));
      lines.push(format!("   {}", words.join(" ")));
   }

   Ok(lines.join("\n") + "\n")
}

/// A bank as a C++ source that defines `NAME` (its bytes) and `NAME_size`.
pub fn to_cpp(bank: &[u8], name: &str) -> Outcome<String> {
   const BYTES_PER_LINE: usize = 16;
   let is_word = |c: char| c.is_alphanumeric() || c == '_';

   if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') || !name.chars().all(is_word) {
      refuse!("bad C++ name {}", repr_text(name));
   }

   let mut lines = vec![
      "// Generated by tools/anim_bank.py: an animation script bank (docs/ANIM_SCRIPT.md).".to_string(),
      "#include <cstdint>".to_string(),
      String::new(),
      format!("alignas(4) extern const uint8_t {name}[] = {{"),
   ];
   lines.extend(bank.chunks(BYTES_PER_LINE).map(|row| {
      let shown: Vec<String> = row.iter().map(|byte| format!("0x{byte:02x}")).collect();
      format!("   {},", shown.join(", "))
   }));
   lines.push("};".to_string());
   lines.push(format!("extern const uint32_t {name}_size = {};\n", bank.len()));
   Ok(lines.join("\n"))
}

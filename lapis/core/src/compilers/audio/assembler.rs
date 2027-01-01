//! The song text form as command bytes: one command per line, "TRACK" where a track begins, "@name:" for a jump's
//! target.

use std::collections::HashMap;

use super::commands::*;
use crate::error::Outcome;
use crate::json::repr_text;
use crate::python_text::{lines, stripped, words};
use crate::refuse;

/// Tracks of a song at most.
pub const MAX_TRACKS: usize = 16;

/// Bytes a song has at most: jumps name offsets of 16 bits.
const MAX_BYTES: usize = 0xFFFF;

/// Highest value of 32 bits.
const LONG_MAX: i64 = 0xFFFF_FFFF;
/// Highest value of 16 bits.
const WORD_MAX: i64 = 0xFFFF;

/// Arguments of a VAR without a jump, and with one.
const VAR_ARGUMENTS: usize = 3;
const VAR_JUMP_ARGUMENTS: usize = VAR_ARGUMENTS + 1;

/// A song's command bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assembled {
   /// The bytes of every track.
   pub data: Vec<u8>,
   /// Where each track begins. A manifest can name any number.
   pub tracks: Vec<i64>,
}

/// A jump whose target is found once every label is known.
struct Jump {
   at: usize,
   label: String,
   place: String,
}

/// What was assembled so far.
#[derive(Default)]
struct Assembler {
   data: Vec<u8>,
   tracks: Vec<i64>,
   labels: HashMap<String, usize>,
   jumps: Vec<Jump>,
   running: Option<u8>,
}

fn checked(value: i64, place: &str, lowest: i64, highest: i64) -> Outcome<u8> {
   if !(lowest..=highest).contains(&value) {
      refuse!("{place}: {value} out of {lowest}-{highest}");
   }

   Ok(value as u8)
}

fn length_index(ticks: i64, place: &str) -> Outcome<u8> {
   match LENGTHS.iter().position(|length| i64::from(*length) == ticks) {
      Some(index) => Ok(index as u8),
      None => {
         let known: Vec<String> = LENGTHS.iter().map(ToString::to_string).collect();
         refuse!("{place}: {ticks} ticks is not a length ({})", known.join(", "))
      }
   }
}

/// The arguments of a NOTE: a key, "v" and a velocity, "+" and extra ticks.
fn note_arguments(words: &[&str], place: &str) -> Outcome<Vec<u8>> {
   const PREFIXES: [char; NOTE_ARGUMENTS] = [' ', 'v', '+'];
   let mut found = Vec::new();

   for (index, word) in words.iter().enumerate() {
      let Some(prefix) = PREFIXES.get(index) else {
         refuse!("{place}: at most key, velocity and gate extra");
      };
      let value = if index == 0 {
         parse_key(word, place)? as u8
      } else {
         let number = word.strip_prefix(*prefix).unwrap_or(word);
         checked(parse_number(number, place)?, place, 0, ARGUMENT_MAX)?
      };
      found.push(value);
   }

   Ok(found)
}

impl Assembler {
   fn number(&mut self, word: &str, place: &str, lowest: i64, highest: i64) -> Outcome<()> {
      self
         .data
         .push(checked(parse_number(word, place)?, place, lowest, highest)?);
      Ok(())
   }

   fn target(&mut self, word: &str, place: &str) -> Outcome<()> {
      let Some(label) = word.strip_prefix('@') else {
         refuse!("{place}: a target is @label, got {}", repr_text(word));
      };
      self.jumps.push(Jump {
         at: self.data.len(),
         label: label.to_string(),
         place: place.to_string(),
      });
      self.data.extend([0; U16_BYTES]);
      Ok(())
   }

   fn label(&mut self, name: &str, place: &str) -> Outcome<()> {
      if self.labels.insert(name.to_string(), self.data.len()).is_some() {
         refuse!("{place}: label @{name} defined twice");
      }

      Ok(())
   }

   fn repeat_running(&mut self, arguments: &[&str], place: &str) -> Outcome<()> {
      let Some(running) = self.running else {
         refuse!("{place}: RUN with no running command before it");
      };
      let Some(first) = arguments.first() else {
         refuse!("{place}: RUN needs arguments");
      };

      if is_note(running) {
         self.data.extend(note_arguments(arguments, place)?);
      } else if running == NOTE_OFF {
         self.data.push(parse_key(first, place)? as u8);
      } else {
         for word in arguments {
            self.number(word, place, 0, ARGUMENT_MAX)?;
         }
      }

      Ok(())
   }

   fn variable(&mut self, arguments: &[&str], place: &str) -> Outcome<()> {
      if !(VAR_ARGUMENTS..=VAR_JUMP_ARGUMENTS).contains(&arguments.len()) {
         refuse!("{place}: VAR op addr data [@target]");
      }

      let last = VAR_OPERATIONS - 1;
      let operation = checked(parse_number(arguments[0], place)?, place, 0, last.into())?;
      self.data.extend([VAR, operation]);
      self.number(arguments[1], place, 0, i64::from(VAR_BYTES) - 1)?;
      self.number(arguments[2], place, 0, BYTE_MAX)?;
      let target = arguments.get(VAR_ARGUMENTS);

      if (operation >= VAR_FIRST_JUMP) != target.is_some() {
         refuse!("{place}: VAR ops {VAR_FIRST_JUMP}-{last} (and only they) take a target");
      }

      target.map_or(Ok(()), |target| self.target(target, place))
   }

   fn extended(&mut self, number: usize, arguments: &[&str], place: &str) -> Outcome<()> {
      let (name, form) = EXT_COMMANDS[number];
      let [word] = arguments else {
         refuse!("{place}: {name} <value>");
      };
      let value = parse_number(word, place)?;
      self.data.extend([EXT, number as u8]);

      let (highest, bytes) = match form {
         Argument::Word => (WORD_MAX, U16_BYTES),
         Argument::Long => (LONG_MAX, U32_BYTES),
         _ => (BYTE_MAX, 1),
      };
      checked(value, place, 0, highest)?;
      self.data.extend(&value.to_le_bytes()[..bytes]);
      self.running = Some(EXT);
      Ok(())
   }

   fn plain(&mut self, found: (&str, u8, &[Argument]), arguments: &[&str], place: &str) -> Outcome<()> {
      let (name, byte, forms) = found;

      if arguments.len() != forms.len() {
         refuse!("{place}: {name} takes {} argument(s)", forms.len());
      }

      self.data.push(byte);

      for (form, word) in forms.iter().zip(arguments) {
         match form {
            Argument::Target => self.target(word, place)?,
            Argument::Signed => self.number(word, place, -(ARGUMENT_MAX + 1), ARGUMENT_MAX)?,
            _ if byte == PROGRAM => self.number(word, place, 0, ARGUMENT_MAX)?,
            _ => self.number(word, place, 0, BYTE_MAX)?,
         }
      }

      if is_running(byte) {
         self.running = Some(byte);
      }

      Ok(())
   }

   fn command(&mut self, word: &str, arguments: &[&str], place: &str) -> Outcome<()> {
      let name = word.to_uppercase();

      match name.as_str() {
         "TRACK" => {
            self.tracks.push(self.data.len() as i64);
            self.running = None;
         }
         "NOTE" => {
            let Some((ticks, rest)) = arguments.split_first() else {
               refuse!("{place}: NOTE <ticks> [key [vVEL [+EXTRA]]]");
            };
            let byte = NOTE + length_index(parse_number(ticks, place)?, place)?;
            self.data.push(byte);
            self.data.extend(note_arguments(rest, place)?);
            self.running = Some(byte);
         }
         "WAIT" => {
            let [ticks] = arguments else {
               refuse!("{place}: WAIT <ticks>");
            };
            self
               .data
               .push(WAIT + length_index(parse_number(ticks, place)?, place)?);
         }
         "RUN" => self.repeat_running(arguments, place)?,
         "BYTES" => {
            for word in arguments {
               self.number(word, place, 0, BYTE_MAX)?;
            }
         }
         "NOTE_OFF" => {
            self.data.push(NOTE_OFF);

            if let Some(key) = arguments.first() {
               self.data.push(parse_key(key, place)? as u8);
            }

            self.running = Some(NOTE_OFF);
         }
         "VAR" => self.variable(arguments, place)?,
         _ => {
            if let Some(number) = EXT_COMMANDS.iter().position(|(own, _)| *own == name) {
               self.extended(number, arguments, place)?;
            } else if let Some(found) = COMMANDS.iter().find(|(own, ..)| *own == name) {
               self.plain(*found, arguments, place)?;
            } else {
               refuse!("{place}: unknown command {}", repr_text(word));
            }
         }
      }

      Ok(())
   }

   fn finish(mut self, place: &str) -> Outcome<Assembled> {
      for jump in &self.jumps {
         let Some(target) = self.labels.get(&jump.label) else {
            refuse!("{}: unknown label @{}", jump.place, jump.label);
         };
         // A song too long for its jumps is refused below.
         self.data[jump.at..jump.at + U16_BYTES].copy_from_slice(&(*target as u16).to_le_bytes());
      }

      if self.tracks.is_empty() && !self.data.is_empty() {
         self.tracks = vec![0];
      }

      if self.tracks.len() > MAX_TRACKS {
         refuse!("{place}: {} tracks (at most {MAX_TRACKS})", self.tracks.len());
      }

      if self.data.len() > MAX_BYTES {
         refuse!("{place}: {} bytes (targets are u16)", self.data.len());
      }

      Ok(Assembled {
         data: self.data,
         tracks: self.tracks,
      })
   }
}

/// Assembles a song's text; messages begin with the place.
pub fn assemble(text: &str, place: &str) -> Outcome<Assembled> {
   let mut assembler = Assembler::default();

   for (number, line) in (1..).zip(lines(text)) {
      let place = format!("{place}:{number}");
      let line = stripped(line.split(['#', ';']).next().unwrap_or_default());

      if let Some(name) = line.strip_prefix('@').and_then(|rest| rest.strip_suffix(':')) {
         assembler.label(name, &place)?;
      } else if let Some((word, arguments)) = words(line).split_first() {
         assembler.command(word, arguments, &place)?;
      }
   }

   assembler.finish(place)
}

#[cfg(test)]
mod tests {
   use super::*;
   use crate::compilers::audio::decoder::disassemble;

   #[test]
   fn reads_what_the_disassembler_writes() {
      let text =
         "TRACK\nTEMPO 60\n@l2:\nNOTE 24 c4 v100 +2\nRUN cs4\nWAIT 24\nVAR 6 1 2 @l2\nHOLD 300\nJUMP @l2\n";
      let song = assemble(text, "song").unwrap();
      assert_eq!(disassemble(&song.data, &song.tracks), text);
      assert_eq!(
         assemble("NOTE 25", "song")
            .unwrap_err()
            .message()
            .split(" (")
            .next(),
         Some("song:1: 25 ticks is not a length")
      );
   }
}

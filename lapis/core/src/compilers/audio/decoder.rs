//! Command bytes read in order, as the sequencer reads them, and the text form made of them.

use std::collections::BTreeSet;

use super::assembler::MAX_TRACKS;
use super::commands::*;

/// One command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
   /// Where it begins.
   pub at: usize,
   /// Its line in the text form, without a target.
   pub text: String,
   /// The offset it jumps to.
   pub target: Option<u16>,
   /// What is wrong with it.
   pub problem: Option<String>,
}

/// What reads the bytes.
struct Decoder<'a> {
   data: &'a [u8],
   at: usize,
   running: Option<u8>,
}

/// A command without its place.
#[derive(Default)]
struct Reading {
   text: String,
   target: Option<u16>,
   problem: Option<String>,
}

impl Reading {
   fn text(text: String) -> Self {
      Self {
         text,
         ..Self::default()
      }
   }
}

impl Decoder<'_> {
   /// The next byte; nothing past the end, which still counts as read.
   fn next(&mut self) -> Option<u8> {
      let found = self.data.get(self.at).copied();
      self.at += 1;
      found
   }

   /// The next byte when it is an argument.
   fn argument(&mut self) -> Option<u8> {
      let found = self
         .data
         .get(self.at)
         .copied()
         .filter(|byte| *byte < COMMAND_FIRST)?;
      self.at += 1;
      Some(found)
   }

   fn target(&mut self) -> u16 {
      let low = self.next().unwrap_or_default();
      let high = self.next().unwrap_or_default();
      u16::from_le_bytes([low, high])
   }

   fn note(&mut self, command: u8, is_repeated: bool) -> Reading {
      let mut parts = vec![if is_repeated {
         "RUN".to_string()
      } else {
         format!("NOTE {}", ticks_of(command))
      }];
      parts.extend(self.argument().map(|key| key_name(key.into())));

      if parts.len() > 1
         && let Some(velocity) = self.argument()
      {
         parts.push(format!("v{velocity}"));
         parts.extend(self.argument().map(|extra| format!("+{extra}")));
      }

      Reading::text(parts.join(" "))
   }

   fn extended(&mut self, is_repeated: bool) -> Reading {
      let number = self.next();
      let Some((name, form)) = number.and_then(|number| EXT_COMMANDS.get(usize::from(number))) else {
         let shown = number.map_or("None".to_string(), |number| number.to_string());
         return Reading {
            text: format!("BYTES {EXT} {shown}"),
            target: None,
            problem: Some(format!("unknown EXT sub-command {shown}")),
         };
      };
      let bytes = match form {
         Argument::Word => U16_BYTES,
         Argument::Long => U32_BYTES,
         _ => 1,
      };
      let mut value = [0; U32_BYTES];
      value[..bytes]
         .iter_mut()
         .for_each(|byte| *byte = self.next().unwrap_or_default());
      Reading {
         text: format!("{name} {}", u32::from_le_bytes(value)),
         target: None,
         problem: is_repeated.then(|| "EXT by running status is not written by the assembler".to_string()),
      }
   }

   fn variable(&mut self) -> Reading {
      let [operation, address, value] = [(); NOTE_ARGUMENTS].map(|()| self.next().unwrap_or_default());
      let mut reading = Reading::text(format!("VAR {operation} {address} {value}"));

      if operation >= VAR_OPERATIONS {
         reading.problem = Some(format!("VAR operation {operation} (0-{})", VAR_OPERATIONS - 1));
      } else if address >= VAR_BYTES {
         reading.problem = Some(format!("VAR address {address} (0-{})", VAR_BYTES - 1));
      } else if operation >= VAR_FIRST_JUMP {
         reading.target = Some(self.target());
      }

      reading
   }

   fn plain(&mut self, name: &str, forms: &[Argument], is_repeated: bool) -> Reading {
      let mut reading = Reading::default();
      let mut parts = vec![if is_repeated { "RUN" } else { name }.to_string()];

      for form in forms {
         match form {
            Argument::Target => reading.target = Some(self.target()),
            Argument::Signed => parts.push((self.next().unwrap_or_default() as i8).to_string()),
            _ => {
               let value = self.next().unwrap_or_default();

               if name == "PROGRAM" && i64::from(value) > ARGUMENT_MAX {
                  reading.problem = Some(format!("PROGRAM {value} (0-{ARGUMENT_MAX})"));
               }

               parts.push(value.to_string());
            }
         }
      }

      reading.text = parts.join(" ");
      reading
   }

   fn command(&mut self) -> Decoded {
      let start = self.at;
      let byte = self.data[start];
      let is_repeated = byte < COMMAND_FIRST;
      let command = if !is_repeated {
         self.at += 1;

         if is_running(byte) {
            self.running = Some(byte);
         }

         byte
      } else if let Some(running) = self.running {
         running
      } else {
         self.at += 1;
         return Decoded {
            at: start,
            text: format!("BYTES {byte}"),
            target: None,
            problem: Some("argument byte with no running command".to_string()),
         };
      };

      let reading = match command {
         _ if is_note(command) => self.note(command, is_repeated),
         _ if is_wait(command) => Reading::text(format!("WAIT {}", ticks_of(command))),
         NOTE_OFF => {
            let name = if is_repeated { "RUN" } else { "NOTE_OFF" };
            let key = self.argument().map(|key| format!(" {}", key_name(key.into())));
            Reading::text(format!("{name}{}", key.unwrap_or_default()))
         }
         EXT => self.extended(is_repeated),
         VAR => self.variable(),
         _ => match command_of(command) {
            Some((name, forms)) => self.plain(name, forms, is_repeated),
            None => Reading {
               text: format!("BYTES {command}"),
               target: None,
               problem: Some(format!("reserved command byte 0x{command:02X}")),
            },
         },
      };

      let cut = (self.at > self.data.len()).then(|| "the command runs past the data's end".to_string());
      Decoded {
         at: start,
         text: reading.text,
         target: reading.target,
         problem: reading.problem.or(cut),
      }
   }
}

/// Every command of a song's bytes, in order.
pub fn decode(data: &[u8]) -> Vec<Decoded> {
   let mut decoder = Decoder {
      data,
      at: 0,
      running: None,
   };
   let mut found = Vec::new();

   while decoder.at < data.len() {
      found.push(decoder.command());
   }

   found
}

/// The text form of a song; assembling it gives the bytes back.
pub fn disassemble(data: &[u8], tracks: &[i64]) -> String {
   let commands = decode(data);
   let targets: BTreeSet<usize> = commands
      .iter()
      .filter_map(|command| command.target.map(usize::from))
      .collect();
   let mut lines = Vec::new();

   for command in &commands {
      if tracks.contains(&(command.at as i64)) {
         lines.push("TRACK".to_string());
      }

      if targets.contains(&command.at) {
         lines.push(format!("@l{}:", command.at));
      }

      lines.push(match command.target {
         Some(target) => format!("{} @l{target}", command.text),
         None => command.text.clone(),
      });
   }

   lines.join("\n") + "\n"
}

/// What is wrong with a song's bytes; messages begin with the place.
pub fn song_problems(data: &[u8], tracks: &[i64], place: &str) -> Vec<String> {
   let mut problems = Vec::new();

   if tracks.len() > MAX_TRACKS {
      problems.push(format!("{place}: {} tracks (0-{MAX_TRACKS})", tracks.len()));
   }

   for track in tracks {
      match usize::try_from(*track).ok().and_then(|at| data.get(at)) {
         None => problems.push(format!(
            "{place}: track offset {track} outside the {} bytes",
            data.len()
         )),
         Some(byte) if *byte < COMMAND_FIRST => {
            problems.push(format!("{place}: track at {track} starts with an argument byte"));
         }
         Some(_) => {}
      }
   }

   for command in decode(data) {
      let at = command.at;

      if let Some(problem) = command.problem {
         problems.push(format!("{place}: at {at}: {problem}"));
      }

      if let Some(target) = command.target.filter(|target| usize::from(*target) >= data.len()) {
         problems.push(format!("{place}: at {at}: target {target} outside the data"));
      }
   }

   problems
}

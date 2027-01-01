//! Writes a track's events as commands. A command that repeats the last one leaves its byte out, and a note leaves
//! out the key and velocity it shares with the last.

use std::collections::HashMap;
use std::fmt;

use super::compression::PATTERN_FLAG;
use super::events::{Event, HELD, Kind};
use super::options::Options;
use super::timing::{length_below, round_velocity};
use crate::compilers::audio::commands::*;
use crate::error::Outcome;
use crate::refuse;

/// Highest volume of a controller.
const VOLUME_MAX: i64 = 127;

/// Microseconds of a minute.
const MINUTE: f32 = 60_000_000.0;
/// TEMPO's argument is the beats per minute divided by this.
const TEMPO_DIVISOR: i64 = 2;

/// Controllers with a command of their own.
const PLAIN_CONTROLLERS: [(u8, u8); 7] = [
   (1, MOD_DEPTH),
   (10, PAN),
   (20, BEND_RANGE),
   (21, LFO_SPEED),
   (22, MOD_TYPE),
   (24, FINE_TUNE),
   (26, LFO_DELAY),
];
/// The other controllers.
const CC_VOLUME: u8 = 7;
const CC_VAR_WRITE: u8 = 12;
const CC_VAR_OPERATION: u8 = 13;
const CC_VAR_ADDRESS: u8 = 14;
const CC_VAR_LABEL: u8 = 15;
const CC_VAR_WRITE_2: u8 = 16;
const CC_LABEL: u8 = 17;
const CC_EXT_VALUE: u8 = 29;
const CC_EXT_CHOICE: u8 = 30;
const CC_EXT_VALUE_2: u8 = 31;
const CC_PRIORITY: u8 = 33;
const CC_PRIORITY_2: u8 = 39;

/// Values of [`CC_EXT_CHOICE`], and the numbers behind EXT they mean.
const EXT_CHOICES: [(i64, i64); 2] = [(8, 0), (9, 1)];

/// A place to jump to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Label {
   /// A label or loop of the file.
   Block(i64),
   /// A label of the variable area's jumps.
   Variable(i64),
   /// A whole note others call.
   Pattern(i64),
}

impl fmt::Display for Label {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      match self {
         Self::Block(number) => write!(out, "('block', {number})"),
         Self::Variable(number) => write!(out, "('var', {number})"),
         Self::Pattern(number) => write!(out, "('pattern', {number})"),
      }
   }
}

/// A track's bytes. Its places count from its own begin.
#[derive(Clone, Debug, Default)]
pub struct TrackCode {
   /// The commands.
   pub bytes: Vec<u8>,
   /// Where the labels are.
   pub labels: HashMap<Label, usize>,
   /// Where offsets go, and what they name.
   pub jumps: Vec<(usize, Label)>,
}

/// The last command written: its byte, and a note's length.
type Written = (u8, i64);

/// Writes the tracks of a song. What controllers chose stays from track to track.
pub struct TrackWriter<'a> {
   options: &'a Options,
   code: TrackCode,
   last: Option<Written>,
   /// Whether the next note may still repeat the last command.
   keeps_last: bool,
   last_key: Option<u8>,
   last_velocity: Option<u8>,
   /// Whether the last note had another key than the one before.
   is_new_key: bool,
   in_pattern: bool,
   ext_choice: i64,
   var_operation: i64,
   var_address: i64,
   var_label: i64,
   block: i64,
}

/// The beats per minute of a tempo event, as single precision gives them.
fn beats_per_minute(microseconds: i64) -> Outcome<i64> {
   if microseconds == 0 {
      refuse!("invalid tempo");
   }

   // Both numbers are exact in single precision, so the quotient is rounded once.
   Ok(f64::from(MINUTE / microseconds as f32).round() as i64)
}

impl<'a> TrackWriter<'a> {
   /// A writer for a song.
   pub fn new(options: &'a Options) -> Self {
      Self {
         options,
         code: TrackCode::default(),
         last: None,
         keeps_last: false,
         last_key: None,
         last_velocity: None,
         is_new_key: false,
         in_pattern: false,
         ext_choice: 0,
         var_operation: 0,
         var_address: 0,
         var_label: 0,
         block: 0,
      }
   }

   /// A jump may come here: nothing before counts any more.
   fn forget(&mut self) {
      self.last = None;
      self.keeps_last = false;
      self.last_key = None;
      self.last_velocity = None;
      self.is_new_key = false;
      self.in_pattern = false;
   }

   fn put(&mut self, values: &[i64]) -> Outcome<()> {
      for value in values {
         let Ok(byte) = u8::try_from(*value) else {
            refuse!("byte value {value} out of range");
         };
         self.code.bytes.push(byte);
      }

      Ok(())
   }

   fn jump(&mut self, label: Label) {
      self.code.jumps.push((self.code.bytes.len(), label));
      self.code.bytes.extend([0; U16_BYTES]);
   }

   fn label(&mut self, label: Label) -> Outcome<()> {
      if self.code.labels.contains_key(&label) {
         refuse!("label {label} defined twice");
      }

      self.code.labels.insert(label, self.code.bytes.len());
      Ok(())
   }

   fn wait(&mut self, ticks: i64) -> Outcome<()> {
      if ticks <= 0 {
         return Ok(());
      }

      self.put(&[length_byte(WAIT, ticks)?])?;
      self.keeps_last = true;
      self.is_new_key = true;
      Ok(())
   }

   /// A command that never repeats by its arguments.
   fn plain(&mut self, values: &[i64]) -> Outcome<()> {
      self.put(values)?;
      self.keeps_last = true;
      self.is_new_key = true;
      Ok(())
   }

   /// A command that can repeat by its arguments alone, and the wait behind it.
   fn running(&mut self, wait: i64, written: Written, byte: i64, arguments: &[i64]) -> Outcome<()> {
      let is_repeated = self.options.is_compressed && !arguments.is_empty() && self.last == Some(written);

      if !is_repeated {
         self.put(&[byte])?;
         self.last = Some(written);
      }

      self.put(arguments)?;
      self.wait(wait)
   }

   fn command(&mut self, wait: i64, byte: u8, value: i64) -> Outcome<()> {
      self.running(wait, (byte, 0), byte.into(), &[value])
   }

   fn note(&mut self, event: &Event) -> Outcome<()> {
      let velocity = round_velocity(event.first);
      let is_held = event.second == HELD;
      let length = if is_held { HELD } else { length_below(event.second) };
      let extra = if self.options.is_exact && !is_held {
         event.second - length
      } else {
         0
      };
      let byte = length_byte(NOTE, length.max(0))?;
      let is_full = !self.options.is_compressed;
      let is_new_key = is_full || self.last_key != Some(event.key);
      let is_new_velocity = is_full || self.last_velocity != Some(velocity);

      if self.keeps_last {
         self.keeps_last = false;
      } else {
         self.last = None;
      }

      let mut arguments = Vec::new();

      if is_new_key || is_new_velocity || extra > 0 {
         self.last_key = Some(event.key);
         arguments.push(event.key.into());

         if is_new_velocity || extra > 0 {
            self.last_velocity = Some(velocity);
            arguments.push(velocity.into());
         }

         arguments.extend((extra > 0).then_some(extra));
      }

      self.running(event.time, (NOTE, length), byte, &arguments)?;
      self.is_new_key = is_new_key;
      Ok(())
   }

   fn release(&mut self, event: &Event) -> Outcome<()> {
      let is_new_key = self.last_key != Some(event.key);

      if !is_new_key || !self.is_new_key {
         self.last = None;
      }

      let written = (NOTE_OFF, 0);

      if !is_new_key && self.options.is_compressed {
         self.running(event.time, written, NOTE_OFF.into(), &[])?;
      } else {
         self.last_key = Some(event.key);
         self.running(event.time, written, NOTE_OFF.into(), &[event.key.into()])?;
      }

      self.is_new_key = is_new_key;
      Ok(())
   }

   /// A label or loop marker.
   fn block(&mut self, event: &Event) -> Outcome<()> {
      self.block = i64::from(event.first) + 1;
      self.label(Label::Block(self.block))?;
      self.wait(event.time)?;
      self.forget();
      Ok(())
   }

   fn variable(&mut self, event: &Event) -> Outcome<()> {
      if self.var_operation < VAR_OPERATIONS.into() {
         self.plain(&[VAR.into(), self.var_operation, self.var_address, event.second])?;

         if self.var_operation >= VAR_FIRST_JUMP.into() {
            self.jump(Label::Variable(self.var_label));
         }
      }

      self.wait(event.time)
   }

   fn controller(&mut self, event: &Event) -> Outcome<()> {
      let (wait, value) = (event.time, event.second);

      if let Some((_, byte)) = PLAIN_CONTROLLERS
         .iter()
         .find(|(number, _)| *number == event.first)
      {
         return self.command(wait, *byte, value);
      }

      match event.first {
         CC_VOLUME => return self.command(wait, VOLUME, value * self.options.volume / VOLUME_MAX),
         CC_VAR_WRITE | CC_VAR_WRITE_2 => return self.variable(event),
         CC_VAR_OPERATION => self.var_operation = value,
         CC_VAR_ADDRESS => self.var_address = value,
         CC_VAR_LABEL => self.var_label = value,
         CC_LABEL => {
            self.label(Label::Variable(value))?;
            self.wait(wait)?;
            self.forget();
            return Ok(());
         }
         CC_EXT_VALUE | CC_EXT_VALUE_2 => {
            let chosen = EXT_CHOICES.iter().find(|(choice, _)| *choice == self.ext_choice);

            if let Some((_, number)) = chosen {
               // EXT always stands in full.
               self.put(&[EXT.into(), *number, value])?;
               self.last = Some((EXT, 0));
            }
         }
         CC_EXT_CHOICE => {
            // Its wait is lost, as with the hardware's converter.
            self.ext_choice = value;
            return Ok(());
         }
         CC_PRIORITY | CC_PRIORITY_2 => self.plain(&[PRIORITY.into(), value])?,
         _ => {}
      }

      self.wait(wait)
   }

   /// The volume a track begins with, unless it sets one before its first note.
   fn first_volume(&mut self, events: &[Event]) -> Outcome<()> {
      let is_volume = |event: &Event| event.kind == Kind::Controller && event.first == CC_VOLUME;
      let first = events
         .iter()
         .find(|event| event.kind == Kind::Note || is_volume(event));

      if first.is_none_or(|event| event.kind == Kind::Note) {
         self.plain(&[VOLUME.into(), self.options.volume])?;
      }

      Ok(())
   }

   /// Writes a track.
   pub fn track(&mut self, events: &[Event], first_wait: i64) -> Outcome<TrackCode> {
      self.code = TrackCode::default();
      self.forget();
      self.first_volume(events)?;
      self.wait(first_wait)?;
      self.plain(&[TRANSPOSE.into(), 0])?;
      let mut loop_block = 0;
      let mut rest = events.iter().peekable();

      while let Some(event) = rest.next_if(|event| event.kind != Kind::End) {
         if event.kind.is_boundary() {
            if self.in_pattern {
               self.plain(&[RETURN.into()])?;
            }

            self.in_pattern = false;
         }

         match event.kind {
            Kind::Note => self.note(event)?,
            Kind::Release => self.release(event)?,
            Kind::Label => self.block(event)?,
            Kind::LoopEnd | Kind::LoopEndBegin => {
               self.plain(&[JUMP.into()])?;
               self.jump(Label::Block(loop_block));
               self.block(event)?;

               if event.kind == Kind::LoopEndBegin {
                  loop_block = self.block;
               }
            }
            Kind::LoopBegin => {
               self.block(event)?;
               loop_block = self.block;
            }
            Kind::WholeNote => {
               if event.second & PATTERN_FLAG != 0 {
                  self.label(Label::Pattern(event.second & (PATTERN_FLAG - 1)))?;
                  self.forget();
                  self.in_pattern = true;
               }

               self.wait(event.time)?;
            }
            Kind::Pattern => {
               self.plain(&[CALL.into()])?;
               self.jump(Label::Pattern(event.second));

               while rest.next_if(|event| !event.kind.is_boundary()).is_some() {}

               self.forget();
            }
            Kind::Tempo => {
               let tempo = beats_per_minute(event.second)? * self.options.factor() / TEMPO_DIVISOR;
               self.plain(&[TEMPO.into(), tempo])?;
               self.wait(event.time)?;
            }
            Kind::Program => self.command(event.time, PROGRAM, event.first.into())?,
            Kind::Bend => self.command(event.time, BEND, event.second)?,
            Kind::Controller => self.controller(event)?,
            _ => self.wait(event.time)?,
         }
      }

      self.plain(&[END.into()])?;
      Ok(std::mem::take(&mut self.code))
   }
}

/// The byte of a NOTE or WAIT of some ticks.
fn length_byte(first: u8, ticks: i64) -> Outcome<i64> {
   match LENGTHS.iter().position(|length| i64::from(*length) == ticks) {
      Some(index) => Ok(i64::from(first) + index as i64),
      None => refuse!("{ticks} ticks is not a length of the table"),
   }
}

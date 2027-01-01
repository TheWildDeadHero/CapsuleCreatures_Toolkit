//! Follows a track's commands without playing them: what it does at which tick, and where it ends.

use crate::compilers::audio::commands::*;
use crate::error::Outcome;
use crate::refuse;

/// Commands a track can run before it counts as endless: one that jumps in a circle without waiting never gets to a
/// later tick.
const MOST_STEPS: usize = 1 << 22;

/// Calls inside each other at most; another ends the track.
const DEEPEST_CALL: usize = 3;

/// Places of EXT's arguments that are longer than a byte.
const EXT_HOLD: i64 = 3;
const EXT_START: i64 = 4;

/// Kinds of comparisons of the variable area's jumps.
const COMPARISONS: i64 = 6;
/// Operations that write, with a value or with another variable.
const WRITES: i64 = 3;

/// The sequencer runs a tick for each of this in its counter.
const TICK: i64 = 150;
/// What a frame adds to the counter before the first TEMPO.
const START_TEMPO: i64 = 150;
/// TEMPO's argument times this is added in a frame.
const TEMPO_FACTOR: i64 = 2;

/// A command a track runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
   /// When.
   pub tick: i64,
   /// Where it is in the song.
   pub offset: usize,
   /// Its byte, also when the song leaves it out.
   pub command: u8,
   /// Its arguments.
   pub arguments: Vec<i64>,
}

impl Step {
   /// Its name and arguments.
   pub fn text(&self) -> String {
      let words = self.arguments.iter().map(ToString::to_string);
      let words: Vec<String> = std::iter::once(shown_name(self.command)).chain(words).collect();
      words.join(" ")
   }
}

/// What a track does alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackRun {
   /// The commands it runs, in order.
   pub steps: Vec<Step>,
   /// The tick it ends at.
   pub end_tick: Option<i64>,
   /// The tick it first jumps back at, and where to.
   pub jump_back: Option<(i64, i64)>,
}

/// Follows a track.
struct Walker<'a> {
   data: &'a [u8],
   at: i64,
   variables: [u8; VAR_BYTES as usize],
}

impl Walker<'_> {
   fn argument(&mut self) -> Outcome<i64> {
      let byte = usize::try_from(self.at).ok().and_then(|at| self.data.get(at));
      let Some(byte) = byte else {
         refuse!("a track runs past the song data");
      };
      self.at += 1;
      Ok(i64::from(*byte))
   }

   fn number(&mut self, bytes: usize) -> Outcome<i64> {
      (0..bytes).try_fold(0, |value, place| {
         Ok(value | self.argument()? << (place as u32 * u8::BITS))
      })
   }

   /// The next byte when it is an argument.
   fn optional(&mut self) -> Option<i64> {
      let byte = usize::try_from(self.at).ok().and_then(|at| self.data.get(at))?;
      (*byte < COMMAND_FIRST).then(|| {
         self.at += 1;
         i64::from(*byte)
      })
   }

   fn arguments(&mut self, command: u8) -> Outcome<Vec<i64>> {
      let mut arguments = Vec::new();

      match command {
         _ if is_note(command) => {
            while arguments.len() < NOTE_ARGUMENTS
               && let Some(value) = self.optional()
            {
               arguments.push(value);
            }
         }
         NOTE_OFF => arguments.extend(self.optional()),
         VAR => {
            for _ in 0..NOTE_ARGUMENTS {
               arguments.push(self.argument()?);
            }

            if arguments[0] >= VAR_FIRST_JUMP.into() {
               arguments.push(self.number(U16_BYTES)?);
            }
         }
         EXT => {
            let number = self.argument()?;
            let bytes = match number {
               EXT_HOLD => U16_BYTES,
               EXT_START => U32_BYTES,
               _ => 1,
            };
            arguments.extend([number, self.number(bytes)?]);
         }
         _ => {
            for form in command_of(command).map_or(&[][..], |(_, forms)| forms) {
               let bytes = if *form == Argument::Target { U16_BYTES } else { 1 };
               arguments.push(self.number(bytes)?);
            }
         }
      }

      Ok(arguments)
   }

   fn variable(&self, index: i64) -> i64 {
      let found = usize::try_from(index)
         .ok()
         .and_then(|index| self.variables.get(index));
      found.copied().unwrap_or_default().into()
   }

   /// Runs a VAR command: writes a variable, or jumps when a comparison holds.
   fn run_variable(&mut self, arguments: &[i64]) {
      let [operation, address, value, target @ ..] = arguments else {
         return;
      };

      if *operation >= VAR_OPERATIONS.into() {
         return;
      }

      let left = self.variable(*address);
      let first_jump = i64::from(VAR_FIRST_JUMP);

      if *operation < first_jump {
         let operand = if *operation >= WRITES {
            self.variable(*value)
         } else {
            *value
         };
         let result = match operation % WRITES {
            0 => operand,
            1 => left + operand,
            _ => left - operand,
         };

         if let Some(slot) = self.variables.get_mut(*address as usize) {
            *slot = result as u8;
         }

         return;
      }

      let comparison = operation - first_jump;
      let right = if comparison >= COMPARISONS {
         self.variable(*value)
      } else {
         *value
      };
      let holds = match comparison % COMPARISONS {
         0 => left == right,
         1 => left != right,
         2 => left > right,
         3 => left >= right,
         4 => left <= right,
         _ => left < right,
      };

      if holds && let Some(target) = target.first() {
         self.at = *target;
      }
   }
}

/// Follows a track from an offset to its end, its first jump back, or a tick.
pub fn walk(data: &[u8], start: i64, last_tick: i64) -> Outcome<TrackRun> {
   let mut run = TrackRun::default();
   let mut walker = Walker {
      data,
      at: start,
      variables: [0; VAR_BYTES as usize],
   };
   let (mut tick, mut repeats) = (0, 0);
   let mut running = None;
   let mut calls = Vec::new();

   while tick <= last_tick && run.steps.len() < MOST_STEPS {
      let at = walker.at;
      let byte = walker.argument()? as u8;
      let command = if byte >= COMMAND_FIRST {
         if is_running(byte) {
            running = Some(byte);
         }

         byte
      } else {
         let Some(running) = running else {
            refuse!("offset {at}: an argument without a running command");
         };
         walker.at = at;
         running
      };
      let step = |arguments: Vec<i64>| Step {
         tick,
         offset: at as usize,
         command,
         arguments,
      };

      if is_wait(command) {
         run.steps.push(step(Vec::new()));
         tick += i64::from(ticks_of(command));
         continue;
      }

      let arguments = walker.arguments(command)?;
      run.steps.push(step(arguments.clone()));
      let is_too_deep = command == CALL && calls.len() >= DEEPEST_CALL;

      if command >= RESERVED_FIRST || command == END || is_too_deep {
         run.end_tick = Some(tick);
         break;
      }

      match (command, arguments.as_slice()) {
         (JUMP, [target]) => {
            if *target <= at {
               run.jump_back = Some((tick, *target));
               break;
            }

            walker.at = *target;
         }
         (CALL, [target]) => {
            calls.push(walker.at);
            walker.at = *target;
         }
         (RETURN, _) => {
            if let Some(back) = calls.pop() {
               walker.at = back;
            }
         }
         (REPEAT, [count, target]) => {
            repeats += 1;

            if *count == 0 || repeats < *count {
               walker.at = *target;
            } else {
               repeats = 0;
            }
         }
         (VAR, arguments) => walker.run_variable(arguments),
         _ => {}
      }
   }

   Ok(run)
}

/// Frames from a song's start until its last track ends; nothing when one never does.
pub fn frames_to_end(runs: &[TrackRun]) -> Option<i64> {
   let ends: Option<Vec<i64>> = runs.iter().map(|run| run.end_tick).collect();
   let Some(end) = ends?.into_iter().max() else {
      // The first frame finds no track.
      return Some(1);
   };
   let mut changes: Vec<(i64, i64)> = runs
      .iter()
      .flat_map(|run| &run.steps)
      .filter(|step| step.command == TEMPO)
      .map(|step| (step.tick, step.arguments[0]))
      .collect();
   // At the same tick the tracks run in their order.
   changes.sort_by_key(|(tick, _)| *tick);
   let mut changes = changes.into_iter().peekable();
   let (mut tempo, mut counter, mut tick, mut frame) = (START_TEMPO, 0, 0, 0);

   loop {
      frame += 1;
      counter += tempo;

      while counter >= TICK {
         counter -= TICK;

         while let Some((_, value)) = changes.next_if(|(at, _)| *at <= tick) {
            tempo = value * TEMPO_FACTOR;
         }

         if tick >= end {
            return Some(frame);
         }

         tick += 1;
      }

      if tempo == 0 && counter < TICK {
         return None;
      }
   }
}

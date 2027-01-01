//! Runs an animation script frame by frame as the engine's player does: run mode and wait mode, the call stack, the
//! argument slots, and the counts that `wait_visual`, `wait_sound` and `end` wait for. What the player leaves to the
//! game is a setting: how long a sprite or task lives, and how long a sound counts as busy.

use std::collections::HashMap;
use std::path::Path;

use super::bank::{Bank, Command, Value};
use super::bank_format::{FIRST_GAME_OPCODE, MAX_ARGS};
use super::bank_text;
use crate::compilers::font_compiler::system_message;
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::refuse;

/// The engine sandbox's animation script, below the engine's root.
const SANDBOX_BANK: &str = "apps/sandbox_anim/data/shapes.canim";
/// The suffix of a script text.
const TEXT_SUFFIX: &str = "canim";
/// Calls a script may nest.
const CALL_DEPTH: usize = 4;
/// Commands a frame may run before the player stops.
const MAX_COMMANDS_PER_FRAME: usize = 1024;
/// The frames `delay 0` waits, as the player counts them.
const WAIT_AS_ONE: i64 = -1;
/// Layers a command may name.
const LAYERS: i64 = 4;
/// Colour effects `set_blend` takes.
const BLEND_MODES: i64 = 4;
/// The command after `delay n` runs n and this many frames later.
const DELAY_EXTRA_FRAMES: i64 = 2;
/// Frames a run takes at most when nothing else is said: ten seconds.
pub const DEFAULT_MAX_FRAMES: i64 = 600;
/// Frames a visual lives when its symbol has no [`Lifetime`].
pub const DEFAULT_LIFETIME: i64 = 30;
/// Timeline lanes, top to bottom.
pub const LANES: [&str; 6] = ["sprites", "tasks", "sound", "bg", "control", "game"];

const ERROR_BAD_OPERAND: &str = "bad operand";
const ERROR_BAD_OPCODE: &str = "bad opcode";
const ERROR_BAD_SCRIPT: &str = "bad script";
const ERROR_CALL_DEPTH: &str = "call depth";
const ERROR_RUNAWAY: &str = "runaway";
/// A run that reached its frame limit with the script still running.
pub const ERROR_FRAME_LIMIT: &str = "still running at the frame limit";

/// The lane of a command's marks.
pub fn lane_of(command: &Command) -> &'static str {
   match command.name.as_str() {
      "create_sprite" => "sprites",
      "create_task" => "tasks",
      "create_sound_task" | "play_se" | "wait_sound" => "sound",
      "load_gfx" | "unload_gfx" | "set_blend" | "blend_off" | "bg_show" | "bg_scroll" => "bg",
      _ if command.opcode >= FIRST_GAME_OPCODE => "game",
      _ => "control",
   }
}

/// The engine sandbox's script, the panel's sample.
pub fn sandbox_bank() -> Outcome<std::path::PathBuf> {
   Ok(engine::root()?.join(SANDBOX_BANK))
}

/// Reads a bank: a `.canim` text is assembled first (its `.manifest` files are beside it), anything else is a bank's
/// bytes.
pub fn load_bank(path: &Path) -> Outcome<Bank> {
   let read = || {
      let bytes = std::fs::read(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
      let suffix = path
         .extension()
         .map(|suffix| suffix.to_string_lossy().to_lowercase());

      if suffix.as_deref() != Some(TEXT_SUFFIX) {
         return Bank::read(&bytes);
      }

      match String::from_utf8(bytes) {
         Ok(text) => Bank::read(&bank_text::assemble(
            &text,
            false,
            path.parent().unwrap_or(Path::new("")),
         )?),
         Err(_) => refuse!("not UTF-8 text"),
      }
   };
   let name = path.file_name().unwrap_or_default().to_string_lossy();
   read().map_err(|problem| StudioError::new(format!("{name}: {problem}")))
}

/// How long the visuals of one symbol live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifetime {
   /// Frames, when no argument gives them.
   pub frames: i64,
   /// The argument slot that holds the frames.
   pub argument: Option<usize>,
   /// Frames added to the argument's value.
   pub offset: i64,
}

impl Default for Lifetime {
   fn default() -> Self {
      Self {
         frames: DEFAULT_LIFETIME,
         argument: None,
         offset: 0,
      }
   }
}

impl Lifetime {
   /// The frames a visual made with these arguments lives, at least 1.
   pub fn frames_for(&self, arguments: &[i64]) -> i64 {
      let given = self.argument.and_then(|slot| arguments.get(slot));
      given.map_or(self.frames, |value| value + self.offset).max(1)
   }
}

/// The engine sandbox's lifetimes: the balls and the orbit task count argument 2 down, the flash task runs a fixed
/// ramp.
pub fn sandbox_lifetimes() -> HashMap<String, Lifetime> {
   const LIFE_ARGUMENT: usize = 2;
   const FLASH_FRAMES: i64 = 66;
   let counted = Lifetime {
      argument: Some(LIFE_ARGUMENT),
      offset: -1,
      ..Lifetime::default()
   };
   let flash = Lifetime {
      frames: FLASH_FRAMES,
      ..Lifetime::default()
   };
   let named = [
      ("ball", counted),
      ("ghost", counted),
      ("orbit", counted),
      ("flash", flash),
   ];
   named.map(|(name, life)| (name.to_string(), life)).into()
}

/// What a run needs besides the bank.
#[derive(Clone, Debug, Default)]
pub struct RunSettings {
   /// The script's position in the bank.
   pub script: usize,
   /// Lifetimes by symbol name.
   pub lifetimes: HashMap<String, Lifetime>,
   /// The lifetime of the other symbols.
   pub default_lifetime: Lifetime,
   /// Frames `wait_sound` waits after each `play_se`; 0 when the sound is never busy.
   pub sound_busy: i64,
}

/// A sprite, a visual task or a sound task that a script made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visual {
   /// Its lane.
   pub lane: &'static str,
   /// Its symbol's name.
   pub name: String,
   /// The frame it was made in.
   pub made: i64,
   /// The frame that finishes it; none when it is still alive at the end.
   pub finished: Option<i64>,
   /// The address of the command that made it.
   pub address: usize,
}

/// One command run on one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineEvent {
   /// The frame, from 1.
   pub frame: i64,
   /// Its lane.
   pub lane: &'static str,
   /// The command's address.
   pub address: usize,
   /// The command's name.
   pub name: String,
   /// Its operands.
   pub text: String,
   /// What happened besides running, or nothing.
   pub note: String,
}

/// The player after one frame; frame 0 is just after the start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameState {
   /// The frame.
   pub frame: i64,
   /// The address of the next command.
   pub next: usize,
   /// Whether the player waits.
   pub waiting: bool,
   /// Frames left to wait.
   pub frames_to_wait: i64,
   /// Whether the script still runs.
   pub active: bool,
   /// The argument slots.
   pub arguments: [i64; MAX_ARGS],
   /// Return addresses, innermost last.
   pub stack: Vec<usize>,
   /// Sprites and visual tasks alive.
   pub visuals: usize,
   /// Sound tasks alive.
   pub sounds: usize,
   /// Addresses of the commands run this frame.
   pub ran: Vec<usize>,
   /// The error that stopped the player, or nothing.
   pub error: &'static str,
}

/// Runs one script of a bank.
pub struct ScriptPlayer<'a> {
   bank: &'a Bank,
   settings: RunSettings,
   now: FrameState,
   busy_until: i64,
   /// The state after each frame.
   pub states: Vec<FrameState>,
   /// Every command run, in order.
   pub events: Vec<TimelineEvent>,
   /// Every visual, in the order they were made.
   pub visuals: Vec<Visual>,
}

/// What a finished run leaves.
#[derive(Clone, Debug, Default)]
pub struct ScriptRun {
   /// The state after each frame.
   pub states: Vec<FrameState>,
   /// Every command run, in order.
   pub events: Vec<TimelineEvent>,
   /// Every visual, in the order they were made.
   pub visuals: Vec<Visual>,
}

impl ScriptRun {
   /// The visuals alive after a frame.
   pub fn alive_at(&self, frame: i64) -> Vec<&Visual> {
      let is_alive =
         |visual: &&Visual| visual.made <= frame && visual.finished.is_none_or(|finished| finished > frame);
      self.visuals.iter().filter(is_alive).collect()
   }
}

/// Runs a script to its end, or to a frame limit.
pub fn run_script(bank: &Bank, settings: RunSettings, max_frames: i64) -> ScriptRun {
   let mut player = ScriptPlayer::new(bank, settings);
   player.run(max_frames);
   let last = player.now.frame;

   for visual in &mut player.visuals {
      visual.finished = visual.finished.filter(|&finished| finished <= last);
   }

   ScriptRun {
      states: player.states,
      events: player.events,
      visuals: player.visuals,
   }
}

impl<'a> ScriptPlayer<'a> {
   /// Starts a script: frame 0.
   pub fn new(bank: &'a Bank, settings: RunSettings) -> Self {
      let mut now = FrameState::default();

      match bank.scripts.get(settings.script) {
         Some((_, address)) => {
            now.next = *address;
            now.active = true;
         }
         None => now.error = ERROR_BAD_SCRIPT,
      }

      Self {
         bank,
         settings,
         states: vec![now.clone()],
         now,
         busy_until: 0,
         events: Vec::new(),
         visuals: Vec::new(),
      }
   }

   /// Whether the script still runs.
   pub fn is_running(&self) -> bool {
      self.now.active
   }

   /// One frame: the player's commands, then the visuals whose time is up finish.
   pub fn step(&mut self) {
      self.now.frame += 1;
      self.now.ran.clear();

      if self.now.active {
         self.run_frame();
      }

      for visual in &self.visuals {
         if visual.finished == Some(self.now.frame) {
            let count = if visual.lane == "sound" {
               &mut self.now.sounds
            } else {
               &mut self.now.visuals
            };
            *count = count.saturating_sub(1);
         }
      }

      self.states.push(self.now.clone());
   }

   /// Steps until the script stops, or to a frame limit.
   pub fn run(&mut self, max_frames: i64) {
      while self.now.active && self.now.frame < max_frames {
         self.step();
      }

      if self.now.active
         && let Some(last) = self.states.last_mut()
      {
         last.error = ERROR_FRAME_LIMIT;
      }
   }

   fn run_frame(&mut self) {
      if self.now.waiting {
         // The frame that uses the count up only leaves wait mode; commands run again on the next one.
         if self.now.frames_to_wait <= 0 {
            self.now.waiting = false;
            self.now.frames_to_wait = 0;
         } else {
            self.now.frames_to_wait -= 1;
         }

         return;
      }

      for _ in 0..MAX_COMMANDS_PER_FRAME {
         self.run_command();

         if self.now.frames_to_wait != 0 || !self.now.active {
            return;
         }
      }

      self.fail(ERROR_RUNAWAY, self.now.next);
   }

   fn run_command(&mut self) {
      let address = self.now.next;
      let Some(&opcode) = self.bank.code.get(address) else {
         return self.fail(ERROR_BAD_OPERAND, address);
      };

      if self.bank.signature(opcode).is_none() {
         return self.fail(ERROR_BAD_OPCODE, address);
      }

      let Ok(command) = self.bank.decode(address) else {
         return self.fail(ERROR_BAD_OPERAND, address);
      };
      self.now.ran.push(address);

      if opcode >= FIRST_GAME_OPCODE {
         self.advance(&command);
         self.note(
            &command,
            "game",
            "the game's command: its behaviour is the game's",
         );
         return;
      }

      self.run_generic(&command);
   }

   fn run_generic(&mut self, command: &Command) {
      let operand = |at: usize| command.operands.get(at).map_or(0, Value::number);

      match command.name.as_str() {
         "end" => {
            if self.now.visuals > 0 || self.now.sounds > 0 {
               self.now.frames_to_wait = 1;
               self.note(command, "control", "waits for the visuals and sound tasks");
               return;
            }

            self.advance(command);
            self.now.active = false;
            self.note(command, "control", "the script ends");
         }
         "delay" => {
            let frames = operand(0);
            self.advance(command);
            self.now.waiting = true;
            self.now.frames_to_wait = if frames == 0 { WAIT_AS_ONE } else { frames };
            let later = frames + DELAY_EXTRA_FRAMES;
            self.note(
               command,
               "control",
               &format!("the next command runs {later} frames later"),
            );
         }
         "wait_visual" if self.now.visuals > 0 => {
            self.now.frames_to_wait = 1;
            let note = format!("waits ({} visual)", self.now.visuals);
            self.note(command, "control", &note);
         }
         "wait_sound" if self.now.sounds > 0 || self.now.frame < self.busy_until => {
            self.now.frames_to_wait = 1;
            self.note(command, "sound", "waits for the sound");
         }
         "wait_visual" => {
            self.now.frames_to_wait = 0;
            self.advance_with(command, "control", "");
         }
         "wait_sound" => {
            self.now.frames_to_wait = 0;
            self.advance_with(command, "sound", "");
         }
         "nop" => self.advance_with(command, "control", ""),
         "jump" => self.go_to(command, operand(0), "jumps"),
         "call" => {
            if self.now.stack.len() >= CALL_DEPTH {
               self.refuse(command, "control", ERROR_CALL_DEPTH, ERROR_CALL_DEPTH);
               return;
            }

            self.now.stack.push(command.end());
            self.go_to(command, operand(0), "calls");
         }
         "return" => match self.now.stack.pop() {
            Some(address) => {
               self.now.next = address;
               self.note(command, "control", "returns");
            }
            None => self.refuse(command, "control", ERROR_CALL_DEPTH, "return without a call"),
         },
         "set_arg" => match self.now.arguments.get_mut(operand(0) as usize) {
            Some(slot) => {
               *slot = operand(1);
               self.advance_with(command, "control", "");
            }
            None => self.refuse(command, "control", ERROR_BAD_OPERAND, ERROR_BAD_OPERAND),
         },
         "jump_if_arg_eq" => match self.now.arguments.get(operand(0) as usize) {
            Some(&value) if value == operand(1) => self.go_to(command, operand(2), "jumps"),
            Some(_) => self.advance_with(command, "control", "goes on"),
            None => self.refuse(command, "control", ERROR_BAD_OPERAND, ERROR_BAD_OPERAND),
         },
         "create_sprite" => self.make(command, "sprites", 0),
         "create_task" => self.make(command, "tasks", 1),
         "create_sound_task" => self.make(command, "sound", 2),
         "load_gfx" => {
            self.now.waiting = true;
            self.now.frames_to_wait = 1;
            self.advance_with(command, "bg", "the next command runs 3 frames later");
         }
         "play_se" => {
            if self.settings.sound_busy != 0 {
               self.busy_until = self.now.frame + self.settings.sound_busy;
            }

            self.advance_with(command, "sound", "");
         }
         "set_blend" => self.checked(command, operand(0) < BLEND_MODES),
         "bg_show" | "bg_scroll" => self.checked(command, operand(0) < LAYERS),

         // unload_gfx and blend_off only go on.
         _ => self.advance_with(command, "bg", ""),
      }
   }

   fn checked(&mut self, command: &Command, fits: bool) {
      if fits {
         self.advance_with(command, "bg", "");
      } else {
         self.refuse(command, "bg", ERROR_BAD_OPERAND, ERROR_BAD_OPERAND);
      }
   }

   fn advance(&mut self, command: &Command) {
      self.now.next = command.end();
   }

   fn advance_with(&mut self, command: &Command, lane: &'static str, note: &str) {
      self.advance(command);
      self.note(command, lane, note);
   }

   fn go_to(&mut self, command: &Command, address: i64, verb: &str) {
      if address as usize >= self.bank.code.len() {
         self.refuse(command, "control", ERROR_BAD_OPERAND, ERROR_BAD_OPERAND);
         return;
      }

      self.now.next = address as usize;
      self.note(command, "control", &format!("{verb} to {address:#06x}"));
   }

   fn refuse(&mut self, command: &Command, lane: &'static str, error: &'static str, note: &str) {
      self.fail(error, command.address);
      self.note(command, lane, note);
   }

   fn fail(&mut self, error: &'static str, address: usize) {
      self.now.error = error;
      self.now.active = false;
      self.now.next = address;
   }

   /// A command that makes a visual: it sets the arguments, and the visual counts until its time is up.
   fn make(&mut self, command: &Command, lane: &'static str, kind: u8) {
      let [symbol, _, Value::Arguments(values)] = command.operands.as_slice() else {
         return;
      };
      let symbol = self.bank.symbols.get(symbol.number() as usize);
      let Some(symbol) = symbol.filter(|symbol| symbol.kind == kind) else {
         self.refuse(command, lane, ERROR_BAD_OPERAND, ERROR_BAD_OPERAND);
         return;
      };

      // Slots past the list keep their values.
      for (slot, &value) in self.now.arguments.iter_mut().zip(values) {
         *slot = value.into();
      }

      let life = self
         .settings
         .lifetimes
         .get(&symbol.name)
         .unwrap_or(&self.settings.default_lifetime)
         .frames_for(&self.now.arguments);
      self.visuals.push(Visual {
         lane,
         name: symbol.name.clone(),
         made: self.now.frame,
         finished: Some(self.now.frame + life),
         address: command.address,
      });

      if lane == "sound" {
         self.now.sounds += 1;
      } else {
         self.now.visuals += 1;
      }

      self.advance_with(command, lane, &format!("lives {life} frames"));
   }

   fn note(&mut self, command: &Command, lane: &'static str, note: &str) {
      self.events.push(TimelineEvent {
         frame: self.now.frame,
         lane,
         address: command.address,
         name: command.name.clone(),
         text: self.bank.operand_text(command),
         note: note.to_string(),
      });
   }
}

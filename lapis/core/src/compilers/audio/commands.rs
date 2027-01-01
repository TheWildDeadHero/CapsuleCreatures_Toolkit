//! The song command stream: its bytes, their names, and the names of keys.
//!
//! Bytes below 0x80 are arguments. At a command's place an argument repeats the track's running command.

use crate::error::Outcome;
use crate::json::repr_text;
use crate::python_text::{BY_PREFIX, whole_number};
use crate::refuse;

/// The lengths NOTE and WAIT can have, in ticks: the command byte's place in its range.
pub const LENGTHS: [u8; 49] = [
   0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 28, 30, 32, 36,
   40, 42, 44, 48, 52, 54, 56, 60, 64, 66, 68, 72, 76, 78, 80, 84, 88, 90, 92, 96,
];

/// The first byte that is a command.
pub const COMMAND_FIRST: u8 = 0x80;

/// The first and the last byte of NOTE.
pub const NOTE: u8 = 0x80;
/// See [`NOTE`].
pub const NOTE_LAST: u8 = NOTE + (LENGTHS.len() as u8 - 1);

/// The first and the last byte of WAIT.
pub const WAIT: u8 = 0xB1;
/// See [`WAIT`].
pub const WAIT_LAST: u8 = WAIT + (LENGTHS.len() as u8 - 1);

/// Ends the track.
pub const END: u8 = 0xE2;
/// Goes on at an offset.
pub const JUMP: u8 = 0xE3;
/// Goes on at an offset until RETURN.
pub const CALL: u8 = 0xE4;
/// Goes back behind the last CALL.
pub const RETURN: u8 = 0xE5;
/// Jumps a number of times.
pub const REPEAT: u8 = 0xE6;
/// Works with the songs' variable area.
pub const VAR: u8 = 0xE7;
/// Sets the track's priority.
pub const PRIORITY: u8 = 0xE8;
/// Sets the tempo.
pub const TEMPO: u8 = 0xE9;
/// Moves the keys.
pub const TRANSPOSE: u8 = 0xEA;
/// Chooses the voice.
pub const PROGRAM: u8 = 0xEB;
/// Sets the volume.
pub const VOLUME: u8 = 0xEC;
/// Sets the place between left and right.
pub const PAN: u8 = 0xED;
/// Bends the pitch.
pub const BEND: u8 = 0xEE;
/// Sets how far BEND reaches.
pub const BEND_RANGE: u8 = 0xEF;
/// Sets the modulation's speed.
pub const LFO_SPEED: u8 = 0xF0;
/// Sets the modulation's delay.
pub const LFO_DELAY: u8 = 0xF1;
/// Sets the modulation's depth.
pub const MOD_DEPTH: u8 = 0xF2;
/// Sets what the modulation moves.
pub const MOD_TYPE: u8 = 0xF3;
/// Tunes finely.
pub const FINE_TUNE: u8 = 0xF4;
/// Begins a command of the second table.
pub const EXT: u8 = 0xF5;
/// Ends a held note.
pub const NOTE_OFF: u8 = 0xF6;

/// The first command, after NOTE, that repeats by its arguments alone.
pub const RUNNING_FIRST: u8 = PROGRAM;
/// The first byte without a meaning.
pub const RESERVED_FIRST: u8 = 0xF7;

/// Arguments of a NOTE at most: key, velocity and the gate's extra ticks.
pub const NOTE_ARGUMENTS: usize = 3;

/// Operations of VAR.
pub const VAR_OPERATIONS: u8 = 18;
/// The first operation of VAR that jumps.
pub const VAR_FIRST_JUMP: u8 = 6;
/// Bytes of the variable area.
pub const VAR_BYTES: u8 = 16;

/// Bytes of a 16-bit argument.
pub const U16_BYTES: usize = 2;
/// Bytes of a 32-bit argument.
pub const U32_BYTES: usize = 4;

/// Highest value of an argument at a command's place.
pub const ARGUMENT_MAX: i64 = 0x7F;
/// Highest value of a byte.
pub const BYTE_MAX: i64 = 0xFF;

/// Keys per octave.
pub const OCTAVE: i64 = 12;
/// Highest key.
pub const MAX_KEY: i64 = 127;
/// The octave of key 0 is this many below 0.
const OCTAVES_BELOW: i64 = 1;

/// The keys' names in an octave.
const KEY_NAMES: [&str; OCTAVE as usize] = ["c", "cs", "d", "ds", "e", "f", "fs", "g", "gs", "a", "as", "b"];

/// What an argument of a command is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Argument {
   /// A byte.
   Byte,
   /// A byte with a sign.
   Signed,
   /// Two bytes.
   Word,
   /// Four bytes.
   Long,
   /// An offset in the song's data.
   Target,
}

/// The commands with fixed arguments (VAR's depend on its operation).
pub const COMMANDS: [(&str, u8, &[Argument]); 19] = [
   ("END", END, &[]),
   ("JUMP", JUMP, &[Argument::Target]),
   ("CALL", CALL, &[Argument::Target]),
   ("RETURN", RETURN, &[]),
   ("REPEAT", REPEAT, &[Argument::Byte, Argument::Target]),
   ("VAR", VAR, &[]),
   ("PRIORITY", PRIORITY, &[Argument::Byte]),
   ("TEMPO", TEMPO, &[Argument::Byte]),
   ("TRANSPOSE", TRANSPOSE, &[Argument::Signed]),
   ("PROGRAM", PROGRAM, &[Argument::Byte]),
   ("VOLUME", VOLUME, &[Argument::Byte]),
   ("PAN", PAN, &[Argument::Byte]),
   ("BEND", BEND, &[Argument::Byte]),
   ("BEND_RANGE", BEND_RANGE, &[Argument::Byte]),
   ("LFO_SPEED", LFO_SPEED, &[Argument::Byte]),
   ("LFO_DELAY", LFO_DELAY, &[Argument::Byte]),
   ("MOD_DEPTH", MOD_DEPTH, &[Argument::Byte]),
   ("MOD_TYPE", MOD_TYPE, &[Argument::Byte]),
   ("FINE_TUNE", FINE_TUNE, &[Argument::Byte]),
];

/// The commands after EXT, by their number.
pub const EXT_COMMANDS: [(&str, Argument); 10] = [
   ("ECHO_VOLUME", Argument::Byte),
   ("ECHO_LENGTH", Argument::Byte),
   ("RELEASE", Argument::Byte),
   ("HOLD", Argument::Word),
   ("START_OFFSET", Argument::Long),
   ("ATTACK", Argument::Byte),
   ("DECAY", Argument::Byte),
   ("SUSTAIN", Argument::Byte),
   ("TONE_LENGTH", Argument::Byte),
   ("SWEEP", Argument::Byte),
];

/// The commands after EXT by number: the volume of the echo after a note.
pub const EXT_ECHO_VOLUME: u8 = 0;
/// The length of the echo.
pub const EXT_ECHO_LENGTH: u8 = 1;
/// The release of the track's voice.
pub const EXT_RELEASE: u8 = 2;
/// Holds the track.
pub const EXT_HOLD: u8 = 3;
/// Samples the next notes leave out.
pub const EXT_START_OFFSET: u8 = 4;
/// The attack of the track's voice.
pub const EXT_ATTACK: u8 = 5;
/// Its decay.
pub const EXT_DECAY: u8 = 6;
/// Its sustain.
pub const EXT_SUSTAIN: u8 = 7;
/// Its length as a tone.
pub const EXT_TONE_LENGTH: u8 = 8;
/// Its slide.
pub const EXT_SWEEP: u8 = 9;

/// Whether a command is a NOTE.
pub fn is_note(command: u8) -> bool {
   (NOTE..=NOTE_LAST).contains(&command)
}

/// Whether a command is a WAIT.
pub fn is_wait(command: u8) -> bool {
   (WAIT..=WAIT_LAST).contains(&command)
}

/// Whether arguments alone repeat a command.
pub fn is_running(command: u8) -> bool {
   is_note(command) || (RUNNING_FIRST..RESERVED_FIRST).contains(&command)
}

/// The ticks of a NOTE or WAIT.
pub fn ticks_of(command: u8) -> u8 {
   let first = if is_note(command) { NOTE } else { WAIT };
   LENGTHS[usize::from(command - first)]
}

/// A command with fixed arguments, by its byte.
pub fn command_of(byte: u8) -> Option<(&'static str, &'static [Argument])> {
   let found = COMMANDS.iter().find(|(_, own, _)| *own == byte)?;
   Some((found.0, found.2))
}

/// The name of any command as listings show it.
pub fn shown_name(command: u8) -> String {
   match command {
      _ if is_note(command) => format!("NOTE {}", ticks_of(command)),
      _ if is_wait(command) => format!("WAIT {}", ticks_of(command)),
      EXT => "EXT".to_string(),
      NOTE_OFF => "NOTE_OFF".to_string(),
      _ => command_of(command).map_or(format!("0x{command:02X}"), |(name, _)| name.to_string()),
   }
}

/// The name of a key: 60 is "c4".
pub fn key_name(key: i64) -> String {
   let name = KEY_NAMES[key.rem_euclid(OCTAVE) as usize];
   format!("{name}{}", key.div_euclid(OCTAVE) - OCTAVES_BELOW)
}

/// A whole number, in the base its prefix names.
pub fn parse_number(text: &str, place: &str) -> Outcome<i64> {
   match whole_number(text, BY_PREFIX) {
      // A number too large for any range stays too large.
      Some(value) => Ok(i64::try_from(value).unwrap_or(if value < 0 { i64::MIN } else { i64::MAX })),
      None => refuse!("{place}: {} is not a number", repr_text(text)),
   }
}

/// The key a name such as "c4", "c#4" or "cs4" means.
fn named_key(text: &str) -> Option<i64> {
   let mut rest = text.chars();
   let letter = rest.next()?.to_ascii_lowercase();
   let natural = KEY_NAMES
      .iter()
      .position(|name| name.len() == 1 && name.starts_with(letter))? as i64;
   let mut octave = rest.as_str();
   let mut sharp = 0;

   if let Some(after) = octave.strip_prefix(['s', '#']) {
      octave = after;
      sharp = 1;
   }

   let digits = octave.strip_prefix('-').unwrap_or(octave);
   let is_number = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
   let octave: i64 = is_number.then(|| octave.parse().unwrap_or(MAX_KEY))?;
   Some((octave + OCTAVES_BELOW) * OCTAVE + natural + sharp)
}

/// A key: a number or a name.
pub fn parse_key(text: &str, place: &str) -> Outcome<i64> {
   let key = match named_key(text) {
      Some(key) => key,
      None => parse_number(text, place)?,
   };

   if !(0..=MAX_KEY).contains(&key) {
      refuse!("{place}: key {} out of 0-{MAX_KEY}", repr_text(text));
   }

   Ok(key)
}

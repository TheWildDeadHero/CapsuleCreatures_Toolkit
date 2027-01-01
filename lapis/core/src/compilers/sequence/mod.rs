//! The sequence compiler: timed scenes (stages with tracks of commands) become the engine's sequence tables.

mod commands;
mod compiler;
mod encoding;
mod values;

pub use commands::{Command, Op};
pub use compiler::{Combo, SequenceLimits, Stage, compile_sequence};

use crate::json::Json;

/// Bytes of one command in the game.
const COMMAND_BYTES: usize = 8;

/// Bytes of one stage in the game.
const STAGE_BYTES: usize = 20;

/// Bytes of one button combination in the game.
const COMBO_BYTES: usize = 8;

/// Bytes of one entry of the table of tracks.
const TRACK_ENTRY_BYTES: usize = 2;

/// A compiled sequence.
#[derive(Debug, Clone, Default)]
pub struct Sequence {
   /// The sequence's name, as its file gives it: a text, unless the file is damaged.
   pub id: Json,
   /// The commands of every track, one after the other.
   pub commands: Vec<Command>,
   /// The first command of each track.
   pub tracks: Vec<usize>,
   /// The stages, in order.
   pub stages: Vec<Stage>,
   /// The button combinations of every stage.
   pub combos: Vec<Combo>,
   /// The stage the sequence begins with.
   pub start: usize,
   /// The most tracks a stage runs at once.
   pub used_tracks: usize,
   /// One more than the highest sprite slot in use.
   pub used_sprites: i64,
   /// One more than the highest slot of a sprite that turns or grows.
   pub used_affine: i64,
   /// What is odd but allowed.
   pub warnings: Vec<String>,
}

impl Sequence {
   /// Bytes the sequence takes in the game.
   pub fn rom_bytes(&self) -> usize {
      COMMAND_BYTES * self.commands.len()
         + STAGE_BYTES * self.stages.len()
         + COMBO_BYTES * self.combos.len()
         + TRACK_ENTRY_BYTES * self.tracks.len()
   }

   /// The sequence as a record, for comparisons and developer tools.
   pub fn to_json(&self) -> Json {
      let commands = self
         .commands
         .iter()
         .map(|command| Json::array([command.op as i64, command.a, command.b, command.c]));
      let combos = self
         .combos
         .iter()
         .map(|combo| Json::array([combo.held, combo.pressed, combo.target, combo.condition]));

      Json::object([
         ("id", self.id.clone()),
         ("cmds", Json::array(commands)),
         (
            "tracks",
            Json::array(self.tracks.iter().map(|first| *first as i64)),
         ),
         ("stages", Json::array(self.stages.iter().map(Stage::to_json))),
         ("combos", Json::array(combos)),
         ("start", (self.start as i64).into()),
         ("used_tracks", (self.used_tracks as i64).into()),
         ("used_sprite", self.used_sprites.into()),
         ("used_affine", self.used_affine.into()),
         ("rom_bytes", (self.rom_bytes() as i64).into()),
         ("warnings", Json::array(self.warnings.iter().map(String::as_str))),
      ])
   }
}

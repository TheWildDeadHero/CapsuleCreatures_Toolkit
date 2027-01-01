//! One command of a file as the commands of the game.

use super::commands::{Command, Op};
use super::compiler::{Compiler, Jump};
use super::values::{
   BYTE_BITS, HALF_BITS, Q8_ONE, asset, buttons, color, decimal, fixed, layers, palettes, signed, unsigned,
};
use crate::compilers::text_encoder::BG3_MAX_FONT_GLYPHS;
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// What a command can wait for.
const WAIT_KINDS: [&str; 10] = [
   "fade",
   "sprite",
   "text",
   "input",
   "song_end",
   "song_frame",
   "blend",
   "pal_fade",
   "window",
   "cond",
];

/// How layers can mix.
const BLEND_MODES: [&str; 4] = ["off", "alpha", "brighten", "darken"];

/// Where texts can be written.
const TEXT_TARGETS: [&str; 5] = ["bg0", "bg1", "bg2", "bg3", "box"];

/// The text target that holds few glyphs.
const SMALL_TARGET: &str = "bg3";

/// Where a text's lines stand.
const ALIGNMENTS: [&str; 3] = ["left", "center", "right"];

/// Where the alignment stands in a text's argument.
const ALIGNMENT_SHIFT: u32 = 3;

/// Where "typed letter by letter" stands in a text's argument.
const TYPED_SHIFT: u32 = 5;

/// Bits of a background's number.
const BACKGROUND_BITS: u32 = 2;

/// Bits of a weight when mixing.
const WEIGHT_BITS: u32 = 5;

/// The whole weight when mixing.
const MAX_WEIGHT: i64 = 16;

/// A complete palette fade.
const MAX_FADE_AMOUNT: i64 = 16;

/// Fade in instead of out.
const FADE_IN: i64 = 1;

/// Fade to white instead of black.
const FADE_WHITE: i64 = 2;

/// The last video mode.
const LAST_VIDEO_MODE: i64 = 2;

/// The largest scale or angle.
const HALF_MAX: i64 = 0xFFFF;

/// Degrees of one turn.
const DEGREES: f64 = 360.0;

/// Parts of one turn.
const TURN_PARTS: f64 = 65536.0;

/// The keys of a window's edges.
const EDGES: [&str; 4] = ["x0", "y0", "x1", "y1"];

/// The keys of a text box's place and size.
const BOX: [&str; 4] = ["x", "y", "w", "h"];

/// Nothing where a number may be missing.
const ZERO: &Json = &Json::Integer(0);

/// The arguments of a command in a file.
struct Arguments<'a> {
   command: &'a Json,
   at: &'a str,
}

impl<'a> Arguments<'a> {
   /// An argument as it stands.
   fn get(&self, key: &str) -> Option<&'a Json> {
      self.command.get(key)
   }

   /// A number that fits some bits and must be given.
   fn unsigned(&self, key: &str, bits: u32) -> Outcome<i64> {
      unsigned(self.get(key), bits, self.at, key)
   }

   /// A number that fits some bits, or 0.
   fn unsigned_or_zero(&self, key: &str, bits: u32) -> Outcome<i64> {
      unsigned(Some(self.get(key).unwrap_or(ZERO)), bits, self.at, key)
   }

   /// A number with a sign, or 0.
   fn signed(&self, key: &str) -> Outcome<i64> {
      signed(self.get(key).unwrap_or(ZERO), self.at)
   }

   /// A speed, or 0.
   fn speed(&self, key: &str) -> Outcome<i64> {
      fixed(self.get(key).unwrap_or(ZERO), self.at)
   }

   /// Yes or no.
   fn is_set(&self, key: &str, missing: bool) -> bool {
      self.get(key).map_or(missing, Json::is_true)
   }

   /// The position of a word in a list, or of a default when it is missing.
   fn word(&self, key: &str, words: &[&str], missing: usize) -> Option<usize> {
      match self.get(key) {
         None => Some(missing),
         Some(value) => words.iter().position(|word| Some(*word) == value.as_text()),
      }
   }

   /// The command's asset.
   fn asset(&self) -> Outcome<i64> {
      asset(self.get("asset"), self.at)
   }

   /// Four numbers of one byte in one word.
   fn rectangle(&self, keys: [&str; 4]) -> Outcome<i64> {
      let mut packed = 0;

      for (index, key) in (0_u32..).zip(keys) {
         packed |= self.unsigned(key, BYTE_BITS)? << (BYTE_BITS * index);
      }

      Ok(packed)
   }
}

/// Words as messages show a list of them.
fn list_text(words: &[&str]) -> String {
   repr(&Json::array(words.iter().copied()))
}

impl Compiler<'_> {
   /// The game's commands for one command of a file that stands at a position of its track.
   pub(super) fn encode(
      &mut self,
      op: &str,
      command: &Json,
      at: &str,
      jumps: &mut Vec<Jump>,
      position: usize,
   ) -> Outcome<Vec<Command>> {
      let with = Arguments { command, at };

      if op == "pal_fade" {
         return palette_fade(&with);
      }

      let encoded = match op {
         "end" => Command::new(Op::End, 0, 0, 0),
         "wait" => Command::new(Op::Wait, 0, with.unsigned("frames", HALF_BITS)?, 0),
         "wait_for" => self.wait_for(&with)?,
         "fade" => fade(&with)?,
         "video_mode" => video_mode(&with)?,
         "blend" => blend(&with)?,
         "blend_ramp" => {
            let weights = weights(&with, with.get("src"), with.get("tgt"))?;
            Command::new(Op::BlendRamp, 0, weights, with.unsigned("frames", HALF_BITS)?)
         }
         "emitter" => switched_asset(Op::Emitter, &with)?,
         "pal_anim" => switched_asset(Op::PalAnim, &with)?,
         "scanline" => switched_asset(Op::Scanline, &with)?,
         "window" => {
            let window = with.unsigned("win", 1)?;
            let flags = with.unsigned_or_zero("flags", HALF_BITS)?;
            Command::new(Op::Window, window, flags, with.rectangle(EDGES)?)
         }
         "window_move" => {
            let window = with.unsigned("win", 1)?;
            let frames = with.unsigned("frames", HALF_BITS)?;
            Command::new(Op::WindowMove, window, frames, with.rectangle(EDGES)?)
         }
         "text_box" => {
            let is_open = with.is_set("open", true);
            let place = if is_open { with.rectangle(BOX)? } else { 0 };
            Command::new(Op::TextBox, is_open.into(), 0, place)
         }
         "text_style" => Command::new(Op::TextStyle, with.unsigned("style", BYTE_BITS)?, 0, 0),
         "text" => self.text(&with)?,
         "text_clear" => text_clear(&with)?,
         "map_show" => Command::new(Op::MapShow, 0, 0, with.asset()?),
         "map_hide" => Command::new(Op::MapShow, 0, 0, 0),
         "map_camera" => Command::new(Op::MapCamera, 0, with.signed("x")?, with.signed("y")?),
         "map_scroll" => Command::new(Op::MapScroll, 0, with.speed("vx")?, with.speed("vy")?),
         "song" => {
            let frames = with.unsigned_or_zero("fade_in", HALF_BITS)?;
            Command::new(Op::Song, 0, frames, with.asset()?)
         }
         "song_stop" => Command::new(Op::Song, 0, 0, 0),
         "song_fade" => Command::new(Op::SongFade, 0, with.unsigned("frames", HALF_BITS)?, 0),
         "sfx" => Command::new(Op::Sfx, 0, 0, with.asset()?),
         "jump" => {
            jumps.push(Jump::new(position, with.get("to"), at));
            Command::new(Op::Jump, 0, 0, 0)
         }
         "if" => {
            jumps.push(Jump::new(position, with.get("to"), at));
            let condition = self.condition(with.get("cond"), at)?;
            Command::new(Op::If, condition, 0, with.is_set("not", false).into())
         }
         "repeat" => Command::new(Op::Repeat, 0, with.unsigned("count", HALF_BITS)?, 0),
         "for_each" => {
            let list = self.list(with.get("list"), at)?;
            Command::new(Op::ForEach, list, with.unsigned_or_zero("max", HALF_BITS)?, 0)
         }
         "goto" => Command::new(Op::Goto, self.target(with.get("to"), at)?, 0, 0),
         _ if op.starts_with("bg_") => background(op, &with)?,
         _ => self.sprite(op, &with)?,
      };

      Ok(vec![encoded])
   }

   /// Waiting for something.
   fn wait_for(&mut self, with: &Arguments) -> Outcome<Command> {
      let at = with.at;
      let what = with.get("what").and_then(Json::as_text).unwrap_or_default();
      let Some(kind) = WAIT_KINDS.iter().position(|kind| *kind == what) else {
         refuse!("{at}: wait_for 'what' must be one of {}", list_text(&WAIT_KINDS));
      };
      let argument = match what {
         "sprite" => self.sprite_slot(with.get("slot"), at, false)?,
         "input" => {
            let mask = buttons(with.get("keys"), at)?;

            if mask == 0 {
               refuse!("{at}: wait_for input needs keys");
            }

            mask
         }
         "song_frame" => with.unsigned("frame", HALF_BITS)?,
         "cond" => self.condition(with.get("cond"), at)?,
         _ => 0,
      };

      Ok(Command::new(Op::WaitFor, kind as i64, argument, 0))
   }

   /// A command about a sprite.
   fn sprite(&mut self, op: &str, with: &Arguments) -> Outcome<Command> {
      let is_affine = op == "spr_affine";
      let slot = self.sprite_slot(with.get("slot"), with.at, is_affine)?;
      let switch = i64::from(with.is_set("on", true));

      Ok(match op {
         "spr_load" => Command::new(Op::SprLoad, slot, 0, with.asset()?),
         "spr_show" => Command::new(Op::SprShow, slot, 1, 0),
         "spr_hide" => Command::new(Op::SprShow, slot, 0, 0),
         "spr_pos" => Command::new(Op::SprPos, slot, with.signed("x")?, with.signed("y")?),
         "spr_move" => {
            let (across, down) = (with.speed("vx")?, with.speed("vy")?);
            let frames = with.unsigned_or_zero("frames", HALF_BITS)?;
            Command::new(Op::SprMove, slot, across, down | frames << HALF_BITS)
         }
         "spr_anim" => Command::new(Op::SprAnim, slot, with.unsigned("anim", HALF_BITS)?, 0),
         "spr_obj_window" => Command::new(Op::SprObjWindow, slot, switch, 0),
         "spr_blend" => Command::new(Op::SprBlend, slot, switch, 0),
         _ => affine(slot, with)?,
      })
   }

   /// Writing a text.
   fn text(&self, with: &Arguments) -> Outcome<Command> {
      let at = with.at;
      let target = with.word("target", &TEXT_TARGETS, TEXT_TARGETS.len() - 1);
      let alignment = with.word("align", &ALIGNMENTS, 0);
      let (Some(target), Some(alignment)) = (target, alignment) else {
         let (targets, alignments) = (list_text(&TEXT_TARGETS), list_text(&ALIGNMENTS));
         refuse!("{at}: text target must be {targets}, align {alignments}");
      };
      let (_, glyphs) = self.code_page.font_span();

      if TEXT_TARGETS[target] == SMALL_TARGET && glyphs > BG3_MAX_FONT_GLYPHS {
         refuse!(
            "{at}: text on bg3 needs a font of at most {BG3_MAX_FONT_GLYPHS} glyphs; code page {} has {glyphs} \
             (use bg0-bg2 or the box)",
            repr_text(&self.code_page.id)
         );
      }

      let is_typed = i64::from(with.is_set("typed", false));
      let style = target as i64 | (alignment as i64) << ALIGNMENT_SHIFT | is_typed << TYPED_SHIFT;
      let place =
         with.unsigned_or_zero("x", BYTE_BITS)? | with.unsigned_or_zero("y", BYTE_BITS)? << BYTE_BITS;
      Ok(Command::new(Op::Text, style, place, with.asset()?))
   }
}

/// A palette fade: its color, then the fade.
fn palette_fade(with: &Arguments) -> Outcome<Vec<Command>> {
   let at = with.at;
   let amount = with.unsigned("amount", WEIGHT_BITS)?;

   if amount > MAX_FADE_AMOUNT {
      refuse!("{at}: amount is 0..{MAX_FADE_AMOUNT} (0 = original colors)");
   }

   let black = Json::from("#000000");
   let color = color(with.get("color").unwrap_or(&black), at)?;
   let frames = with.unsigned_or_zero("frames", HALF_BITS)?;
   let palettes = palettes(with.get("palettes"), at)?;
   Ok(vec![
      Command::new(Op::PalFadeColor, 0, color, 0),
      Command::new(Op::PalFade, amount, frames, palettes),
   ])
}

/// Fading the screen.
fn fade(with: &Arguments) -> Outcome<Command> {
   let direction = with
      .word("dir", &["out", "in"], usize::MAX)
      .filter(|found| *found < 2);
   let color = with.word("color", &["black", "white"], 0);
   let (Some(direction), Some(color)) = (direction, color) else {
      refuse!("{}: fade needs dir in|out and color black|white", with.at);
   };
   let style = (direction as i64 * FADE_IN) | (color as i64 * FADE_WHITE);
   Ok(Command::new(
      Op::Fade,
      style,
      with.unsigned_or_zero("frames", HALF_BITS)?,
      0,
   ))
}

/// Setting the video mode.
fn video_mode(with: &Arguments) -> Outcome<Command> {
   let mode = with.get("mode");
   let mode = mode.and_then(|mode| mode.as_integer().or(mode.as_bool().map(i64::from)));

   match mode {
      Some(mode) if (0..=LAST_VIDEO_MODE).contains(&mode) => Ok(Command::new(Op::VideoMode, mode, 0, 0)),
      _ => refuse!("{}: video mode must be 0, 1 or 2 (C-01d)", with.at),
   }
}

/// Two weights in one half word.
fn weights(with: &Arguments, source: Option<&Json>, target: Option<&Json>) -> Outcome<i64> {
   let source = unsigned(source, WEIGHT_BITS, with.at, "src")?;
   let target = unsigned(target, WEIGHT_BITS, with.at, "tgt")?;

   if source > MAX_WEIGHT || target > MAX_WEIGHT {
      refuse!("{}: blend weights are 0..{MAX_WEIGHT}", with.at);
   }

   Ok(source | target << BYTE_BITS)
}

/// Mixing layers.
fn blend(with: &Arguments) -> Outcome<Command> {
   let at = with.at;
   let mode = BLEND_MODES
      .iter()
      .position(|mode| with.get("mode").and_then(Json::as_text) == Some(*mode));
   let Some(mode) = mode else {
      refuse!("{at}: blend mode must be one of {}", list_text(&BLEND_MODES));
   };
   let source = with.get("src").unwrap_or(ZERO);
   let target = with.get("tgt").unwrap_or(ZERO);
   let weights = weights(with, Some(source), Some(target))?;
   let masks = layers(with.get("src_layers"), at)? | layers(with.get("tgt_layers"), at)? << BYTE_BITS;
   Ok(Command::new(Op::Blend, mode as i64, weights, masks))
}

/// Starting or stopping something that has an asset.
fn switched_asset(op: Op, with: &Arguments) -> Outcome<Command> {
   let is_on = with.is_set("on", true);

   if is_on && with.get("asset").is_none() {
      refuse!("{}: {op} start needs an asset", with.at);
   }

   let slot = match op {
      Op::Scanline => with.unsigned("bg", BACKGROUND_BITS)?,
      _ => with.unsigned("slot", BYTE_BITS)?,
   };
   let asset = if is_on { with.asset()? } else { 0 };
   Ok(Command::new(op, slot, is_on.into(), asset))
}

/// Clearing text.
fn text_clear(with: &Arguments) -> Outcome<Command> {
   let Some(target) = with.word("target", &TEXT_TARGETS, TEXT_TARGETS.len() - 1) else {
      refuse!(
         "{}: text target must be one of {}",
         with.at,
         list_text(&TEXT_TARGETS)
      );
   };
   let rows =
      with.unsigned_or_zero("row", BYTE_BITS)? | with.unsigned_or_zero("rows", BYTE_BITS)? << BYTE_BITS;
   Ok(Command::new(Op::TextClear, target as i64, rows, 0))
}

/// A command about a background.
fn background(op: &str, with: &Arguments) -> Outcome<Command> {
   let background = with.unsigned("bg", BACKGROUND_BITS)?;

   Ok(match op {
      "bg_load" => Command::new(Op::BgLoad, background, 0, with.asset()?),
      "bg_show" => Command::new(Op::BgShow, background, 1, 0),
      "bg_hide" => Command::new(Op::BgShow, background, 0, 0),
      "bg_pos" => Command::new(Op::BgPos, background, with.signed("x")?, with.signed("y")?),
      _ => Command::new(Op::BgScroll, background, with.speed("vx")?, with.speed("vy")?),
   })
}

/// Turning and growing a sprite.
fn affine(slot: i64, with: &Arguments) -> Outcome<Command> {
   let at = with.at;
   let number = |key: &str, missing: f64| with.get(key).map_or(Ok(missing), decimal);
   let scale = (number("scale", 1.0)? * Q8_ONE).round_ties_even() as i64;

   if !(0..=HALF_MAX).contains(&scale) {
      refuse!("{at}: scale out of range");
   }

   let angle = (number("angle", 0.0)? / DEGREES * TURN_PARTS).round_ties_even() as i64;

   if !(0..=HALF_MAX).contains(&angle) {
      refuse!("{at}: angle must be 0 <= degrees < 360");
   }

   let frames = with.unsigned_or_zero("frames", HALF_BITS)?;
   Ok(Command::new(
      Op::SprAffine,
      slot,
      scale,
      angle | frames << HALF_BITS,
   ))
}

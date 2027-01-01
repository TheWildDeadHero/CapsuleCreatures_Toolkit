//! The commands of a sequence's tracks: their numbers in the game and the keys each takes in a file.

use std::fmt;

/// What a command does; the number is the one the game uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Op {
   /// Ends the track.
   End,
   /// Waits some frames.
   Wait,
   /// Waits for something to finish or happen.
   WaitFor,
   /// Fades the screen.
   Fade,
   /// Sets the video mode.
   VideoMode,
   /// Loads a background.
   BgLoad,
   /// Shows or hides a background.
   BgShow,
   /// Places a background.
   BgPos,
   /// Moves a background steadily.
   BgScroll,
   /// Sets how layers mix.
   Blend,
   /// Changes the mix over time.
   BlendRamp,
   /// Loads a sprite.
   SprLoad,
   /// Shows or hides a sprite.
   SprShow,
   /// Places a sprite.
   SprPos,
   /// Moves a sprite.
   SprMove,
   /// Plays a sprite's animation.
   SprAnim,
   /// Makes a sprite a window.
   SprObjWindow,
   /// Turns or grows a sprite.
   SprAffine,
   /// Mixes a sprite with what is behind it.
   SprBlend,
   /// Starts or stops a particle emitter.
   Emitter,
   /// Starts or stops a palette animation.
   PalAnim,
   /// Sets the color of the next palette fade.
   PalFadeColor,
   /// Fades palettes to a color.
   PalFade,
   /// Starts or stops a scanline effect.
   Scanline,
   /// Sets a window.
   Window,
   /// Moves a window's edges.
   WindowMove,
   /// Opens or closes the text box.
   TextBox,
   /// Sets the text style.
   TextStyle,
   /// Writes a text.
   Text,
   /// Clears text.
   TextClear,
   /// Shows or hides a map.
   MapShow,
   /// Places the map's camera.
   MapCamera,
   /// Moves the map's camera steadily.
   MapScroll,
   /// Starts or stops the music.
   Song,
   /// Fades the music out.
   SongFade,
   /// Plays a sound effect.
   Sfx,
   /// Goes on at a label.
   Jump,
   /// Goes on at a label when a condition holds.
   If,
   /// Begins a loop.
   Repeat,
   /// Begins a loop over a list.
   ForEach,
   /// Ends a loop.
   Next,
   /// Leaves the stage.
   Goto,
}

/// The names of the commands, by number.
const OP_NAMES: [&str; 42] = [
   "end",
   "wait",
   "wait_for",
   "fade",
   "video_mode",
   "bg_load",
   "bg_show",
   "bg_pos",
   "bg_scroll",
   "blend",
   "blend_ramp",
   "spr_load",
   "spr_show",
   "spr_pos",
   "spr_move",
   "spr_anim",
   "spr_obj_window",
   "spr_affine",
   "spr_blend",
   "emitter",
   "pal_anim",
   "pal_fade_color",
   "pal_fade",
   "scanline",
   "window",
   "window_move",
   "text_box",
   "text_style",
   "text",
   "text_clear",
   "map_show",
   "map_camera",
   "map_scroll",
   "song",
   "song_fade",
   "sfx",
   "jump",
   "if",
   "repeat",
   "for_each",
   "next",
   "goto",
];

impl Op {
   /// The command's name.
   pub fn name(self) -> &'static str {
      OP_NAMES[self as usize]
   }
}

impl fmt::Display for Op {
   fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
      out.write_str(self.name())
   }
}

/// One compiled command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
   /// What it does.
   pub op: Op,
   /// Its small argument.
   pub a: i64,
   /// Its middle argument.
   pub b: i64,
   /// Its large argument.
   pub c: i64,
}

impl Command {
   /// A command with its arguments.
   pub fn new(op: Op, a: i64, b: i64, c: i64) -> Self {
      Self { op, a, b, c }
   }

   /// Whether time passes while it runs.
   pub fn takes_time(&self) -> bool {
      self.op == Op::WaitFor || self.op == Op::Wait && self.b > 0
   }
}

/// The keys each command takes in a file, next to `op`; nothing for a command that does not exist.
pub fn keys_of(op: &str) -> Option<&'static [&'static str]> {
   Some(match op {
      "end" | "map_hide" | "song_stop" | "next" => &[],
      "wait" | "song_fade" => &["frames"],
      "wait_for" => &["what", "slot", "keys", "frame", "cond"],
      "fade" => &["dir", "color", "frames"],
      "video_mode" => &["mode"],
      "bg_load" => &["bg", "asset"],
      "bg_show" | "bg_hide" => &["bg"],
      "bg_pos" => &["bg", "x", "y"],
      "bg_scroll" => &["bg", "vx", "vy"],
      "blend" => &["mode", "src", "tgt", "src_layers", "tgt_layers"],
      "blend_ramp" => &["src", "tgt", "frames"],
      "spr_load" => &["slot", "asset"],
      "spr_show" | "spr_hide" => &["slot"],
      "spr_pos" => &["slot", "x", "y"],
      "spr_move" => &["slot", "vx", "vy", "frames"],
      "spr_anim" => &["slot", "anim"],
      "spr_obj_window" | "spr_blend" => &["slot", "on"],
      "spr_affine" => &["slot", "scale", "angle", "frames"],
      "emitter" | "pal_anim" => &["slot", "on", "asset"],
      "pal_fade" => &["palettes", "color", "amount", "frames"],
      "scanline" => &["bg", "on", "asset"],
      "window" => &["win", "flags", "x0", "y0", "x1", "y1"],
      "window_move" => &["win", "x0", "y0", "x1", "y1", "frames"],
      "text_box" => &["open", "x", "y", "w", "h"],
      "text_style" => &["style"],
      "text" => &["target", "x", "y", "align", "typed", "asset"],
      "text_clear" => &["target", "row", "rows"],
      "map_show" | "sfx" => &["asset"],
      "map_camera" => &["x", "y"],
      "map_scroll" => &["vx", "vy"],
      "song" => &["asset", "fade_in"],
      "label" => &["name"],
      "jump" | "goto" => &["to"],
      "if" => &["cond", "not", "to"],
      "repeat" => &["count"],
      "for_each" => &["list", "max"],
      _ => return None,
   })
}

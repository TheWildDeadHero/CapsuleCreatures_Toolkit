//! How a window types: its storage, its speed and what the buttons do.

use super::*;

/// The memory a window's tiles take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Storage {
   /// Cells across.
   pub width: i64,
   /// Cells down.
   pub height: i64,
}

impl Storage {
   /// Cells.
   pub fn tiles(self) -> i64 {
      self.width.max(0) * self.height.max(0)
   }

   /// Bytes.
   pub fn bytes(self) -> i64 {
      self.tiles() * TILE_BYTES
   }

   /// Whether the engine takes a window of this size.
   pub fn fits(self) -> bool {
      (1..=max_tiles()).contains(&self.tiles())
   }

   /// What to tell the user.
   pub fn text(self) -> String {
      format!(
         "{} tiles, {} bytes (TileBuffer<{}, {}>)",
         self.tiles(),
         self.bytes(),
         self.width,
         self.height
      )
   }
}

/// How a window types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Typing {
   /// A glyph every few frames.
   #[default]
   Interval,
   /// A counter runs after every code read.
   Counter,
}

/// What a held button does while text types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speedup {
   /// The rest shows at once.
   #[default]
   Rest,
   /// A glyph shows every frame.
   PerFrame,
   /// Nothing.
   None,
}

/// How a window looks and types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowSettings {
   /// Cells across.
   pub width: i64,
   /// Cells down.
   pub height: i64,
   /// Pixels left of a line's start.
   pub left: i64,
   /// Pixels above the first line.
   pub top: i64,
   /// Lines shown.
   pub lines: i64,
   /// Palette entry of ink.
   pub ink: u8,
   /// Palette entry of shadow.
   pub shadow: u8,
   /// Palette entry of the rest; 0 is see-through.
   pub background: u8,
   /// Frames between two glyphs.
   pub frames_per_char: i64,
   /// Pixels a scroll moves in a frame; 0 scrolls at once.
   pub scroll_speed: i64,
   /// How it types.
   pub typing: Typing,
   /// Frames counted after each code read.
   pub char_delay: i64,
   /// What a held button does.
   pub speedup: Speedup,
   /// Frames before the first code.
   pub lead_frames: i64,
   /// The glyph that waits for a button.
   pub arrow: Option<u8>,
   /// The image that waits for a button in its place.
   pub arrow_image: Option<ArrowImage>,
}

impl Default for WindowSettings {
   /// The engine's defaults: a window without cells.
   fn default() -> Self {
      Self {
         width: 0,
         height: 0,
         left: 0,
         top: 0,
         lines: 1,
         ink: PIXEL_INK,
         shadow: PIXEL_SHADOW,
         background: 0,
         frames_per_char: 1,
         scroll_speed: 1,
         typing: Typing::Interval,
         char_delay: 0,
         speedup: Speedup::Rest,
         lead_frames: 0,
         arrow: None,
         arrow_image: None,
      }
   }
}

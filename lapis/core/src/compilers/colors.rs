//! Colors as the GBA shows them.

use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

use super::manifests::shown;

/// Bits an 8-bit channel loses.
const DROPPED_BITS: u32 = 3;

/// Shift that repeats a channel's top bits below it when it is made 8 bits wide.
const REPEAT_SHIFT: u32 = 2;

/// Position of green in a BGR555 number.
const GREEN_SHIFT: u32 = 5;

/// Position of blue in a BGR555 number.
const BLUE_SHIFT: u32 = 10;

/// Highest value of a channel.
const CHANNEL_MAX: u8 = 31;

/// Length of a "#rrggbb" text.
const HEX_LENGTH: usize = 7;

/// Digits per channel of a "#rrggbb" text.
const CHANNEL_DIGITS: usize = 2;

/// Base of a "#rrggbb" text.
const HEX: u32 = 16;

/// Channels of a color.
pub const CHANNELS: usize = 3;

/// A color's 8-bit red, green and blue.
pub type Rgb = [u8; CHANNELS];

/// A color with 5 bits per channel (red, green, blue: 0-31). Colors are ordered by red, green, then blue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Color5(pub [u8; CHANNELS]);

impl Color5 {
   /// The color a palette bank the map lacks is drawn in (magenta).
   pub const MISSING: Self = Self([CHANNEL_MAX, 0, CHANNEL_MAX]);

   /// A color from 8-bit channels.
   pub fn from_rgb(rgb: Rgb) -> Self {
      Self(rgb.map(|channel| channel >> DROPPED_BITS))
   }

   /// The color as one BGR555 number.
   pub fn bgr555(self) -> u16 {
      let [r, g, b] = self.0.map(u16::from);
      r | (g << GREEN_SHIFT) | (b << BLUE_SHIFT)
   }

   /// A color from one BGR555 number.
   pub fn from_bgr555(number: u16) -> Self {
      let channel = |shift: u32| (number >> shift) as u8 & CHANNEL_MAX;
      Self([channel(0), channel(GREEN_SHIFT), channel(BLUE_SHIFT)])
   }

   /// The color as manifests write it.
   pub fn hex(self) -> String {
      hex_text(self.expanded())
   }

   /// A manifest color, checked.
   pub fn parse(value: Option<&Json>, at: &str) -> Outcome<Self> {
      let text = value.and_then(Json::as_text);

      if !text.is_some_and(|text| text.starts_with('#') && text.chars().count() == HEX_LENGTH) {
         refuse!("{at}: colors are strings like '#336699', got {}", shown(value));
      }

      match text.and_then(parse_rgb) {
         Some(rgb) => Ok(Self::from_rgb(rgb)),
         None => refuse!("{at}: bad color {}", shown(value)),
      }
   }

   /// The color with 8-bit channels, as the GBA's screen shows it.
   pub fn expanded(self) -> Rgb {
      self
         .0
         .map(|channel| (channel << DROPPED_BITS) | (channel >> REPEAT_SHIFT))
   }

   /// Squared distance to another color.
   pub fn distance(self, other: Self) -> i32 {
      let square = |(a, b): (u8, u8)| (i32::from(a) - i32::from(b)).pow(2);
      self.0.into_iter().zip(other.0).map(square).sum()
   }
}

/// An 8-bit color as "#rrggbb".
pub fn hex_text([r, g, b]: Rgb) -> String {
   format!("#{r:02x}{g:02x}{b:02x}")
}

/// The channels of a "#rrggbb" text; nothing for another text.
pub fn parse_rgb(text: &str) -> Option<Rgb> {
   let digits = text.strip_prefix('#').filter(|_| text.len() == HEX_LENGTH)?;

   if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
      return None;
   }

   let channel =
      |i: usize| u8::from_str_radix(&digits[i * CHANNEL_DIGITS..(i + 1) * CHANNEL_DIGITS], HEX).ok();
   Some([channel(0)?, channel(1)?, channel(2)?])
}

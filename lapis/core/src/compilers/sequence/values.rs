//! The checked values of a sequence's commands: numbers, colors, buttons, layers, palettes and assets.

use crate::compilers::manifests::{asset_key, items_of};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// The buttons, by bit.
const BUTTONS: [&str; 10] = [
   "A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L",
];

/// The layers that can mix, by bit.
const LAYERS: [&str; 6] = ["bg0", "bg1", "bg2", "bg3", "obj", "backdrop"];

/// The asset reference that means "the current list item".
const ITEM_REFERENCE: &str = "$item";

/// The key of the current list item.
const ITEM_KEY: i64 = 0xFFFF_FFFF;

/// Bits of a byte.
pub const BYTE_BITS: u32 = 8;

/// Bits of a half word.
pub const HALF_BITS: u32 = 16;

/// The bits a half word keeps of a number with a sign.
const HALF_MASK: i64 = 0xFFFF;

/// A factor of 1.
pub const Q8_ONE: f64 = 256.0;

/// Digits of a color, after the `#`.
const COLOR_DIGITS: usize = 6;

/// Digits of one part of a color.
const PART_DIGITS: usize = 2;

/// The lowest bits of a color's part, which the console does not show.
const DROPPED_BITS: u32 = 3;

/// Bits of one part of a console color.
const PART_BITS: usize = 5;

/// The last palette of backgrounds and of sprites.
const LAST_PALETTE: u32 = 15;

/// The bit of the first sprite palette.
const SPRITE_PALETTE_BIT: u32 = 16;

/// A value as a whole number, fractions cut off; texts count as numbers when they are written as one.
pub fn whole(value: &Json) -> Outcome<i64> {
   match value {
      Json::Bool(given) => Ok(i64::from(*given)),
      Json::Integer(number) => Ok(*number),
      Json::Decimal(number) => Ok(number.trunc() as i64),
      Json::Text(text) => text.trim().parse().map_err(|_| {
         let shown = repr_text(text);
         StudioError::new(format!("invalid literal for int() with base 10: {shown}"))
      }),
      other => Err(StudioError::new(format!(
         "int() argument must be a string, a bytes-like object or a real number, not '{}'",
         type_name(other)
      ))),
   }
}

/// A value as a number.
pub fn decimal(value: &Json) -> Outcome<f64> {
   match value {
      Json::Bool(given) => Ok(f64::from(u8::from(*given))),
      Json::Integer(number) => Ok(*number as f64),
      Json::Decimal(number) => Ok(*number),
      Json::Text(text) => text.trim().parse().map_err(|_| {
         let shown = repr_text(text);
         StudioError::new(format!("could not convert string to float: {shown}"))
      }),
      other => Err(StudioError::new(format!(
         "float() argument must be a string or a real number, not '{}'",
         type_name(other)
      ))),
   }
}

/// What the engine's compilers call a value's type.
fn type_name(value: &Json) -> &'static str {
   match value {
      Json::Array(_) => "list",
      Json::Object(_) => "dict",
      _ => "NoneType",
   }
}

/// The key of an asset such as `song:TOWN`.
pub fn asset(reference: Option<&Json>, at: &str) -> Outcome<i64> {
   let text = reference.and_then(Json::as_text);

   if text == Some(ITEM_REFERENCE) {
      return Ok(ITEM_KEY);
   }

   match text.and_then(|text| text.split_once(':')) {
      Some((name_space, name)) => Ok(asset_key(name_space, name, at)?.into()),
      None => Err(StudioError::new(format!(
         "{at}: asset reference must be 'namespace:NAME', got {}",
         repr(reference.unwrap_or(&Json::Null))
      ))),
   }
}

/// Whether a reference means the current list item.
pub fn is_list_item(reference: Option<&Json>) -> bool {
   reference.and_then(Json::as_text) == Some(ITEM_REFERENCE)
}

/// The bits of some buttons.
pub fn buttons(names: Option<&Json>, at: &str) -> Outcome<i64> {
   let mut mask = 0;

   for name in items_of(names).iter() {
      let wanted = name.as_text().map(str::to_uppercase);
      let found = BUTTONS
         .iter()
         .position(|button| Some(*button) == wanted.as_deref());
      let Some(bit) = found else {
         let known = repr(&Json::array(BUTTONS));
         refuse!("{at}: unknown key {} (expected one of {known})", repr(name));
      };
      mask |= 1 << bit;
   }

   Ok(mask)
}

/// The bits of some layers.
pub fn layers(names: Option<&Json>, at: &str) -> Outcome<i64> {
   let mut mask = 0;

   for name in items_of(names).iter() {
      let Some(bit) = LAYERS.iter().position(|layer| Some(*layer) == name.as_text()) else {
         refuse!("{at}: unknown layer {}", repr(name));
      };
      mask |= 1 << bit;
   }

   Ok(mask)
}

/// A factor with eight bits after the point, as a half word.
pub fn fixed(value: &Json, at: &str) -> Outcome<i64> {
   let number = (decimal(value)? * Q8_ONE).round_ties_even() as i64;

   if i16::try_from(number).is_err() {
      refuse!("{at}: {} out of Q8.8 range", plain(value));
   }

   Ok(number & HALF_MASK)
}

/// A number with a sign, as a half word.
pub fn signed(value: &Json, at: &str) -> Outcome<i64> {
   let number = whole(value)?;

   if i16::try_from(number).is_err() {
      refuse!("{at}: {} out of int16 range", plain(value));
   }

   Ok(number & HALF_MASK)
}

/// A number without a sign that fits some bits.
pub fn unsigned(value: Option<&Json>, bits: u32, at: &str, name: &str) -> Outcome<i64> {
   let Some(value) = value.filter(|value| !value.is_null()) else {
      refuse!("{at}: missing {name}");
   };
   let highest = (1_i64 << bits) - 1;
   let number = whole(value)?;

   if !(0..=highest).contains(&number) {
      refuse!("{at}: {name} {} out of range 0..{highest}", plain(value));
   }

   Ok(number)
}

/// A color such as `#ff8000`, as the console stores it.
pub fn color(value: &Json, at: &str) -> Outcome<i64> {
   let digits = value
      .as_text()
      .and_then(|text| text.strip_prefix('#'))
      .filter(|digits| digits.len() == COLOR_DIGITS && digits.chars().all(|c| c.is_ascii_hexdigit()));
   let Some(digits) = digits else {
      refuse!("{at}: color must be '#rrggbb'");
   };
   let part = |index: usize| {
      let from = index * PART_DIGITS;
      let value = i64::from_str_radix(&digits[from..from + PART_DIGITS], 16).unwrap_or_default();
      (value >> DROPPED_BITS) << (index * PART_BITS)
   };

   Ok(part(0) | part(1) | part(2))
}

/// The palettes `bg:0-3`, `obj:5` or `bg:all` name: the first bit, the first and the last palette.
fn palette_range(text: &str) -> Option<(u32, u32, u32)> {
   let (kind, range) = text.split_once(':')?;
   let base = match kind {
      "bg" => 0,
      "obj" => SPRITE_PALETTE_BIT,
      _ => return None,
   };
   let number = |digits: &str| {
      let is_number = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
      is_number.then(|| digits.parse().unwrap_or(u32::MAX))
   };

   if range == "all" {
      return Some((base, 0, LAST_PALETTE));
   }

   match range.split_once('-') {
      Some((first, last)) => Some((base, number(first)?, number(last)?)),
      None => number(range).map(|only| (base, only, only)),
   }
}

/// The bits of some palettes.
pub fn palettes(names: Option<&Json>, at: &str) -> Outcome<i64> {
   let mut mask = 0_i64;

   for name in items_of(names).iter() {
      let Some((base, first, last)) = palette_range(&plain(name)) else {
         let shown = repr(name);
         refuse!("{at}: palette spec {shown} must look like 'bg:0-3', 'obj:5', 'bg:all'");
      };

      if first > last || last > LAST_PALETTE {
         refuse!("{at}: palette range {} outside 0-15", repr(name));
      }

      for palette in first..=last {
         mask |= 1 << (base + palette);
      }
   }

   if mask == 0 {
      refuse!("{at}: pal_fade needs at least one palette");
   }

   Ok(mask)
}

//! A game's build settings: the "build" object of its project manifest, with the ranges the engine's build accepts.

use std::fmt;

use indexmap::IndexMap;

use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text::{DECIMAL, stripped, whole_number};
use crate::refuse;

/// Cycles of a VBlank: 68 lines of 1,232 cycles.
const VBLANK_CYCLES: i64 = 68 * 1232;

/// Cycles the largest piece of a streamed upload costs: 4 KB from ROM.
const PIECE_CYCLES: i64 = 64 + (4096 / 4) * 6;

/// The most slots of a queue's ring.
const MAX_SLOTS: i64 = 128;

/// What the screen arena's bytes are a multiple of.
const ARENA_ALIGN: i64 = 4;

/// The fewest, the usual and the most bytes of the screen arena.
const ARENA_BYTES: [i64; 3] = [1024, 32 * 1024, 192 * 1024];

/// The setting of the GBA's wait states.
pub const WAITCNT: &str = "gba_waitcnt";

/// Bits of WAITCNT that must be 0: one is not used, the other cannot be written.
const WAITCNT_RESERVED: i64 = 0xA000;

/// What a number in base 16 begins with.
const HEX_PREFIX: &str = "0x";

const HEX: u32 = 16;

/// The key of a project manifest with the settings.
pub const BUILD_KEY: &str = "build";

/// The key of the memory budgets, which are no setting of the program.
pub const BUDGETS_KEY: &str = "memory_budgets";

/// The budgets' key of the ones per owner.
const OWNERS_KEY: &str = "owners";

/// The owner of what is in no namespace.
const GLOBAL_OWNER: &str = "(global)";

const IWRAM_BYTES: i64 = 32 * 1024;

const EWRAM_BYTES: i64 = 256 * 1024;

/// The memories a budget can be for, with their bytes.
const REGIONS: [(&str, i64); 4] = [
   ("iwram", IWRAM_BYTES),
   ("iwram_code", IWRAM_BYTES),
   ("iwram_data", IWRAM_BYTES),
   ("ewram", EWRAM_BYTES),
];

/// A build setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
   /// Its key in the "build" object.
   pub key: &'static str,
   /// The engine's own value.
   pub default: i64,
   /// The lowest value.
   pub lowest: i64,
   /// The highest value.
   pub highest: i64,
   /// What it is for.
   pub text: &'static str,
   /// Whether only powers of two are taken.
   pub is_power_of_two: bool,
   /// Whether it is written in base 16.
   pub is_hex: bool,
   /// What it is a multiple of.
   pub multiple: i64,
}

/// Every setting, in the order they are shown.
pub const SETTINGS: [Setting; 5] = [
   Setting {
      key: "vram_must_land_slots",
      default: 32,
      lowest: 4,
      highest: MAX_SLOTS,
      text: "VRAM queue: must-land ring slots (palettes, tilemap rows; all land at the next VBlank)",
      is_power_of_two: true,
      is_hex: false,
      multiple: 1,
   },
   Setting {
      key: "vram_streaming_slots",
      default: 64,
      lowest: 4,
      highest: MAX_SLOTS,
      text: "VRAM queue: streaming ring slots (tiles and large loads, 4 KB pieces while the budget lasts)",
      is_power_of_two: true,
      is_hex: false,
      multiple: 1,
   },
   Setting {
      key: "vram_budget_cycles",
      default: VBLANK_CYCLES - 16384,
      lowest: 4 * (PIECE_CYCLES + 1),
      highest: VBLANK_CYCLES,
      text: "VRAM queue: cycles of each VBlank for uploads (the rest is register and OAM copies and, later, the \
             audio mix)",
      is_power_of_two: false,
      is_hex: false,
      multiple: 1,
   },
   Setting {
      key: WAITCNT,
      default: 0x4014,
      lowest: 0,
      highest: 0xFFFF,
      text: "GBA: WAITCNT at start-up (ROM and SRAM wait states, prefetch); the queue's cost table assumes the \
             default ROM 3/1",
      is_power_of_two: false,
      is_hex: true,
      multiple: 1,
   },
   Setting {
      key: "screen_arena_bytes",
      default: ARENA_BYTES[1],
      lowest: ARENA_BYTES[0],
      highest: ARENA_BYTES[2],
      text: "Screens: bytes of the screen arena (EWRAM on the GBA) the open screens borrow their buffers from; it \
             holds the deepest chain of screens open at once (capsule/screen/arena.h)",
      is_power_of_two: false,
      is_hex: false,
      multiple: ARENA_ALIGN,
   },
];

/// The setting with a key.
pub fn setting(key: &str) -> Option<&'static Setting> {
   SETTINGS.iter().find(|setting| setting.key == key)
}

/// A number as a manifest or a user gives it: whole, or a text in base 10 or (after "0x") 16.
fn number_of(name: &str, raw: &Json) -> Outcome<i64> {
   if let Some(number) = raw.as_integer() {
      return Ok(number);
   }

   if let Json::BigInteger(digits) = raw {
      return Ok(if digits.starts_with('-') {
         i64::MIN
      } else {
         i64::MAX
      });
   }

   let Some(text) = raw.as_text() else {
      refuse!("{name}: expected a number, got {}", repr(raw));
   };
   let digits = stripped(text);
   let is_hex = digits
      .get(..HEX_PREFIX.len())
      .is_some_and(|start| start.eq_ignore_ascii_case(HEX_PREFIX));

   match whole_number(digits, if is_hex { HEX } else { DECIMAL }) {
      Some(number) => Ok(i64::try_from(number).unwrap_or(if number < 0 { i64::MIN } else { i64::MAX })),
      None => refuse!("{name}: {} is not a number", repr_text(text)),
   }
}

impl Setting {
   /// The value of what a manifest or a user gives.
   pub fn parse(&self, raw: &Json) -> Outcome<i64> {
      let key = self.key;
      let value = number_of(key, raw)?;

      if !(self.lowest..=self.highest).contains(&value) {
         let shown = match raw {
            Json::BigInteger(digits) if !self.is_hex => digits.clone(),
            _ => self.show(value),
         };
         refuse!(
            "{key}: {shown} is outside {}..{}",
            self.show(self.lowest),
            self.show(self.highest)
         );
      }

      if self.is_power_of_two && value.count_ones() > 1 {
         refuse!("{key}: {value} is not a power of two");
      }

      if value % self.multiple != 0 {
         refuse!("{key}: {value} is not a multiple of {}", self.multiple);
      }

      if key == WAITCNT && value & WAITCNT_RESERVED != 0 {
         refuse!(
            "{key}: bits 13 and 15 of WAITCNT must be 0 ({})",
            self.show(value)
         );
      }

      Ok(value)
   }

   /// A value as manifests write it.
   pub fn show(&self, value: i64) -> String {
      if !self.is_hex {
         return value.to_string();
      }

      let sign = if value < 0 { "-" } else { "" };
      let width = 4 - sign.len();
      format!("{HEX_PREFIX}{sign}{:0width$X}", value.unsigned_abs())
   }

   /// A value as it is stored.
   pub fn stored(&self, value: i64) -> Json {
      if self.is_hex {
         self.show(value).into()
      } else {
         value.into()
      }
   }
}

// -- wait states ------------------------------------------------------------------------------------------------------

/// What a field of WAITCNT can be: a number of cycles, or a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitChoice {
   /// Cycles.
   Cycles(i64),
   /// A word.
   Word(&'static str),
}

impl fmt::Display for WaitChoice {
   fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
      match self {
         Self::Cycles(cycles) => write!(f, "{cycles}"),
         Self::Word(word) => f.write_str(word),
      }
   }
}

impl WaitChoice {
   /// The choice as a value.
   pub fn json(self) -> Json {
      match self {
         Self::Cycles(cycles) => cycles.into(),
         Self::Word(word) => word.into(),
      }
   }
}

/// A field of WAITCNT.
#[derive(Clone, Copy, Debug)]
pub struct WaitField {
   /// Its name.
   pub name: &'static str,
   /// Its lowest bit.
   shift: u32,
   /// What its values mean.
   pub choices: &'static [WaitChoice],
}

/// Cycles of the first access of a memory.
const FIRST_CYCLES: [WaitChoice; 4] = [
   WaitChoice::Cycles(4),
   WaitChoice::Cycles(3),
   WaitChoice::Cycles(2),
   WaitChoice::Cycles(8),
];

/// Every field, the lowest bits first.
pub const WAIT_FIELDS: [WaitField; 9] = [
   WaitField {
      name: "sram",
      shift: 0,
      choices: &FIRST_CYCLES,
   },
   WaitField {
      name: "ws0_first",
      shift: 2,
      choices: &FIRST_CYCLES,
   },
   WaitField {
      name: "ws0_second",
      shift: 4,
      choices: &[WaitChoice::Cycles(2), WaitChoice::Cycles(1)],
   },
   WaitField {
      name: "ws1_first",
      shift: 5,
      choices: &FIRST_CYCLES,
   },
   WaitField {
      name: "ws1_second",
      shift: 7,
      choices: &[WaitChoice::Cycles(4), WaitChoice::Cycles(1)],
   },
   WaitField {
      name: "ws2_first",
      shift: 8,
      choices: &FIRST_CYCLES,
   },
   WaitField {
      name: "ws2_second",
      shift: 10,
      choices: &[WaitChoice::Cycles(8), WaitChoice::Cycles(1)],
   },
   WaitField {
      name: "phi",
      shift: 11,
      choices: &[
         WaitChoice::Word("off"),
         WaitChoice::Word("4.19 MHz"),
         WaitChoice::Word("8.38 MHz"),
         WaitChoice::Word("16.78 MHz"),
      ],
   },
   WaitField {
      name: "prefetch",
      shift: 14,
      choices: &[WaitChoice::Word("off"), WaitChoice::Word("on")],
   },
];

impl WaitField {
   /// What a WAITCNT value says for this field.
   pub fn of(&self, value: i64) -> WaitChoice {
      let bits = usize::try_from(value >> self.shift).unwrap_or(0);
      self.choices[bits % self.choices.len()]
   }
}

/// A WAITCNT value with some fields changed; of a field given twice the last counts.
pub fn with_wait_fields(value: i64, fields: &[(String, Json)]) -> Outcome<i64> {
   let mut merged = 0;

   for field in &WAIT_FIELDS {
      let changed = fields.iter().rev().find(|(name, _)| name == field.name);
      let wanted = changed.map_or_else(|| field.of(value).json(), |(_, choice)| choice.clone());
      let Some(place) = field.choices.iter().position(|choice| choice.json() == wanted) else {
         let known = Json::array(field.choices.iter().map(|choice| choice.json()));
         refuse!(
            "WAITCNT {}: {} is not one of {}",
            field.name,
            repr(&wanted),
            repr(&known)
         );
      };
      merged |= i64::try_from(place).unwrap_or(0) << field.shift;
   }

   if let Some(unknown) = fields
      .iter()
      .map(|(name, _)| name)
      .find(|name| !WAIT_FIELDS.iter().any(|field| field.name == *name))
   {
      refuse!("unknown WAITCNT field {}", repr_text(unknown));
   }

   Ok(merged)
}

// -- the whole object -------------------------------------------------------------------------------------------------

/// The settings a "build" object gives, checked.
pub fn parse(build: Option<&Json>) -> Outcome<IndexMap<&'static str, i64>> {
   let mut values = IndexMap::new();
   let Some(build) = build.filter(|build| !build.is_null()) else {
      return Ok(values);
   };
   let Some(build) = build.as_object() else {
      refuse!("\"build\" must be an object");
   };

   for (key, raw) in build {
      if key == BUDGETS_KEY {
         check_budgets(raw)?;
         continue;
      }

      let Some(setting) = setting(key) else {
         let known: Vec<&str> = SETTINGS.iter().map(|setting| setting.key).collect();
         refuse!(
            "unknown build setting {} (known: {}, {BUDGETS_KEY})",
            repr_text(key),
            known.join(", ")
         );
      };
      values.insert(setting.key, setting.parse(raw)?);
   }

   Ok(values)
}

fn region_names() -> String {
   REGIONS.map(|(name, _)| name).join(", ")
}

fn check_regions<'a>(regions: impl Iterator<Item = (&'a String, &'a Json)>, place: &str) -> Outcome<()> {
   for (name, raw) in regions {
      let Some((_, bytes)) = REGIONS.iter().find(|(known, _)| known == name) else {
         refuse!(
            "{place}: unknown region {} (regions: {})",
            repr_text(name),
            region_names()
         );
      };
      let full = format!("{place}.{name}");
      let value = number_of(&full, raw)?;

      if !(0..=*bytes).contains(&value) {
         refuse!("{full}: {value} is outside 0..{bytes}");
      }
   }

   Ok(())
}

/// Whether a text is C++ namespaces joined with "::".
fn is_namespace(text: &str) -> bool {
   text.split("::").all(|part| {
      let begins_well = part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
      begins_well && part.chars().all(|c| c.is_alphanumeric() || c == '_')
   })
}

/// Checks the memory budgets: bytes per memory, for the program and per owner.
fn check_budgets(raw: &Json) -> Outcome<()> {
   if raw.is_null() {
      return Ok(());
   }

   let Some(budgets) = raw.as_object() else {
      refuse!("{BUDGETS_KEY} must be an object");
   };

   if let Some(owners) = budgets.get(OWNERS_KEY) {
      let Some(owners) = owners.as_object() else {
         refuse!("{BUDGETS_KEY}.{OWNERS_KEY} must be an object of owner -> region budgets");
      };

      for (owner, regions) in owners {
         if owner != GLOBAL_OWNER && !is_namespace(owner) {
            refuse!(
               "{BUDGETS_KEY}: owner {} is not a namespace (such as capsule::audio) or {GLOBAL_OWNER}",
               repr_text(owner)
            );
         }

         let place = format!("{BUDGETS_KEY}.{OWNERS_KEY}.{owner}");
         let Some(regions) = regions.as_object() else {
            refuse!("{place} must be an object of region budgets ({})", region_names());
         };
         check_regions(regions.iter(), &place)?;
      }
   }

   check_regions(budgets.iter().filter(|(key, _)| *key != OWNERS_KEY), BUDGETS_KEY)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_numbers_as_the_build_does() {
      let budget = &SETTINGS[2];
      assert_eq!(budget.parse(&" 60000 ".into()), Ok(60000));
      assert!(budget.parse(&"5".into()).is_err());
      let wait = &SETTINGS[3];
      assert_eq!(wait.parse(&"0X4010".into()), Ok(0x4010));
      assert_eq!(wait.show(-5), "0x-005");
      let refused = wait.parse(&"0x2000".into()).expect_err("a reserved bit");
      assert_eq!(
         refused.message(),
         "gba_waitcnt: bits 13 and 15 of WAITCNT must be 0 (0x2000)"
      );
   }

   #[test]
   fn changes_fields_of_the_wait_states() {
      let fields = [("ws0_first".to_string(), 4.into())];
      assert_eq!(with_wait_fields(0x4014, &fields), Ok(0x4010));
      let fields = [("prefetch".to_string(), "x".into())];
      let refused = with_wait_fields(0x4014, &fields).expect_err("no such choice");
      assert_eq!(
         refused.message(),
         "WAITCNT prefetch: 'x' is not one of ['off', 'on']"
      );
   }
}

//! The fields every entry of a bestiary has: their kinds, their ranges and where their values are.

use indexmap::{IndexMap, IndexSet};

use super::checks::{check_keys, distinct_texts, integer, list_of, name_of};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The kind of a parameter with several values.
pub const LIST_KIND: &str = "list";

/// The kinds of parameters; the last holds several values of another.
pub const KINDS: [&str; 7] = ["number", "text", "choice", "flags", "species", "area", LIST_KIND];

/// Where a parameter's values are.
pub const STORAGES: [&str; 2] = ["rom", SAVE_STORAGE];

/// The storage that changes during the game.
pub const SAVE_STORAGE: &str = "save";

/// A species or area value that names none.
pub const NO_VALUE: i64 = 0xFFFF;

/// Most parameters.
pub const MAX_PARAMETERS: usize = 64;

/// Most choices of a parameter.
const MAX_CHOICES: usize = 0xFFFE;

/// Most flags of a parameter.
const MAX_FLAGS: usize = 32;

/// Most flags of a parameter that changes.
const MAX_SAVE_FLAGS: usize = 31;

/// Most values of a list, and most characters of a text.
const MAX_LENGTH: i64 = 255;

/// Bits of a number that gives neither its bits nor its highest value.
const DEFAULT_BITS: i64 = 16;

/// Most bits of a number.
const MAX_BITS: i64 = 32;

/// Most choices one byte tells apart.
const BYTE_VALUES: usize = 256;

/// Bytes a value may take, with their bits.
const WIDTHS: [(usize, u32); 3] = [(1, 8), (2, 16), (4, 32)];

/// The kind of a scalar value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
   /// A whole number.
   Number,
   /// A text in the game's code page.
   Text,
   /// One of some names.
   Choice,
   /// Several of some names.
   Flags,
   /// A species of the battle.
   Species,
   /// An area of the bestiary.
   Area,
}

/// A parameter of the entries.
#[derive(Clone, Debug)]
pub struct Parameter {
   /// Its name.
   pub name: String,
   /// The kind of its value, or of a list's values.
   pub kind: Kind,
   /// Whether it holds several values.
   pub is_list: bool,
   /// Whether its values change during the game.
   pub is_saved: bool,
   /// The key its values have in a save.
   pub save_key: u32,
   /// Bytes of a value.
   pub bytes: usize,
   /// Whether a value may be negative.
   pub is_signed: bool,
   /// The lowest value.
   pub lowest: i64,
   /// The highest value.
   pub highest: i64,
   /// Most values of a list, or most characters of a text.
   pub longest: i64,
   /// A choice's names.
   pub choices: Vec<String>,
   /// The flags' names.
   pub flags: Vec<String>,
   /// The default as given.
   pub default: Option<Json>,
}

impl Parameter {
   /// Whether a research task or a reveal rule can count with it.
   pub fn is_counter(&self) -> bool {
      self.is_saved && self.kind == Kind::Number
   }
}

/// The keys of a parameter's kind, sorted.
pub fn parameter_keys(kind: &str) -> &'static [&'static str] {
   match kind {
      "number" => &["bits", "default", "kind", "max", "min", "name", "storage"],
      "text" => &["default", "kind", "max", "name", "storage"],
      "choice" => &["choices", "default", "kind", "name", "storage"],
      "flags" => &["default", "flags", "kind", "name", "storage"],
      LIST_KIND => &[
         "bits", "choices", "default", "flags", "kind", "length", "max", "min", "name", "of", "storage",
      ],
      _ => &["default", "kind", "name", "storage"],
   }
}

fn kind_of(word: &str) -> Kind {
   match word {
      "text" => Kind::Text,
      "choice" => Kind::Choice,
      "flags" => Kind::Flags,
      "species" => Kind::Species,
      "area" => Kind::Area,
      _ => Kind::Number,
   }
}

/// Reads the parameters.
pub fn parameters(bestiary: &Json, file: &str) -> Outcome<Vec<Parameter>> {
   let mut names = IndexSet::new();
   let mut save_keys: IndexMap<u32, String> = IndexMap::new();
   let mut found = Vec::new();
   let Some(given) = bestiary.given("parameters") else {
      return Ok(found);
   };
   let message = format!("{file}: parameters lists up to {MAX_PARAMETERS} parameters");

   for (i, parameter) in list_of(Some(given), 0, MAX_PARAMETERS, &message)?
      .iter()
      .enumerate()
   {
      let at = format!("{file}: parameters[{i}]");

      if parameter.as_object().is_none() {
         refuse!("{at}: expected an object");
      }

      let given_kind = parameter.text("kind");
      let Some(kind) = KINDS.into_iter().find(|kind| Some(*kind) == given_kind) else {
         refuse!("{at}: kind must be one of {}", KINDS.join(", "));
      };
      check_keys(parameter, parameter_keys(kind), &at)?;
      let name = name_of(parameter, "name", &at, &mut names)?;
      let at = format!("{file}: parameter {}", repr_text(&name));
      let storage = match parameter.get("storage") {
         None => Some(STORAGES[0]),
         Some(storage) => storage.as_text(),
      };

      if !storage.is_some_and(|storage| STORAGES.contains(&storage)) {
         refuse!("{at}: storage must be one of {}", STORAGES.join(", "));
      }

      let made = read_rules(parameter, kind, storage == Some(SAVE_STORAGE), &name, &at)?;

      if made.is_saved {
         let other = save_keys.entry(made.save_key).or_insert_with(|| name.clone());

         if *other != name {
            refuse!(
               "{at}: its save key equals parameter {}'s; rename one",
               repr_text(other)
            );
         }
      }

      found.push(made);
   }

   Ok(found)
}

fn read_rules(parameter: &Json, kind: &str, is_saved: bool, name: &str, at: &str) -> Outcome<Parameter> {
   let mut made = Parameter {
      name: name.to_string(),
      kind: kind_of(kind),
      is_list: kind == LIST_KIND,
      is_saved,
      save_key: save_key(name),
      bytes: 2,
      is_signed: false,
      lowest: 0,
      highest: 0,
      longest: 0,
      choices: Vec::new(),
      flags: Vec::new(),
      default: parameter.given("default").cloned(),
   };
   let length = |key: &str| match parameter.has(key) {
      true => integer(parameter.get(key), 1, MAX_LENGTH, &format!("{at} {key}")),
      false => Ok(MAX_LENGTH),
   };

   match kind {
      LIST_KIND => {
         let kinds: Vec<&str> = KINDS
            .into_iter()
            .filter(|kind| !["text", LIST_KIND].contains(kind))
            .collect();
         let Some(of) = parameter.text("of").filter(|of| kinds.contains(of)) else {
            refuse!("{at}: of names the items' kind: one of {}", kinds.join(", "));
         };

         if is_saved {
            refuse!("{at}: a list is ROM data (storage \"rom\")");
         }

         made.kind = kind_of(of);
         read_values(parameter, &mut made, at)?;
         made.longest = length("length")?;
      }
      "text" => {
         if is_saved {
            refuse!("{at}: a text is ROM data (storage \"rom\")");
         }

         made.longest = length("max")?;
      }
      _ => {
         read_values(parameter, &mut made, at)?;

         if is_saved && made.flags.len() > MAX_SAVE_FLAGS {
            refuse!(
               "{at}: a save parameter holds up to {MAX_SAVE_FLAGS} flags (a write keeps the value within the int32 \
                range)"
            );
         }
      }
   }

   Ok(made)
}

/// The values one kind allows.
fn read_values(parameter: &Json, made: &mut Parameter, at: &str) -> Outcome<()> {
   let named = |key: &str, most: usize| {
      distinct_texts(parameter.get(key))
         .filter(|names| (1..=most).contains(&names.len()))
         .filter(|names| names.iter().all(|name| !stripped(name).is_empty()))
         .ok_or_else(|| StudioError::new(format!("{at}: {key} lists 1 to {most} unique names")))
   };

   match made.kind {
      Kind::Number => {
         (made.lowest, made.highest) = number_range(parameter, at)?;
         made.is_signed = made.lowest < 0;
         made.bytes = width_of(made.lowest, made.highest);
      }
      Kind::Choice => {
         made.choices = named("choices", MAX_CHOICES)?;
         made.highest = made.choices.len() as i64 - 1;
         made.bytes = if made.choices.len() <= BYTE_VALUES { 1 } else { 2 };
      }
      Kind::Flags => {
         made.flags = named("flags", MAX_FLAGS)?;
         let every = (1i64 << made.flags.len()) - 1;
         made.highest = every.min(i32::MAX.into());
         made.bytes = width_of(0, every);
      }
      _ => made.highest = NO_VALUE,
   }

   Ok(())
}

/// The lowest and the highest value of a number.
fn number_range(parameter: &Json, at: &str) -> Outcome<(i64, i64)> {
   let (least, most) = (i64::from(i32::MIN), i64::from(i32::MAX));
   let given_bits = match parameter.given("bits") {
      Some(bits) => Some(integer(Some(bits), 1, MAX_BITS, &format!("{at} bits"))?),
      None => None,
   };
   let lowest = match parameter.has("min") {
      true => integer(parameter.get("min"), least, most, &format!("{at} min"))?,
      false => 0,
   };
   let bits = given_bits.unwrap_or(if parameter.has("max") {
      MAX_BITS
   } else {
      DEFAULT_BITS
   });
   let is_signed = lowest < 0;
   let top = (1i64 << (bits - i64::from(is_signed))) - 1;
   let bottom = if is_signed { -(1i64 << (bits - 1)) } else { 0 };
   let default = Json::from(top.min(most));
   let highest = integer(
      parameter.get("max").or(Some(&default)),
      lowest,
      most,
      &format!("{at} max"),
   )?;

   if lowest < bottom || highest > top {
      let signed = if is_signed { "signed " } else { "" };
      refuse!("{at}: [{lowest}, {highest}] does not fit {bits} {signed}bits");
   }

   Ok((lowest, highest))
}

/// The bytes that hold every value of a range.
fn width_of(lowest: i64, highest: i64) -> usize {
   let fits = |bits: u32| {
      let half = 1i64 << (bits - 1);
      (lowest >= 0 && highest < 1i64 << bits) || (lowest >= -half && highest < half)
   };
   let found = WIDTHS.into_iter().find(|(_, bits)| fits(*bits));
   found.map_or(4, |(bytes, _)| bytes)
}

/// The key a parameter's values have in a save.
fn save_key(name: &str) -> u32 {
   const BASIS: u32 = 0x811C_9DC5;
   const PRIME: u32 = 0x0100_0193;
   format!("bestiary:{name}")
      .bytes()
      .fold(BASIS, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(PRIME))
}

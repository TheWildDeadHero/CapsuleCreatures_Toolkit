//! How a MIDI file is converted: one line of options, as the hardware's converter takes them, or a manifest's fields.

use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::python_text::words;
use crate::refuse;

/// Ticks of a beat, unless they are doubled.
pub const CLOCKS_PER_BEAT: i64 = 24;

/// Letters of the options without a value, and of those with one.
const FLAGS: &str = "EXN";
const VALUES: &str = "GLPRV";

/// What the keys of instrument sets begin with.
const INSTRUMENTS_PREFIX: &str = "instruments:";

/// How a MIDI file is converted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
   /// Master volume.
   pub volume: i64,
   /// The key of the instrument set.
   pub instruments: String,
   /// The song's priority.
   pub priority: i64,
   /// Its reverb; nothing leaves the mixer's.
   pub reverb: Option<i64>,
   /// Whether a beat has twice the ticks.
   pub is_doubled: bool,
   /// Whether notes keep their exact lengths.
   pub is_exact: bool,
   /// Whether what repeats is written once.
   pub is_compressed: bool,
   /// The song's name, if the options give one.
   pub name: Option<String>,
}

impl Default for Options {
   fn default() -> Self {
      Self {
         volume: 127,
         instruments: format!("{INSTRUMENTS_PREFIX}dummy"),
         priority: 0,
         reverb: None,
         is_doubled: false,
         is_exact: false,
         is_compressed: true,
         name: None,
      }
   }
}

/// The whole number a text begins with; what follows does not count.
fn leading_number(text: &str, letter: char) -> Outcome<i64> {
   let trimmed = crate::python_text::stripped(text);
   let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
   let count = digits.chars().take_while(char::is_ascii_digit).count();
   let end = trimmed.len() - digits.len() + count;

   if count == 0 {
      refuse!("-{letter}: not a number: {}", repr_text(text));
   }

   // Too large for any range either way.
   Ok(trimmed[..end].parse().unwrap_or(i64::MAX))
}

impl Options {
   /// How many times the usual ticks a beat has.
   pub fn factor(&self) -> i64 {
      if self.is_doubled { 2 } else { 1 }
   }

   /// Reads a line such as "-E -R50 -G_set -V080".
   pub fn parse(line: &str) -> Outcome<Self> {
      let mut options = Self::default();
      let mut words = words(line).into_iter();

      while let Some(word) = words.next() {
         let mut rest = word.chars();

         if rest.next() != Some('-') {
            continue;
         }

         let Some(letter) = rest.next().map(|letter| letter.to_ascii_uppercase()) else {
            continue;
         };

         if FLAGS.contains(letter) {
            options.is_exact |= letter == 'E';
            options.is_doubled |= letter == 'X';
            options.is_compressed &= letter != 'N';
            continue;
         }

         if !VALUES.contains(letter) {
            refuse!("unknown option {}", repr_text(word));
         }

         let value = match rest.as_str() {
            "" => words
               .next()
               .ok_or_else(|| StudioError::new(format!("{word}: missing value")))?,
            value => value,
         };

         match letter {
            'G' => {
               let set = value.strip_prefix('_').unwrap_or(value);
               options.instruments = format!("{INSTRUMENTS_PREFIX}{set}");
            }
            'L' => options.name = Some(value.to_string()),
            'P' => options.priority = leading_number(value, letter)?,
            'R' => options.reverb = Some(leading_number(value, letter)?),
            _ => options.volume = leading_number(value, letter)?,
         }
      }

      Ok(options)
   }

   /// The options of a song in a manifest: its "options" line, then its own fields.
   pub fn of_entry(entry: &Json) -> Outcome<Self> {
      let mut options = Self::parse(&entry.get("options").map(plain).unwrap_or_default())?;
      let whole = |name: &str| {
         let value = entry.get(name)?;
         let number = value.as_integer().or(value.as_bool().map(i64::from));
         Some(number.ok_or_else(|| StudioError::new(format!("'{name}' must be an integer"))))
      };

      if let Some(volume) = whole("volume") {
         options.volume = volume?;
      }

      if let Some(priority) = whole("priority") {
         options.priority = priority?;
      }

      match entry.get("reverb") {
         None => {}
         Some(Json::Null) => options.reverb = None,
         Some(value) => match value.as_integer() {
            Some(reverb) => options.reverb = Some(reverb),
            None => refuse!("'reverb' must be an integer or null"),
         },
      }

      if let Some(set) = entry.get("instruments") {
         options.instruments = plain(set);
      }

      if let Some(clocks) = entry.get("clocks_per_beat") {
         const DOUBLED: i64 = CLOCKS_PER_BEAT * 2;
         options.is_doubled = match clocks.as_integer() {
            Some(CLOCKS_PER_BEAT) => false,
            Some(DOUBLED) => true,
            _ => refuse!("'clocks_per_beat' must be {CLOCKS_PER_BEAT} or {DOUBLED}"),
         };
      }

      if let Some(exact) = entry.get("exact_gate") {
         options.is_exact = exact.is_true();
      }

      if let Some(compress) = entry.get("compress") {
         options.is_compressed = compress.is_true();
      }

      Ok(options)
   }

   /// The options as a line (without the name).
   pub fn line(&self) -> String {
      let set = self
         .instruments
         .split_once(':')
         .map_or(self.instruments.as_str(), |(_, set)| set);
      let mut words = vec![
         format!("-V{:03}", self.volume),
         format!("-G{set}"),
         format!("-P{}", self.priority),
      ];
      words.extend(self.reverb.map(|reverb| format!("-R{reverb}")));
      let flags = [
         (self.is_doubled, "-X"),
         (self.is_exact, "-E"),
         (!self.is_compressed, "-N"),
      ];
      words.extend(
         flags
            .iter()
            .filter(|(is_set, _)| *is_set)
            .map(|(_, word)| word.to_string()),
      );
      words.join(" ")
   }
}

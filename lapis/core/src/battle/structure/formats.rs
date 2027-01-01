//! The battle formats: the sides, where everyone stands, and who reaches whom.

use super::policies::BATTLE_PLACE;
use super::set_or_remove;
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::common::{Texts, U8_MAX, default_page};
use crate::compilers::battle::turn::{
   FORMAT_RANGES, MAX_POSITIONS, MAX_SIDES, MIN_SIDES, ON_TARGET_FAINTED, compile_formats,
};
use crate::error::Outcome;
use crate::json::{Json, plain, repr};
use crate::refuse;
use crate::texts::code_pages::page_for;

/// A format's key of whom its battlers reach.
pub const RANGE_KEY: &str = "range";

/// A format's key of the most creatures of a party.
pub const PARTY_MAX_KEY: &str = "party_max";

/// A format's key of what happens when the chosen target is gone.
pub const FAINTED_KEY: &str = "on_target_fainted";

/// The fields of a format that can be set.
pub const FORMAT_FIELDS: [&str; 3] = [RANGE_KEY, PARTY_MAX_KEY, FAINTED_KEY];

const SIDES_KEY: &str = "sides";

/// A place on the screen.
pub type Spot = (i64, i64);

/// What stands somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
   /// The battler of a position.
   Position,
   /// The presenters of a side.
   Presenters,
}

impl Standing {
   fn key(self) -> &'static str {
      match self {
         Self::Position => "layout",
         Self::Presenters => "stands",
      }
   }

   fn word(self) -> &'static str {
      match self {
         Self::Position => "position",
         Self::Presenters => "side",
      }
   }
}

/// A battle format.
#[derive(Clone, Debug, PartialEq)]
pub struct FormatRow {
   /// Its name.
   pub name: String,
   /// The positions of each side.
   pub sides: Vec<Vec<Json>>,
   /// Whom a battler reaches.
   pub range: String,
   /// Where each position is.
   pub places: Vec<Spot>,
   /// Where each side's presenters are.
   pub stands: Vec<Spot>,
   /// Whether the format says where the presenters are; else they are at their side's first position.
   pub has_own_stands: bool,
   /// The most creatures of a party; nothing for as many as a party has.
   pub party_max: Option<Json>,
   /// What happens when the chosen target is gone.
   pub on_target_fainted: String,
   /// What the engine says against it.
   pub problem: Option<String>,
}

impl FormatRow {
   /// How many positions it has.
   pub fn positions(&self) -> usize {
      self.sides.iter().map(Vec::len).sum()
   }

   /// The side of a position.
   pub fn side_of(&self, position: usize) -> Option<usize> {
      let position = Json::from(position);
      self.sides.iter().position(|side| side.contains(&position))
   }

   /// The format in words, with its place.
   fn text(&self, index: usize, party_size: i64) -> String {
      let spots = |spots: &[Spot]| {
         let shown = spots
            .iter()
            .enumerate()
            .map(|(at, (x, y))| format!("{at}@{x},{y}"));
         shown.collect::<Vec<_>>().join(" ")
      };
      let side = |side: &Vec<Json>| side.iter().map(plain).collect::<Vec<_>>().join(",");
      let sides = self.sides.iter().map(side).collect::<Vec<_>>().join(" | ");
      let first = if self.has_own_stands {
         ""
      } else {
         " (first positions)"
      };
      let party = self
         .party_max
         .as_ref()
         .map_or(format!("{party_size} (party size)"), plain);
      let problem = self.problem.as_ref().map(|problem| format!("; error: {problem}"));
      format!(
         "{index} {}: sides {sides}; range {}; places {}; stands {}{first}; party_max {party}; target fainted {}{}",
         self.name,
         self.range,
         spots(&self.places),
         spots(&self.stands),
         self.on_target_fainted,
         problem.unwrap_or_default()
      )
   }
}

/// The spots of a list; an odd entry is the corner of the screen.
fn spots_of(format: &Json, key: &str) -> Vec<Spot> {
   let spot = |value: &Json| {
      let numbers = value.as_array().map(Vec::as_slice);

      match numbers {
         Some([x, y]) => x.as_integer().zip(y.as_integer()).unwrap_or_default(),
         _ => Spot::default(),
      }
   };
   format.entries(key).iter().map(spot).collect()
}

fn json_spots(spots: &[Spot]) -> Json {
   Json::array(spots.iter().map(|(x, y)| Json::array([*x, *y])))
}

impl BattleProject {
   /// Compiles a format on its own.
   fn check_format(&self, format: &Json) -> Outcome<()> {
      let texts = Texts {
         page: page_for(self.battle().path()).or_else(|_| default_page())?,
         terms: None,
         field: None,
      };
      compile_formats(
         std::slice::from_ref(format),
         BATTLE_PLACE,
         &texts,
         self.party_size(),
      )
      .map(|_| ())
   }

   /// The formats with where everyone stands.
   pub fn formats(&self) -> Vec<FormatRow> {
      let row = |format: &Json| {
         let sides = format.entries(SIDES_KEY).iter().filter_map(Json::as_array);
         let sides: Vec<Vec<Json>> = sides.cloned().collect();
         let places = spots_of(format, Standing::Position.key());
         let first = |side: &Vec<Json>| {
            let position = side.first().and_then(Json::as_integer);
            let position = position.and_then(|position| usize::try_from(position).ok());
            position
               .and_then(|position| places.get(position))
               .copied()
               .unwrap_or_default()
         };
         let has_own_stands = format.list(Standing::Presenters.key()).is_some();
         let word = |key: &str, missing: &str| format.get(key).map_or(missing.to_string(), plain);
         FormatRow {
            name: format.get("name").map_or("None".to_string(), plain),
            stands: if has_own_stands {
               spots_of(format, Standing::Presenters.key())
            } else {
               sides.iter().map(first).collect()
            },
            range: word(RANGE_KEY, FORMAT_RANGES[0]),
            party_max: format.given(PARTY_MAX_KEY).cloned(),
            on_target_fainted: word(FAINTED_KEY, ON_TARGET_FAINTED[0]),
            problem: self
               .check_format(format)
               .err()
               .map(|problem| problem.message().to_string()),
            sides,
            places,
            has_own_stands,
         }
      };
      let formats = self.list(Kind::Formats.key());
      let formats = formats.iter().filter(|format| format.as_object().is_some());
      formats.map(row).collect()
   }

   /// Changes a format; refused when it compiled before and does not after.
   fn change_format(&self, name: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      let format = |project: &Self| Outcome::Ok(project.entry(Kind::Formats, name)?.clone());
      let was_fine = self.check_format(&format(self)?).is_ok();
      self.amend_entry(Kind::Formats, name, change)?;

      if was_fine {
         self.check_format(&format(self)?)?;
      }

      Ok(())
   }

   /// Adds a format, at a place or at the end: a copy of one, or two sides of one position. Gives its name.
   pub fn add_format(&self, name: &str, copy_of: Option<&str>, index: Option<i64>) -> Outcome<String> {
      self.add_entry(Kind::Formats, name, copy_of)?;

      if let Some(index) = index {
         self.amend(Kind::Formats.key(), |data| {
            let formats = data.list_or_new(Kind::Formats.key());

            if let Some(format) = formats.pop() {
               formats.insert(super::place_in(formats.len(), Some(index)), format);
            }
         });
      }

      Ok(name.trim().to_string())
   }

   /// Removes a format nothing names; battles need one.
   pub fn remove_format(&self, name: &str) -> Outcome<()> {
      if self.names(Kind::Formats).len() <= 1 {
         refuse!("battles need a format");
      }

      self.remove_entry(Kind::Formats, name)
   }

   /// Gives a format sides with some positions each, numbered side by side. Positions keep their places.
   pub fn set_format_sides(&self, name: &str, counts: &[i64]) -> Outcome<()> {
      let is_fine = (MIN_SIDES..=MAX_SIDES).contains(&counts.len())
         && counts.iter().all(|count| *count >= 1)
         && counts.iter().fold(0_i64, |sum, count| sum.saturating_add(*count)) <= MAX_POSITIONS as i64;

      if !is_fine {
         refuse!(
            "{MIN_SIDES}-{MAX_SIDES} sides of one position or more, at most {MAX_POSITIONS} positions in all"
         );
      }

      self.change_format(name, |format| {
         let places = spots_of(format, Standing::Position.key());
         let last = places.last().copied().unwrap_or_default();
         let mut next = 0;
         let mut sides = Vec::new();

         for count in counts {
            sides.push((next..next + count).collect::<Vec<i64>>());
            next += count;
         }

         let place = |position: i64| places.get(position as usize).copied().unwrap_or(last);
         let new_places: Vec<Spot> = (0..next).map(place).collect();
         format.set(
            SIDES_KEY,
            Json::array(sides.iter().map(|side| Json::array(side.iter().copied()))),
         );
         format.set(Standing::Position.key(), json_spots(&new_places));

         if format.list(Standing::Presenters.key()).is_some() {
            let stands = spots_of(format, Standing::Presenters.key());
            let sides = sides.iter().enumerate();
            let stand = |(at, side): (usize, &Vec<i64>)| stands.get(at).copied().unwrap_or(place(side[0]));
            let stands: Vec<Spot> = sides.map(stand).collect();
            format.set(Standing::Presenters.key(), json_spots(&stands));
         }
      })
   }

   /// Moves a position, or where a side's presenters stand.
   pub fn set_format_place(&self, name: &str, what: Standing, index: i64, spot: Spot) -> Outcome<()> {
      for coordinate in [spot.0, spot.1] {
         if !(0..=U8_MAX).contains(&coordinate) {
            refuse!("screen coordinates are 0-{U8_MAX}, got {coordinate}");
         }
      }

      let format = self.formats().into_iter().find(|format| format.name == name);
      let Some(format) = format else {
         return Err(crate::battle::entries::no_entry(Kind::Formats, name));
      };
      let mut spots = match what {
         Standing::Position => format.places,
         Standing::Presenters => format.stands,
      };
      let last = spots.len() as i64 - 1;
      let own = usize::try_from(index).ok().and_then(|at| spots.get_mut(at));

      match own {
         Some(own) => *own = spot,
         None => refuse!("no {} {index} (0-{last})", what.word()),
      }

      self.change_format(name, |format| format.set(what.key(), json_spots(&spots)))
   }

   /// Lets presenters stand at their side's first position again. Tells whether they stood somewhere else.
   pub fn clear_format_stands(&self, name: &str) -> Outcome<bool> {
      let removed = self.amend_entry(Kind::Formats, name, |format| {
         format.remove(Standing::Presenters.key())
      })?;
      Ok(removed.is_some_and(|removed| !removed.is_null()))
   }

   /// Sets one of [`FORMAT_FIELDS`]; null for the engine's own.
   pub fn set_format_field(&self, name: &str, key: &str, value: Json) -> Outcome<()> {
      let words: &[&str] = match key {
         RANGE_KEY => &FORMAT_RANGES,
         FAINTED_KEY => &ON_TARGET_FAINTED,
         _ => &[],
      };
      let size = self.party_size();

      if key == PARTY_MAX_KEY {
         let fits = value
            .as_integer()
            .is_some_and(|value| (1..=size).contains(&value));

         if !value.is_null() && !fits {
            refuse!("{key}: 1 to the party size {size}, got {}", repr(&value));
         }
      } else if !value.is_null() && !value.as_text().is_some_and(|value| words.contains(&value)) {
         refuse!("{key}: one of {}, got {}", words.join(", "), repr(&value));
      }

      let value = Some(value).filter(|value| !value.is_null());
      self.change_format(name, |format| set_or_remove(format, key, value))
   }

   /// The formats as text.
   pub fn format_lines(&self) -> Vec<String> {
      let size = self.party_size();
      let formats = self.formats();
      formats
         .iter()
         .enumerate()
         .map(|(at, format)| format.text(at, size))
         .collect()
   }
}

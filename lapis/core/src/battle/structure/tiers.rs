//! The type chart's tiers, how they combine, and what the chart says of them.

use super::{listed, moved_place, place_in, set_or_remove, swap};
use crate::battle::chart::{CHART_KEY, MATCHUPS_KEY, SCALE, tier_kind};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::REFERENCES_SHOWN;
use crate::compilers::battle::chart::{DEFAULT_MODE, DEFAULT_TYPES_PER, MAX_TIERS, TIER_KINDS, exponent_of};
use crate::compilers::battle::common::U16_MAX;
use crate::compilers::ruleset::contract::{COMBINE_MODES, MAX_TYPES_PER, Q8_ONE};
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text, short_number};
use crate::refuse;

const TIERS_KEY: &str = "tiers";
const MESSAGES_KEY: &str = "messages";
const NAME_KEY: &str = "name";
const Q8_KEY: &str = "q8";
const DECISIVE_KEY: &str = "decisive";
const MESSAGE_KEY: &str = "message";
const EDITOR_KEY: &str = "editor";
const SHADE_KEY: &str = "shade";
const COMBINE_KEY: &str = "combine";
const DEFAULT_KEY: &str = "default";
const PER_SPECIES_KEY: &str = "types_per_species";
const ADDED_KEY: &str = "added_types";
const ABOVE_KEY: &str = "above";
const BELOW_KEY: &str = "below";

/// The settings of a chart.
pub const CHART_OPTIONS: [&str; 6] = [
   COMBINE_KEY,
   DEFAULT_KEY,
   PER_SPECIES_KEY,
   ADDED_KEY,
   ABOVE_KEY,
   BELOW_KEY,
];

/// The fields of a tier that can be set.
pub const TIER_FIELDS: [&str; 4] = [Q8_KEY, DECISIVE_KEY, MESSAGE_KEY, SHADE_KEY];

/// Characters of a shade, "#rrggbb".
const SHADE_LENGTH: usize = 7;

/// A tier.
#[derive(Clone, Debug, PartialEq)]
pub struct TierRow {
   /// Its name.
   pub name: String,
   /// "scale", or what it decides.
   pub kind: String,
   /// Its factor as the structure writes it; null for one that decides.
   pub q8: Json,
   /// Its factor; nothing when it decides or is broken.
   pub factor: Option<f64>,
   /// The power of two its factor is.
   pub exponent: Option<i64>,
   /// What is said when it decides.
   pub message: Option<String>,
   /// The cells that name it.
   pub uses: usize,
   /// Whether it is the tier of the cells left out.
   pub is_default: bool,
   /// The color the author chose.
   pub shade: Option<String>,
}

/// The settings of the chart, as the engine reads them.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartOptions {
   /// How the tiers of several types combine.
   pub combine: String,
   /// The tier of the cells left out.
   pub default: Option<String>,
   /// Whether the chart names that tier.
   pub is_default_given: bool,
   /// The types of a species.
   pub types_per_species: Json,
   /// The types a battler can get besides.
   pub added_types: Json,
   /// The message of more than the usual damage.
   pub above: Option<String>,
   /// The message of less.
   pub below: Option<String>,
}

/// What a new tier is made with.
#[derive(Clone, Debug, Default)]
pub struct NewTier<'a> {
   /// Its name.
   pub name: &'a str,
   /// Its factor; without one and when it decides nothing, it changes nothing.
   pub q8: Option<i64>,
   /// What it decides.
   pub decisive: Option<&'a str>,
   /// What is said when it decides.
   pub message: Option<&'a str>,
   /// Its place, or the end.
   pub index: Option<i64>,
}

impl TierRow {
   fn line(&self, index: usize) -> String {
      let what = if self.kind == SCALE {
         let factor = self
            .factor
            .map_or(String::new(), |factor| format!(" (x{})", short_number(factor)));
         let exponent = self
            .exponent
            .map_or(String::new(), |exponent| format!(", exponent {exponent}"));
         format!("q8 {}{factor}{exponent}", plain(&self.q8))
      } else {
         let message = self
            .message
            .as_ref()
            .map_or(String::new(), |message| format!(", message {message}"));
         format!("decisive {}{message}", self.kind)
      };
      let tail = if self.is_default { " [default]" } else { "" };
      format!("{index} {}: {what}; {} cell(s){tail}", self.name, self.uses)
   }
}

/// The words for the ways a tier decides.
fn decisive_words() -> String {
   TIER_KINDS[1..].join(" or ")
}

fn is_shade(text: &str) -> bool {
   let digits = text.strip_prefix('#').unwrap_or_default();
   text.len() == SHADE_LENGTH && digits.chars().all(|letter| letter.is_ascii_hexdigit())
}

fn checked_q8(value: &Json) -> Outcome<i64> {
   match value.as_integer().filter(|factor| (0..=U16_MAX).contains(factor)) {
      Some(factor) => Ok(factor),
      None => refuse!(
         "a tier's q8 is its Q8 factor from 0 to {U16_MAX} ({Q8_ONE} = x1; got {})",
         repr(value)
      ),
   }
}

impl BattleProject {
   fn chart_value(&self, key: &str) -> Option<Json> {
      self.value(CHART_KEY)?.get(key).cloned()
   }

   fn amend_chart<T>(&self, change: impl FnOnce(&mut Json) -> T) -> T {
      self.amend(CHART_KEY, |data| change(data.object_or_new(CHART_KEY)))
   }

   /// The place and a copy of a tier.
   fn tier(&self, name: &str) -> Outcome<(usize, Json)> {
      let chart = self.value(CHART_KEY);
      let tiers = chart.as_ref().map_or(&[][..], |chart| chart.entries(TIERS_KEY));

      match tiers.iter().position(|tier| tier.text(NAME_KEY) == Some(name)) {
         Some(place) => Ok((place, tiers[place].clone())),
         None => refuse!(
            "no tier {} (tiers: {})",
            repr_text(name),
            listed(&self.tier_names())
         ),
      }
   }

   fn write_tier(&self, place: usize, tier: Json) {
      self.amend_chart(|chart| chart.list_or_new(TIERS_KEY)[place] = tier);
   }

   /// The cells that name a tier: the attacking and the defending type.
   fn cells_of_tier(&self, name: &str) -> Vec<(String, String)> {
      let rows = self.chart_value(MATCHUPS_KEY).unwrap_or_default();
      let mut found = Vec::new();

      for (attacker, row) in rows.as_object().into_iter().flatten() {
         for (defender, value) in row.as_object().into_iter().flatten() {
            if self.tier_of(value).as_deref() == Some(name) {
               found.push((attacker.clone(), defender.clone()));
            }
         }
      }

      found
   }

   /// Writes a tier's name in cells.
   fn set_cells(&self, cells: &[(String, String)], tier: &str) {
      if cells.is_empty() {
         return;
      }

      self.amend_chart(|chart| {
         let rows = chart.object_or_new(MATCHUPS_KEY);
         cells
            .iter()
            .for_each(|(attacker, defender)| rows.object_or_new(attacker).set(defender, tier));
      });
   }

   /// Takes the cells of the default tier out, and the rows that are empty then.
   fn drop_default_cells(&self) {
      let default = self.default_tier().map(Json::from);
      self.amend_chart(|chart| {
         let rows = chart.get_mut(MATCHUPS_KEY).and_then(Json::as_object_mut);
         let Some(rows) = rows else {
            return;
         };
         rows.retain(|_, row| {
            let Some(cells) = row.as_object_mut() else {
               return true;
            };
            cells.retain(|_, value| Some(&*value) != default.as_ref());
            !cells.is_empty()
         });
      });
   }

   /// The chart's tiers, in its order.
   pub fn tiers(&self) -> Vec<TierRow> {
      let default = self.default_tier();
      let row = |tier: &Json| {
         let kind = tier_kind(tier);
         let q8 = tier.get(Q8_KEY).filter(|_| kind == SCALE);
         let factor = q8.and_then(Json::as_integer);
         let name = tier.get(NAME_KEY).map_or("None".to_string(), plain);
         let shade = tier.get(EDITOR_KEY).and_then(|editor| editor.text(SHADE_KEY));
         TierRow {
            kind: kind.to_string(),
            q8: q8.cloned().unwrap_or_default(),
            factor: factor.map(|factor| factor as f64 / Q8_ONE as f64),
            exponent: factor.and_then(exponent_of),
            message: tier.given(MESSAGE_KEY).map(plain).filter(|text| !text.is_empty()),
            uses: self.cells_of_tier(&name).len(),
            is_default: default.as_deref() == Some(name.as_str()),
            shade: shade.map(str::to_string),
            name,
         }
      };
      self.listed_tiers().iter().map(row).collect()
   }

   /// The settings of the chart.
   pub fn chart_options(&self) -> ChartOptions {
      let messages = self.chart_value(MESSAGES_KEY).unwrap_or_default();
      let message = |key: &str| messages.given(key).map(plain);
      ChartOptions {
         combine: self
            .chart_value(COMBINE_KEY)
            .map_or(DEFAULT_MODE.to_string(), |mode| plain(&mode)),
         default: self.default_tier(),
         is_default_given: self.chart_value(DEFAULT_KEY).is_some(),
         types_per_species: self
            .chart_value(PER_SPECIES_KEY)
            .unwrap_or(DEFAULT_TYPES_PER.into()),
         added_types: self.chart_value(ADDED_KEY).unwrap_or(0.into()),
         above: message(ABOVE_KEY),
         below: message(BELOW_KEY),
      }
   }

   fn checked_tier_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if own.is_empty() {
         refuse!("a tier name can't be empty");
      }

      if Some(own) != current && self.tier_names().iter().any(|known| known == own) {
         refuse!("there is already a tier {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   /// Checks that the battle has a message, or that none is named.
   fn check_chart_message(&self, value: &Json) -> Outcome<()> {
      let is_known = |key: &str| self.message_keys().iter().any(|known| known == key);

      if !value.is_null() && !value.as_text().is_some_and(is_known) {
         refuse!(
            "no engine message {} (an optional message needs its text in the battle's messages first)",
            repr(value)
         );
      }

      Ok(())
   }

   /// Adds a tier, inside a step of the battle. Gives its place.
   pub fn add_tier(&self, new: &NewTier<'_>) -> Outcome<usize> {
      let name = self.checked_tier_name(new.name, None)?;
      let count = self
         .value(CHART_KEY)
         .map_or(0, |chart| chart.entries(TIERS_KEY).len());

      if count >= MAX_TIERS {
         refuse!("at most {MAX_TIERS} tiers");
      }

      let mut tier = Json::object([(NAME_KEY, name.into())]);

      if let Some(decisive) = new.decisive {
         if !TIER_KINDS[1..].contains(&decisive) || new.q8.is_some() {
            refuse!("a decisive tier is {}, without q8", decisive_words());
         }

         tier.set(DECISIVE_KEY, decisive);
         self.check_chart_message(&new.message.into())?;
         set_or_remove(&mut tier, MESSAGE_KEY, new.message.map(Json::from));
      } else {
         if new.message.is_some() {
            refuse!("only a decisive tier has a message (a scaling result says the above / below messages)");
         }

         tier.set(Q8_KEY, checked_q8(&new.q8.unwrap_or(Q8_ONE).into())?);
      }

      let at = place_in(count, new.index);
      self.amend_chart(|chart| chart.list_or_new(TIERS_KEY).insert(at, tier));
      Ok(at)
   }

   /// Removes a tier, inside a step of the battle; what names it takes another tier. Gives how many cells did.
   pub fn remove_tier(&self, name: &str, replacement: Option<&str>) -> Outcome<usize> {
      let (place, _) = self.tier(name)?;
      let cells = self.cells_of_tier(name);
      let is_default = self.chart_value(DEFAULT_KEY) == Some(name.into());

      match replacement {
         None if is_default || !cells.is_empty() => {
            let default = if is_default { " and the default" } else { "" };
            refuse!(
               "tier {} is used by {} cell(s){default}: give the tier they take instead",
               repr_text(name),
               cells.len()
            );
         }
         None => {}
         Some(own) if own == name => refuse!("a tier can't replace itself"),
         Some(other) => {
            self.tier(other)?;
            self.set_cells(&cells, other);

            if is_default {
               self.amend_chart(|chart| chart.set(DEFAULT_KEY, other));
            }
         }
      }

      let before = self.ruleset_problem();
      self.amend_chart(|chart| chart.list_or_new(TIERS_KEY).remove(place));
      self.drop_default_cells();
      self.check_ruleset_kept(&format!("tier {}", repr_text(name)), before.as_deref())?;
      Ok(cells.len())
   }

   /// Renames a tier with the cells and the default that name it, inside a step of the battle. Gives how many cells
   /// did.
   pub fn rename_tier(&self, old: &str, new: &str) -> Outcome<usize> {
      let (place, mut tier) = self.tier(old)?;
      let new = self.checked_tier_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      let cells = self.cells_of_tier(old);
      self.set_cells(&cells, &new);

      if self.chart_value(DEFAULT_KEY) == Some(old.into()) {
         self.amend_chart(|chart| chart.set(DEFAULT_KEY, new.as_str()));
      }

      tier.set(NAME_KEY, new);
      self.write_tier(place, tier);
      Ok(cells.len())
   }

   /// Moves a tier up or down, inside a step of the battle. Tells whether there was room.
   pub fn move_tier(&self, name: &str, distance: isize) -> Outcome<bool> {
      let (from, _) = self.tier(name)?;
      let count = self
         .value(CHART_KEY)
         .map_or(0, |chart| chart.entries(TIERS_KEY).len());
      let Some(to) = moved_place(from, distance, count) else {
         return Ok(false);
      };
      self.amend_chart(|chart| swap(chart.list_or_new(TIERS_KEY), from, to));
      Ok(true)
   }

   /// Sets one of [`TIER_FIELDS`], inside a step of the battle; null takes it away.
   pub fn set_tier_field(&self, name: &str, field: &str, value: &Json) -> Outcome<()> {
      let (place, mut tier) = self.tier(name)?;
      let is_scaling = tier_kind(&tier) == SCALE;

      if !TIER_FIELDS.contains(&field) {
         refuse!(
            "unknown tier property {} (properties: {}; the name: rename)",
            repr_text(field),
            TIER_FIELDS.join(", ")
         );
      }

      // A cell that gives a factor would mean another tier afterwards.
      if field != SHADE_KEY {
         self.set_cells(&self.cells_of_tier(name), name);
      }

      match field {
         SHADE_KEY => {
            if !value.is_null() && !value.as_text().is_some_and(is_shade) {
               refuse!("a shade is #rrggbb (got {})", repr(value));
            }

            let given = tier.get(EDITOR_KEY).filter(|editor| editor.as_object().is_some());
            let mut editor = given.cloned().unwrap_or_else(|| Json::object([]));
            set_or_remove(
               &mut editor,
               SHADE_KEY,
               Some(value.clone()).filter(|value| !value.is_null()),
            );
            let is_empty = editor.as_object().is_none_or(|editor| editor.is_empty());
            set_or_remove(&mut tier, EDITOR_KEY, (!is_empty).then_some(editor));
         }
         Q8_KEY => {
            if !is_scaling {
               refuse!("{name} is decisive: make it a scaling tier first (decisive null)");
            }

            tier.set(Q8_KEY, checked_q8(value)?);
         }
         DECISIVE_KEY if value.is_null() => {
            tier.remove(DECISIVE_KEY);
            tier.remove(MESSAGE_KEY);

            if !tier.has(Q8_KEY) {
               tier.set(Q8_KEY, Q8_ONE);
            }
         }
         DECISIVE_KEY => {
            let Some(kind) = value.as_text().filter(|kind| TIER_KINDS[1..].contains(kind)) else {
               refuse!("decisive is {}, or null for a scaling tier", decisive_words());
            };
            tier.remove(Q8_KEY);
            tier.set(DECISIVE_KEY, kind);
         }
         _ => {
            if is_scaling && !value.is_null() {
               refuse!(
                  "only a decisive tier has a message (a scaling result says the above / below messages)"
               );
            }

            self.check_chart_message(value)?;
            set_or_remove(
               &mut tier,
               MESSAGE_KEY,
               Some(value.clone()).filter(|value| !value.is_null()),
            );
         }
      }

      self.write_tier(place, tier);
      Ok(())
   }

   /// Sets one of [`CHART_OPTIONS`], inside a step of the battle; null puts the engine's own back.
   pub fn set_chart_option(&self, option: &str, value: &Json) -> Outcome<()> {
      match option {
         ABOVE_KEY | BELOW_KEY => {
            self.check_chart_message(value)?;
            self.amend_chart(|chart| {
               let given = chart.get(MESSAGES_KEY).filter(|own| own.as_object().is_some());
               let mut messages = given.cloned().unwrap_or_else(|| Json::object([]));
               set_or_remove(
                  &mut messages,
                  option,
                  Some(value.clone()).filter(|value| !value.is_null()),
               );
               let is_empty = messages.as_object().is_none_or(|own| own.is_empty());
               set_or_remove(chart, MESSAGES_KEY, (!is_empty).then_some(messages));
            });
            return Ok(());
         }
         _ if !CHART_OPTIONS.contains(&option) => refuse!(
            "unknown chart setting {} (settings: {})",
            repr_text(option),
            CHART_OPTIONS.join(", ")
         ),
         _ if value.is_null() => {}
         COMBINE_KEY => {
            if !value.as_text().is_some_and(|mode| COMBINE_MODES.contains(&mode)) {
               refuse!("combine is one of {}", COMBINE_MODES.join(", "));
            }
         }
         DEFAULT_KEY => match value.as_text() {
            Some(name) => drop(self.tier(name)?),
            None => refuse!("no tier {} (tiers: {})", repr(value), listed(&self.tier_names())),
         },
         _ if value.as_integer().is_none() => refuse!("{option}: a whole number"),
         _ => {}
      }

      self.amend_chart(|chart| {
         set_or_remove(
            chart,
            option,
            Some(value.clone()).filter(|value| !value.is_null()),
         )
      });

      match option {
         PER_SPECIES_KEY | ADDED_KEY => self.check_type_counts()?,
         DEFAULT_KEY => self.drop_default_cells(),
         _ => {}
      }

      Ok(())
   }

   /// Refuses numbers of types the engine has no room for, or fewer than a species has.
   fn check_type_counts(&self) -> Outcome<()> {
      let options = self.chart_options();
      let most = MAX_TYPES_PER;
      let count = options
         .types_per_species
         .as_integer()
         .filter(|count| (1..=most).contains(count));
      let Some(count) = count else {
         refuse!("types_per_species is 1 to {most}");
      };
      let room = most - count;

      if !options
         .added_types
         .as_integer()
         .is_some_and(|added| (0..=room).contains(&added))
      {
         refuse!("added_types is 0 to {room} (types_per_species + added_types <= {most})");
      }

      let species = self.list(Kind::Species.key());
      let over = species
         .iter()
         .filter(|own| own.entries("types").len() as i64 > count)
         .map(|own| own.get(NAME_KEY).map_or("None".to_string(), plain));
      let over: Vec<String> = over.take(REFERENCES_SHOWN).collect();

      if !over.is_empty() {
         refuse!("these species have more than {count} types: {}", over.join(", "));
      }

      Ok(())
   }

   /// The tiers, the settings and the cells that are not of the default tier, as text.
   pub fn chart_lines(&self) -> Vec<String> {
      let options = self.chart_options();
      let or_none = |text: &Option<String>| text.clone().unwrap_or("None".to_string());
      let tiers = self.tiers();
      let mut lines: Vec<String> = tiers
         .iter()
         .enumerate()
         .map(|(index, row)| row.line(index))
         .collect();
      lines.push(format!(
         "combine {}, default {}, types per species {}, added types {}, above {}, below {}",
         options.combine,
         or_none(&options.default),
         plain(&options.types_per_species),
         plain(&options.added_types),
         or_none(&options.above),
         or_none(&options.below)
      ));
      let default = Json::from(options.default);
      let names = self.names(Kind::Types);

      for attacker in &names {
         let cells = names.iter().filter_map(|defender| {
            let tier = self.matchup(attacker, defender);
            (tier != default).then(|| format!("{defender} {}", plain(&tier)))
         });
         lines.push(format!("{attacker}: {}", cells.collect::<Vec<_>>().join(", ")));
      }

      lines
   }
}

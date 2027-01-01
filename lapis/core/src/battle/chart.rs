//! The type chart's cells.

use super::kinds::Kind;
use super::project::BattleProject;
use crate::compilers::battle::chart::exponent_of;
use crate::compilers::ruleset::contract::Q8_ONE;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The structure's key of the chart.
pub const CHART_KEY: &str = "chart";

/// The chart's key of its cells: the tier of each defending type, by attacking type.
pub(super) const MATCHUPS_KEY: &str = "matchups";

/// The kind of a tier that scales damage; the others decide the outcome.
pub(super) const SCALE: &str = "scale";

/// The kind of a tier without effect.
pub(super) const ZERO: &str = "zero";

/// The kind of a tier that knocks out.
pub(super) const KNOCKOUT: &str = "ko";

/// How a tier looks in the chart, besides its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TierEffect {
   /// It changes nothing, or its factor is broken.
   Neutral,
   /// Damage grows by some steps; a factor that is no power of two counts as one.
   Above(usize),
   /// Damage shrinks by some steps.
   Below(usize),
   /// No effect.
   Zero,
   /// It knocks out.
   Knockout,
}

/// A tier as the chart shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierLook {
   /// Its name.
   pub name: String,
   /// The color the game's author chose for it.
   pub shade: Option<String>,
   /// What it does.
   pub effect: TierEffect,
}

fn effect_of(tier: &Json) -> TierEffect {
   match (tier_kind(tier), tier.integer("q8")) {
      (ZERO, _) => TierEffect::Zero,
      (KNOCKOUT, _) => TierEffect::Knockout,
      (SCALE, Some(q8)) if q8 != Q8_ONE => {
         let steps = exponent_of(q8).map_or(1, |exponent| exponent.unsigned_abs() as usize);

         if q8 > Q8_ONE {
            TierEffect::Above(steps)
         } else {
            TierEffect::Below(steps)
         }
      }
      _ => TierEffect::Neutral,
   }
}

/// What a tier does: scale damage, or decide the outcome in a way it names.
pub fn tier_kind(tier: &Json) -> &str {
   tier.text("decisive").unwrap_or(SCALE)
}

impl BattleProject {
   /// The chart's tiers, broken ones without an object left out.
   pub(super) fn listed_tiers(&self) -> Vec<Json> {
      let chart = self.value(CHART_KEY);
      let tiers = chart.as_ref().map_or(&[][..], |chart| chart.entries("tiers"));
      tiers
         .iter()
         .filter(|tier| tier.as_object().is_some())
         .cloned()
         .collect()
   }

   /// The names of the chart's tiers.
   pub fn tier_names(&self) -> Vec<String> {
      let tiers = self.listed_tiers();
      tiers
         .iter()
         .filter_map(|tier| tier.text("name").map(str::to_string))
         .collect()
   }

   /// How each tier with a name looks.
   pub fn tier_looks(&self) -> Vec<TierLook> {
      let look = |tier: &Json| {
         let shade = tier.get("editor").and_then(|editor| editor.text("shade"));
         Some(TierLook {
            name: tier.text("name")?.to_string(),
            shade: shade.map(str::to_string),
            effect: effect_of(tier),
         })
      };
      self.listed_tiers().iter().filter_map(look).collect()
   }

   /// The tier some steps after a cell's, around the end.
   pub fn next_tier(&self, attacker: &str, defender: &str, distance: isize) -> Outcome<String> {
      let names = self.tier_names();
      let present = self.matchup(attacker, defender);
      let Some(first) = names.first() else {
         refuse!("the chart has no tiers");
      };
      let place = names
         .iter()
         .position(|name| Some(name.as_str()) == present.as_text());
      let next = place.map(|place| (place as isize + distance).rem_euclid(names.len() as isize));
      Ok(next.map_or(first, |next| &names[next as usize]).clone())
   }

   /// The tier of cells the chart leaves out: the one it names, else the one that changes nothing.
   pub fn default_tier(&self) -> Option<String> {
      let chart = self.value(CHART_KEY);

      if let Some(name) = chart.as_ref().and_then(|chart| chart.text("default")) {
         return Some(name.to_string());
      }

      let tiers = self.listed_tiers();
      let neutral = tiers
         .iter()
         .find(|tier| tier_kind(tier) == SCALE && tier.integer("q8") == Some(Q8_ONE))?;
      neutral.text("name").map(str::to_string)
   }

   /// The tier a value means: its name, or the factor of exactly one tier.
   pub fn tier_of(&self, value: &Json) -> Option<String> {
      if let Some(name) = value.as_text() {
         return self.tier_names().into_iter().find(|own| own == name);
      }

      let factor = match value {
         Json::Integer(number) => *number as f64,
         Json::Decimal(number) => *number,
         _ => return None,
      };
      let fits = |tier: &&Json| {
         if factor == 0.0 {
            return tier_kind(tier) == ZERO;
         }

         let q8 = match tier.get("q8") {
            Some(Json::Integer(q8)) => *q8 as f64,
            Some(Json::Decimal(q8)) => *q8,
            _ => return false,
         };
         tier_kind(tier) == SCALE && q8 == factor * Q8_ONE as f64
      };
      let tiers = self.listed_tiers();
      let found: Vec<&Json> = tiers.iter().filter(fits).collect();

      match found[..] {
         [tier] => tier.text("name").map(str::to_string),
         _ => None,
      }
   }

   /// The tier of a cell: a name, or what the chart holds when it is none.
   pub fn matchup(&self, attacker: &str, defender: &str) -> Json {
      let chart = self.value(CHART_KEY);
      let cell = chart
         .as_ref()
         .and_then(|chart| chart.get(MATCHUPS_KEY)?.get(attacker)?.get(defender))
         .cloned();
      drop(chart);

      match cell {
         Some(cell) => self.tier_of(&cell).map_or(cell, Json::from),
         None => self.default_tier().into(),
      }
   }

   /// Sets a cell to a tier or a factor. The default tier takes the cell out of the file.
   pub fn set_matchup(&self, attacker: &str, defender: &str, value: &Json) -> Outcome<()> {
      for name in [attacker, defender] {
         if !self.has_entry(Kind::Types, name) {
            refuse!("no type {}", repr_text(name));
         }
      }

      let tier = self.tier_of(value).ok_or_else(|| {
         StudioError::new(format!(
            "a tier ({}) or the multiplier of exactly one tier, got {}",
            self.tier_names().join(", "),
            repr(value)
         ))
      })?;
      let is_default = self.default_tier().as_deref() == Some(tier.as_str());
      self.amend(CHART_KEY, |data| {
         let rows = data.object_or_new(CHART_KEY).object_or_new(MATCHUPS_KEY);
         let row = rows.object_or_new(attacker);

         if !is_default {
            row.set(defender, tier);
            return;
         }

         row.remove(defender);

         if row.as_object().is_some_and(|row| row.is_empty()) {
            rows.remove(attacker);
         }
      });
      Ok(())
   }
}

/// Moves a key to the end under another name.
fn move_key(row: &mut Json, old: &str, new: &str) {
   if let Some(value) = row.remove(old) {
      row.set(new, value);
   }
}

/// The rows of a chart.
fn rows_of(structure: &mut Json) -> Option<&mut Json> {
   let rows = structure.get_mut(CHART_KEY)?.get_mut(MATCHUPS_KEY)?;
   rows.as_object().is_some().then_some(rows)
}

/// Whether the chart names a type; with a new name, it is renamed there.
pub(super) fn follow_type(structure: &mut Json, old: &str, new: Option<&str>) -> bool {
   let Some(rows) = rows_of(structure) else {
      return false;
   };
   let mut is_found = rows.has(old);

   if let Some(new) = new {
      move_key(rows, old, new);
   }

   for (_, row) in rows.as_object_mut().into_iter().flatten() {
      is_found |= row.has(old);

      if let Some(new) = new {
         move_key(row, old, new);
      }
   }

   is_found
}

/// Takes a type's row and column out of the chart.
pub(super) fn drop_type(structure: &mut Json, name: &str) {
   let Some(rows) = rows_of(structure) else {
      return;
   };
   rows.remove(name);

   if let Some(rows) = rows.as_object_mut() {
      rows.values_mut().for_each(|row| {
         row.remove(name);
      });
      rows.retain(|_, row| row.as_object().is_none_or(|row| !row.is_empty()));
   }
}

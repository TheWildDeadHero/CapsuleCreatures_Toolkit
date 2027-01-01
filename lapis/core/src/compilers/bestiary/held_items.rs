//! The items an entry's species may hold when nobody owns it, from the battle.

use std::collections::HashMap;

use super::super::battle::unowned_items::{ROLL_KEY, Share, unowned_item_table};
use super::super::fraction::Fraction;
use super::super::manifests::asset_key;
use super::outline::Entry;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// Most records in all.
const MAX_RECORDS: usize = 0xFFFF;

/// The denominator of a percentage.
const PERCENT: i128 = 100;

/// A percentage's shown decimals as a denominator; what needs more is shown as a fraction.
const DECIMALS: i128 = 100;

/// An item a species may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldItem {
   /// The item's number among the battle's, from 0.
   pub item: usize,
   /// Its share of the draw.
   pub share: i64,
   /// Its chance.
   pub chance: Share,
}

/// The held items of a bestiary.
#[derive(Clone, Debug)]
pub struct HeldItems {
   /// The outcomes of the draw.
   pub outcomes: i64,
   /// The names of the battle's items.
   pub items: Vec<String>,
   /// The items by entry.
   pub entries: Vec<Vec<HeldItem>>,
}

/// Reads what the entries' species hold. The battle is its two manifests as one.
pub fn compile(
   battle: &Json,
   battle_file: &str,
   entries: &[Entry],
   name: &str,
   file: &str,
) -> Outcome<HeldItems> {
   let table = unowned_item_table(battle, battle.get(ROLL_KEY), battle_file, "structure")
      .map_err(|e| StudioError::new(format!("{file}: {}: {}", repr_text(name), e.message())))?;
   let Some(table) = table else {
      let items = battle.entries("items").iter();
      let named = items.filter(|item| item.as_object().is_some());
      return Ok(HeldItems {
         outcomes: 1,
         items: named
            .map(|item| item.text("name").unwrap_or_default().to_string())
            .collect(),
         entries: vec![Vec::new(); entries.len()],
      });
   };
   let mut by_key = HashMap::new();

   for (species, rows) in &table.by_species {
      by_key.insert(asset_key("species", species, "species")?, rows);
   }

   let mut held = Vec::new();

   for entry in entries {
      let rows = match &entry.species {
         Some(species) => by_key.get(&asset_key("species", species, "entry species")?),
         None => None,
      };
      let rows = rows.into_iter().flat_map(|rows| rows.iter());
      let rows = rows.map(|(item, share, chance)| HeldItem {
         item: *item as usize - 1,
         share: *share,
         chance: *chance,
      });
      held.push(rows.collect::<Vec<_>>());
   }

   let count: usize = held.iter().map(Vec::len).sum();

   if count > MAX_RECORDS {
      refuse!("{file}: {count} held item records; at most {MAX_RECORDS}");
   }

   Ok(HeldItems {
      outcomes: table.outcomes,
      items: table.items,
      entries: held,
   })
}

/// A chance as a percentage when two decimals show it, else as a fraction.
pub fn chance_text(chance: Share) -> String {
   let (over, under) = (i128::from(chance.0), i128::from(chance.1));
   let percent = Fraction::new(over * PERCENT, under);

   if DECIMALS % percent.under == 0 {
      return format!("{}%", percent.over as f64 / percent.under as f64);
   }

   format!("{over}/{under}")
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn shows_chances() {
      assert_eq!(chance_text((1, 2)), "50%");
      assert_eq!(chance_text((1, 8)), "12.5%");
      assert_eq!(chance_text((1, 3)), "1/3");
      assert_eq!(chance_text((1, 1)), "100%");
   }
}

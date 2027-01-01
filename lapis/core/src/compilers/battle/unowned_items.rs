//! The items creatures without an owner can hold.

use indexmap::IndexMap;

use super::common::{U16_MAX, check_keys, integer, is_true, name_of, odds, part, plain, position};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Most items of a species.
pub const MAX_UNOWNED_ITEMS: usize = 4;

/// The species' key.
pub const UNOWNED_ITEMS_KEY: &str = "unowned_items";

/// The structure's key for how the item is drawn.
pub const ROLL_KEY: &str = "unowned_item_roll";

/// Where the outcomes without an item stand.
pub const EMPTY_PLACES: [&str; 2] = ["last", "first"];

/// Most outcomes of a draw.
pub const MAX_OUTCOMES: i64 = U16_MAX;

/// A share of 1, in lowest terms.
pub type Share = (i64, i64);

/// The items of a species: each one's number and chance.
pub type SpeciesItems = Vec<(i64, Share)>;

/// The items species can hold, and how they are drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct UnownedItems {
   /// The outcomes of a draw.
   pub outcomes: i64,
   /// Whether the outcomes without an item come first.
   pub is_empty_first: bool,
   /// The names of the battle's items.
   pub items: Vec<String>,
   /// The items by species: number, outcomes and chance.
   pub by_species: IndexMap<String, Vec<(i64, i64, Share)>>,
}

fn divisor(a: i64, b: i64) -> i64 {
   if b == 0 { a } else { divisor(b, a % b) }
}

fn species_items(species: &Json, items: &[String], at: &str) -> Outcome<SpeciesItems> {
   let at = format!("{at} ({}).{UNOWNED_ITEMS_KEY}", plain(species.get("name")));
   let entries = part(species, UNOWNED_ITEMS_KEY).as_array();
   let Some(entries) = entries.filter(|entries| entries.len() <= MAX_UNOWNED_ITEMS) else {
      refuse!("{at}: a list of up to {MAX_UNOWNED_ITEMS} {{\"item\", \"chance\"}} entries");
   };
   let mut rows = SpeciesItems::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}[{index}]");
      check_keys(entry, &["item", "chance"], &place)?;
      let name = part(entry, "item");
      let Some(item) = position(items, Some(name)) else {
         refuse!("{place}.item: an item of the manifest, got {}", repr(name));
      };
      let item = item as i64 + 1;

      if rows.iter().any(|(own, _)| *own == item) {
         refuse!(
            "{place}.item: {} is listed twice (give it once, with the chances added)",
            repr(name)
         );
      }

      let (share, of) = odds(part(entry, "chance"), &format!("{place}.chance"))?;

      if share == 0 {
         refuse!("{place}.chance: above 0 (leave the item out instead)");
      }

      let common = divisor(share, of);
      rows.push((item, (share / common, of / common)));
   }

   let sum = rows
      .iter()
      .fold((0i128, 1i128), |(above, below), (_, (share, of))| {
         let (share, of) = (i128::from(*share), i128::from(*of));
         (above * of + share * below, below * of)
      });

   if sum.0 > sum.1 {
      refuse!("{at}: the chances add up to more than 1");
   }

   Ok(rows)
}

fn read_roll(source: Option<&Json>, chances: &[Share], at: &str) -> Outcome<(i64, bool)> {
   let at = format!("{at}: {ROLL_KEY}");
   let empty = Json::Object(Default::default());
   let source = source.filter(|source| !source.is_null()).unwrap_or(&empty);
   check_keys(source, &["out_of", "empty"], &at)?;
   let place = match source.get("empty") {
      None => Some(0),
      given => position(&EMPTY_PLACES, given),
   };
   let Some(place) = place else {
      refuse!(
         "{at}.empty: one of {}, got {}",
         EMPTY_PLACES.join(", "),
         repr(part(source, "empty"))
      );
   };
   let is_empty_first = place == 1;

   if let Some(given) = source.given("out_of") {
      let Ok(outcomes) = integer(given, 1, MAX_OUTCOMES, "") else {
         refuse!("{at}.out_of: an integer 1-{MAX_OUTCOMES}, got {}", repr(given));
      };

      if let Some((share, of)) = chances.iter().find(|(share, of)| share * outcomes % of != 0) {
         let shown = if *of == 1 {
            share.to_string()
         } else {
            format!("{share}/{of}")
         };
         refuse!("{at}.out_of: a chance of {shown} is not a whole share of {outcomes}");
      }

      return Ok((outcomes, is_empty_first));
   }

   let shown = common_multiple(chances.iter().map(|(_, of)| *of));

   match shown.parse().ok().filter(|outcomes| *outcomes <= MAX_OUTCOMES) {
      Some(outcomes) => Ok((outcomes, is_empty_first)),
      None => refuse!(
         "{at}: the chances need a draw of {shown} outcomes (above {MAX_OUTCOMES}); give \"out_of\" with a value every \
          chance divides"
      ),
   }
}

/// The least common multiple of some numbers, in digits: it can be longer than any number type.
fn common_multiple(numbers: impl Iterator<Item = i64>) -> String {
   let mut powers: IndexMap<i64, u32> = IndexMap::new();

   for mut number in numbers {
      let mut factor = 2;

      while number > 1 {
         if factor * factor > number {
            factor = number;
         }

         let mut power = 0;

         while number % factor == 0 {
            number /= factor;
            power += 1;
         }

         if power > 0 {
            let most = powers.entry(factor).or_default();
            *most = power.max(*most);
         }

         factor += 1;
      }
   }

   // The lowest digits come first.
   let mut digits = vec![1];

   for (factor, power) in powers {
      for _ in 0..power {
         let mut carry = 0;

         for digit in &mut digits {
            carry += *digit * factor;
            *digit = carry % 10;
            carry /= 10;
         }

         while carry > 0 {
            digits.push(carry % 10);
            carry /= 10;
         }
      }
   }

   digits.iter().rev().map(i64::to_string).collect()
}

/// The unowned items of a battle's species, drawn as the structure's `roll` says; nothing when none has any.
pub fn unowned_item_table(
   battle: &Json,
   roll: Option<&Json>,
   at: &str,
   structure_at: &str,
) -> Outcome<Option<UnownedItems>> {
   let items: Vec<String> = battle
      .entries("items")
      .iter()
      .map(|item| name_of(item).to_string())
      .collect();
   let mut lists: IndexMap<String, SpeciesItems> = IndexMap::new();

   for (index, species) in battle.entries("species").iter().enumerate() {
      if species.given(UNOWNED_ITEMS_KEY).is_none() {
         continue;
      }

      let rows = species_items(species, &items, &format!("{at}: species[{index}]"))?;

      if !rows.is_empty() {
         lists.insert(name_of(species).to_string(), rows);
      }
   }

   let chances: Vec<Share> = lists.values().flatten().map(|(_, chance)| *chance).collect();
   let (outcomes, is_empty_first) = read_roll(roll, &chances, structure_at)?;

   if lists.is_empty() {
      return Ok(None);
   }

   let by_species = lists.into_iter().map(|(name, rows)| {
      let rows = rows
         .into_iter()
         .map(|(item, chance)| (item, chance.0 * outcomes / chance.1, chance));
      (name, rows.collect())
   });
   Ok(Some(UnownedItems {
      outcomes,
      is_empty_first,
      items,
      by_species: by_species.collect(),
   }))
}

/// Compiles the unowned items; `null` when no species has any.
pub fn compile_unowned_items(
   battle: &Json,
   species: &[Json],
   item_fields: &[Json],
   at: &str,
   structure_at: &str,
) -> Outcome<Json> {
   let Some(table) = unowned_item_table(battle, battle.get(ROLL_KEY), at, structure_at)? else {
      return Ok(Json::Null);
   };

   for (name, rows) in &table.by_species {
      let held = rows
         .iter()
         .find(|(item, _, _)| !is_true(&item_fields[*item as usize], "holdable"));

      if let Some((item, _, _)) = held {
         refuse!(
            "{at}: species {} {UNOWNED_ITEMS_KEY}: {} is not holdable",
            repr_text(name),
            repr_text(&table.items[*item as usize - 1])
         );
      }
   }

   let rows = species.iter().map(|own| {
      let rows = table.by_species.get(name_of(own)).into_iter().flatten();
      Json::array(rows.map(|(item, outcomes, _)| Json::array([*item, *outcomes])))
   });
   Ok(Json::object([
      ("out_of", table.outcomes.into()),
      ("empty_first", table.is_empty_first.into()),
      ("species", Json::array(rows)),
   ]))
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn multiplies_beyond_number_types() {
      assert_eq!(common_multiple([].into_iter()), "1");
      assert_eq!(common_multiple([4, 6, 10].into_iter()), "60");
      let primes = [
         65_521, 65_519, 65_497, 65_479, 65_449, 65_447, 65_437, 65_423, 65_419,
      ];
      assert_eq!(common_multiple(primes.into_iter()).len(), 44);
   }
}

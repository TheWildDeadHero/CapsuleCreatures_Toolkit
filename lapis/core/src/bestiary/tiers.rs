//! The habitat's spawn-rarity tiers: names for shares of an encounter table, the most common first.

use super::reading::ItemKind;
use super::{Bestiary, HABITAT_KIND, already, clean, insertion, listed};
use crate::error::Outcome;
use crate::json::{self, Json, plain, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The habitat function's key of its tiers.
const TIERS_KEY: &str = "tiers";

/// A tier's key of its least share.
pub(super) const LEAST_KEY: &str = "min";

/// A tier's least share typed as "20%", "1/5", "0.2" or "0".
pub fn parse_share(text: &str) -> Outcome<Json> {
   let text = stripped(text);

   if text.is_empty() {
      refuse!("a tier needs a min: the least share of a table, e.g. 20%, 1/5, 0.2 or 0");
   }

   Ok(match json::parse(text) {
      Ok(number @ (Json::Integer(_) | Json::BigInteger(_) | Json::Decimal(_))) => number,
      _ => text.into(),
   })
}

/// A tier's least share as it is typed.
pub fn format_share(share: Option<&Json>) -> String {
   match share {
      Some(Json::Text(text)) => text.clone(),
      share => json::format_ascii(share.unwrap_or(&Json::Null)),
   }
}

fn tier_names(tiers: &[Json]) -> Vec<String> {
   tiers
      .iter()
      .map(|tier| tier.get("name").map_or("None".to_string(), plain))
      .collect()
}

impl Bestiary {
   /// The habitat's tiers.
   pub fn tiers(&self) -> Vec<Json> {
      let function = self.function(HABITAT_KIND).unwrap_or_default();
      function.entries(TIERS_KEY).to_vec()
   }

   /// The names of the habitat's tiers.
   pub fn tier_names(&self) -> Vec<String> {
      tier_names(&self.tiers())
   }

   fn tier_place(&self, name: &str) -> Outcome<usize> {
      let names = self.tier_names();

      match names.iter().position(|own| own == name) {
         Some(at) => Ok(at),
         None => refuse!("no tier {} (tiers: {})", repr_text(name), listed(&names)),
      }
   }

   /// Changes the tiers. An empty list goes.
   fn change_tiers<T>(&self, label: &str, change: impl FnOnce(&mut Vec<Json>) -> T) -> Outcome<T> {
      let habitat = self.needed_habitat()?;
      self.change(label, |data| {
         let function = ItemKind::Function.item(data, &habitat)?;
         let changed = change(function.list_or_new(TIERS_KEY));

         if function.entries(TIERS_KEY).is_empty() {
            function.remove(TIERS_KEY);
         }

         Ok(changed)
      })
   }

   /// Adds a tier. Its least share must be below the one before.
   pub fn add_tier(&self, name: &str, least: Json, at: Option<i64>) -> Outcome<()> {
      self.needed_habitat()?;
      let name = clean(name, "tier")?;

      if self.tier_names().contains(&name) {
         return already("a tier", &name);
      }

      let tier = Json::object([("name", name.as_str().into()), (LEAST_KEY, least)]);
      self.change_tiers(&format!("Add tier {name}"), |tiers| {
         tiers.insert(insertion(tiers.len(), at), tier);
      })
   }

   /// Removes a tier.
   pub fn remove_tier(&self, name: &str) -> Outcome<()> {
      self.needed_habitat()?;
      let at = self.tier_place(name)?;
      self.change_tiers(&format!("Remove tier {name}"), |tiers| {
         tiers.remove(at);
      })
   }

   /// Renames a tier or changes its least share.
   pub fn set_tier(&self, name: &str, new: Option<&str>, least: Option<Json>) -> Outcome<()> {
      self.needed_habitat()?;
      let at = self.tier_place(name)?;
      let new = new.map(|new| clean(new, "tier")).transpose()?;

      if let Some(new) = new.as_deref().filter(|new| *new != name)
         && self.tier_names().iter().any(|own| own == new)
      {
         return already("a tier", new);
      }

      self.change_tiers(&format!("Tier {name}"), |tiers| {
         if let Some(new) = new {
            tiers[at].set("name", new);
         }

         if let Some(least) = least {
            tiers[at].set(LEAST_KEY, least);
         }
      })
   }

   /// Moves a tier up (more common) or down. Gives its place.
   pub fn move_tier(&self, name: &str, by: i64) -> Outcome<usize> {
      self.needed_habitat()?;
      let at = self.tier_place(name)?;
      let last = self.tiers().len() - 1;
      let to = usize::try_from(at as i64 + by).unwrap_or(0).min(last);

      if to != at {
         self.change_tiers(&format!("Move tier {name}"), |tiers| {
            let tier = tiers.remove(at);
            tiers.insert(to, tier);
         })?;
      }

      Ok(to)
   }

   /// Takes every tier away. Gives how many there were.
   pub fn clear_tiers(&self) -> Outcome<usize> {
      self.needed_habitat()?;
      let count = self.tiers().len();

      if count > 0 {
         self.change_tiers("Clear tiers", Vec::clear)?;
      }

      Ok(count)
   }
}

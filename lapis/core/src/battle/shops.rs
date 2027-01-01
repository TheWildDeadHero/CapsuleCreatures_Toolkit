//! The game's shops and what they sell.

use super::entries::no_entry;
use super::kinds::Kind;
use super::project::BattleProject;
use super::structure::{listed, place_in};
use crate::error::Outcome;
use crate::json::{self, Json, repr_text};
use crate::refuse;

/// The battle's key of its shops.
const SHOPS_KEY: &str = "shops";

/// A shop's key of what it sells.
const ITEMS_KEY: &str = "items";

/// A shop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shop {
   /// Its name.
   pub name: String,
   /// The items it sells, in order.
   pub items: Vec<String>,
}

fn shop_of(entry: &Json) -> Option<Shop> {
   entry.as_object()?;
   Some(Shop {
      name: entry.get("name").map_or("None".to_string(), json::plain),
      items: entry.entries(ITEMS_KEY).iter().map(json::plain).collect(),
   })
}

impl BattleProject {
   /// The shops.
   pub fn shops(&self) -> Vec<Shop> {
      self.list(SHOPS_KEY).iter().filter_map(shop_of).collect()
   }

   /// The names of the shops.
   pub fn shop_names(&self) -> Vec<String> {
      self.shops().into_iter().map(|shop| shop.name).collect()
   }

   fn check_shop(&self, name: &str) -> Outcome<Shop> {
      match self.shops().into_iter().find(|shop| shop.name == name) {
         Some(shop) => Ok(shop),
         None => refuse!(
            "no shop {} (shops: {})",
            repr_text(name),
            listed(&self.shop_names())
         ),
      }
   }

   /// The name a shop gets.
   fn checked_shop_name(&self, name: &str, now: Option<&str>) -> Outcome<String> {
      let name = name.trim();

      if name.is_empty() {
         refuse!("a shop needs a name");
      }

      if now != Some(name) && self.shop_names().iter().any(|own| own == name) {
         refuse!("there is already a shop {}", repr_text(name));
      }

      Ok(name.to_string())
   }

   fn change_shops(&self, change: impl FnOnce(&mut Vec<Json>)) -> Outcome<()> {
      self.guarded(|| {
         self.amend(SHOPS_KEY, |battle| change(battle.list_or_new(SHOPS_KEY)));
         Ok(())
      })
   }

   fn change_shop(&self, name: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.change_shops(|shops| {
         if let Some(shop) = shops.iter_mut().find(|shop| shop.text("name") == Some(name)) {
            change(shop);
         }
      })
   }

   /// Adds a shop that sells nothing yet.
   pub fn add_shop(&self, name: &str) -> Outcome<()> {
      let name = self.checked_shop_name(name, None)?;
      let shop = Json::object([("name", name.into()), (ITEMS_KEY, Json::Array(Vec::new()))]);
      self.change_shops(|shops| shops.push(shop))
   }

   /// Removes a shop.
   pub fn remove_shop(&self, name: &str) -> Outcome<()> {
      self.check_shop(name)?;
      self.change_shops(|shops| {
         if let Some(index) = shops.iter().position(|shop| shop.text("name") == Some(name)) {
            shops.remove(index);
         }
      })
   }

   /// Renames a shop.
   pub fn rename_shop(&self, old: &str, new: &str) -> Outcome<()> {
      self.check_shop(old)?;
      let new = self.checked_shop_name(new, Some(old))?;
      self.change_shop(old, |shop| {
         shop.set("name", new);
      })
   }

   /// Puts an item on a shop's list, at a place or at the end.
   pub fn add_shop_item(&self, shop: &str, item: &str, index: Option<i64>) -> Outcome<()> {
      self.check_shop(shop)?;

      if !self.has_entry(Kind::Items, item) {
         return Err(no_entry(Kind::Items, item));
      }

      self.change_shop(shop, |shop| {
         let items = shop.list_or_new(ITEMS_KEY);
         items.insert(place_in(items.len(), index), item.into());
      })
   }

   /// Takes an item off a shop's list.
   pub fn remove_shop_item(&self, shop: &str, item: &str) -> Outcome<()> {
      if !self.check_shop(shop)?.items.iter().any(|own| own == item) {
         refuse!("shop {} does not sell {}", repr_text(shop), repr_text(item));
      }

      self.change_shop(shop, |shop| {
         let items = shop.list_or_new(ITEMS_KEY);

         if let Some(index) = items.iter().position(|own| own.as_text() == Some(item)) {
            items.remove(index);
         }
      })
   }
}

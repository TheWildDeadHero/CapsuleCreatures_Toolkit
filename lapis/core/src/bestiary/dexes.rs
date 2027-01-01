//! Changes of the dexes.

use super::create::default_dex;
use super::reading::ItemKind;
use super::{ALL_ENTRIES, Bestiary, already, clean, insertion, moved};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// The value of a dex's entries: every one when none are listed.
fn entries_value(entries: Option<&[String]>) -> Json {
   entries.map_or_else(
      || ALL_ENTRIES.into(),
      |keys| Json::array(keys.iter().map(String::as_str)),
   )
}

impl Bestiary {
   /// Adds a dex of some entries in their order; of every one when none are listed.
   pub fn add_dex(&self, name: &str, entries: Option<&[String]>) -> Outcome<()> {
      let name = clean(name, "dex")?;
      self.change(&format!("Add dex {name}"), |data| {
         // The dex a bestiary has when it lists none stays.
         if !data.has("dexes") {
            data.set("dexes", Json::array([default_dex()]));
         }

         if ItemKind::Dex.place(data, &name).is_some() {
            return already("a dex", &name);
         }

         data.list_or_new("dexes").push(Json::object([
            ("name", name.as_str().into()),
            ("entries", entries_value(entries)),
         ]));
         Ok(())
      })
   }

   /// Removes a dex.
   pub fn remove_dex(&self, name: &str) -> Outcome<()> {
      self.item(ItemKind::Dex, name)?;
      self.change(&format!("Remove dex {name}"), |data| {
         data
            .list_or_new("dexes")
            .retain(|dex| dex.text("name") != Some(name));
         Ok(())
      })
   }

   /// Renames a dex.
   pub fn rename_dex(&self, old: &str, new: &str) -> Outcome<()> {
      let new = clean(new, "dex")?;
      self.item(ItemKind::Dex, old)?;

      if new != old && self.has(ItemKind::Dex, &new) {
         return already("a dex", &new);
      }

      self.change(&format!("Rename dex {old}"), |data| {
         ItemKind::Dex.item(data, old)?.set("name", new.as_str());
         Ok(())
      })
   }

   /// Moves a dex up or down. Gives its place.
   pub fn move_dex(&self, name: &str, by: i64) -> Outcome<usize> {
      self.move_item(ItemKind::Dex, name, by)
   }

   /// Sets the entries a dex numbers, in their order; every one when none are listed.
   pub fn set_dex(&self, name: &str, entries: Option<&[String]>) -> Outcome<()> {
      self.item(ItemKind::Dex, name)?;
      self.change(&format!("Dex {name}"), |data| {
         ItemKind::Dex
            .item(data, name)?
            .set("entries", entries_value(entries));
         Ok(())
      })
   }

   /// Adds an entry to a dex's list. A dex of every entry gets a list of its own.
   pub fn dex_add_entry(&self, name: &str, key: &str, at: Option<i64>) -> Outcome<()> {
      self.item(ItemKind::Entry, key)?;
      let mut keys = self.dex_entries(name)?;
      let is_listed = keys.iter().any(|own| own == key);

      if is_listed && !Self::is_of_all(&self.item(ItemKind::Dex, name)?) {
         refuse!("dex {name} numbers {key} already");
      }

      keys.retain(|own| own != key);
      keys.insert(insertion(keys.len(), at), key.to_string());
      self.set_dex(name, Some(&keys))
   }

   /// Takes an entry out of a dex.
   pub fn dex_remove_entry(&self, name: &str, key: &str) -> Outcome<()> {
      let mut keys = self.dex_entries(name)?;
      let count = keys.len();
      keys.retain(|own| own != key);

      if keys.len() == count {
         refuse!("dex {name} does not number {key}");
      }

      self.set_dex(name, Some(&keys))
   }

   /// Moves an entry up or down in a dex's order. Gives its place.
   pub fn dex_move_entry(&self, name: &str, key: &str, by: i64) -> Outcome<usize> {
      let mut keys = self.dex_entries(name)?;
      let Some(at) = keys.iter().position(|own| own == key) else {
         refuse!("dex {name} does not number {key}");
      };
      let to = moved(at, by, keys.len());

      if to != at {
         keys.swap(at, to);
         self.set_dex(name, Some(&keys))?;
      }

      Ok(to)
   }
}

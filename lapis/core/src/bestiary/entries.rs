//! Changes of the entries.

use super::reading::ItemKind;
use super::research::tasks_mut;
use super::{Bestiary, already, clean, drop_from, insertion, moved, rename_in, rename_key};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The key of an entry that no name gives one.
const NEW_ENTRY: &str = "entry";

/// The first number a repeated key ends with, and the first that is too many.
const KEY_NUMBERS: std::ops::Range<u32> = 2..0xFFFF;

/// Changes of an entry.
#[derive(Clone, Debug, Default)]
pub struct EntryChange {
   /// Its new key.
   pub key: Option<String>,
   /// Its new species.
   pub species: Option<String>,
   /// Whether it has no species any more.
   pub clears_species: bool,
}

/// An entry's key made of a species' name: lower case with "_" for other characters, and a number when it is taken.
pub fn key_for(species: &str, taken: &[String]) -> Outcome<String> {
   let lower = species.to_lowercase();
   let words = lower.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit());
   let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
   let mut key = words.join("_");

   if key.is_empty() {
      key = NEW_ENTRY.to_string();
   } else if key.starts_with(|c: char| c.is_ascii_digit()) {
      key = format!("{NEW_ENTRY}_{key}");
   }

   let numbered = KEY_NUMBERS.map(|number| format!("{key}_{number}"));
   let free = std::iter::once(key.clone())
      .chain(numbered)
      .find(|key| !taken.contains(key));

   match free {
      Some(free) => Ok(free),
      None => refuse!("no free key for {}", repr_text(species)),
   }
}

/// A new entry.
pub(super) fn new_entry(key: &str, species: Option<&str>) -> Json {
   let mut entry = Json::object([("key", key.into())]);

   if let Some(species) = species.filter(|species| !species.is_empty()) {
      entry.set("species", species);
   }

   entry
}

/// The lists of the manifest that name entries.
fn for_each_entry_list(data: &mut Json, mut change: impl FnMut(Option<&mut Vec<Json>>)) {
   for dex in data.list_mut("dexes").into_iter().flatten() {
      change(dex.list_mut("entries"));
   }

   for task in tasks_mut(data) {
      change(task.list_mut("entries"));
   }
}

impl Bestiary {
   /// Adds an entry. A dex of every entry numbers it at once. Gives its place.
   pub fn add_entry(&self, key: &str, species: Option<&str>, at: Option<i64>) -> Outcome<usize> {
      let key = clean(key, "entry")?;

      if self.has(ItemKind::Entry, &key) {
         return already("an entry", &key);
      }

      self.change(&format!("Add entry {key}"), |data| {
         let entries = data.list_or_new("entries");
         let at = insertion(entries.len(), at);
         entries.insert(at, new_entry(&key, species));
         Ok(at)
      })
   }

   /// Removes an entry with its values and its places in the dexes and research tasks.
   pub fn remove_entry(&self, key: &str) -> Outcome<()> {
      self.item(ItemKind::Entry, key)?;
      self.change(&format!("Remove entry {key}"), |data| {
         data
            .list_or_new("entries")
            .retain(|entry| entry.text("key") != Some(key));
         for_each_entry_list(data, |list| drop_from(list, key));
         data.object_or_new("values").remove(key);
         Ok(())
      })
   }

   /// Moves an entry up or down. Gives its place.
   pub fn move_entry(&self, key: &str, by: i64) -> Outcome<usize> {
      self.move_item(ItemKind::Entry, key, by)
   }

   /// Moves an item of a list up or down. Gives its place.
   pub fn move_item(&self, kind: ItemKind, name: &str, by: i64) -> Outcome<usize> {
      self.item(kind, name)?;
      let (at, count) = {
         let data = self.document().data();
         let at = kind.place(&data, name).unwrap_or(0);
         (at, data.entries(kind.list()).len())
      };
      let to = moved(at, by, count);
      let what = match kind {
         ItemKind::Entry => "entry",
         ItemKind::Dex => "dex",
         ItemKind::Parameter => "parameter",
         ItemKind::Area => "area",
         ItemKind::Function => "function",
      };

      if to != at {
         self.change(&format!("Move {what} {name}"), |data| {
            data.list_or_new(kind.list()).swap(at, to);
            Ok(())
         })?;
      }

      Ok(to)
   }

   /// Renames an entry, which its dexes, values and tasks follow, or sets its species.
   pub fn set_entry(&self, key: &str, change: &EntryChange) -> Outcome<()> {
      self.item(ItemKind::Entry, key)?;
      let new = match &change.key {
         Some(new) => {
            let new = clean(new, "entry")?;

            if new != key && self.has(ItemKind::Entry, &new) {
               return already("an entry", &new);
            }

            Some(new).filter(|new| new != key)
         }
         None => None,
      };
      self.change(&format!("Entry {key}"), |data| {
         let entry = ItemKind::Entry.item(data, key)?;

         if change.clears_species {
            entry.remove("species");
         } else if let Some(species) = &change.species {
            entry.set("species", species.as_str());
         }

         if let Some(new) = &new {
            entry.set("key", new.as_str());
            for_each_entry_list(data, |list| rename_in(list, key, new));
            rename_key(data.object_or_new("values"), key, new);
         }

         Ok(())
      })
   }

   /// Adds an entry for every species of the battle that has none. Gives their keys.
   pub fn fill_entries(&self) -> Outcome<Vec<String>> {
      let used: std::collections::HashSet<String> = self
         .document()
         .data()
         .entries("entries")
         .iter()
         .filter_map(|entry| entry.text("species"))
         .map(str::to_string)
         .collect();
      let mut missing = self.species_names()?;
      missing.retain(|species| !used.contains(species));

      if missing.is_empty() {
         return Ok(Vec::new());
      }

      let mut taken = self.entry_keys();
      let first = taken.len();
      let mut added = Vec::new();

      for species in &missing {
         let key = key_for(species, &taken)?;
         added.push(new_entry(&key, Some(species)));
         taken.push(key);
      }

      self.change("Fill entries from the species", |data| {
         data.list_or_new("entries").extend(added);
         Ok(())
      })?;
      Ok(taken.split_off(first))
   }
}

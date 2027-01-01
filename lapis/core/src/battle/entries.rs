//! The entries of a battle's lists: finding, adding, ordering and changing them.

use std::cell::Ref;

use super::blank::{NEW_BASE_STAT, NEW_RESOURCE_BASE, new_battle, new_entry, new_structure};
use super::kinds::Kind;
use super::project::BattleProject;
use crate::compilers::battle::common::PERCENT;
use crate::compilers::battle::stats::CATEGORY_BY_TYPE_KEY;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// The number of the first copy of a name.
const FIRST_COPY_NUMBER: usize = 2;

/// The keys of the stats a trait changes.
const TRAIT_STAT_KEYS: [&str; 2] = ["up", "down"];

/// The key of a trait's percentages, one per stat it changes.
const TRAIT_PERCENT_KEY: &str = "pct";

/// The structure's key of the resources.
const RESOURCES_KEY: &str = "resources";

/// Whether an entry has a name.
fn is_named(entry: &Json, name: &str) -> bool {
   entry.text("name") == Some(name)
}

/// A name without the spaces around it; an empty one is refused.
fn checked_name(name: &str) -> Outcome<&str> {
   let name = name.trim();

   if name.is_empty() {
      refuse!("names can't be empty");
   }

   Ok(name)
}

/// The first name of a list, as it is written in the manifest.
fn first_name(entries: &[Json]) -> Option<Json> {
   entries
      .first()
      .map(|entry| entry.get("name").cloned().unwrap_or(Json::Null))
}

/// Gives a trait that changes stats its percentages: at first they change nothing.
pub fn with_trait_percents(record: &mut Json) {
   let changes_stats = TRAIT_STAT_KEYS.iter().any(|key| record.has(key));

   if changes_stats && !record.has(TRAIT_PERCENT_KEY) {
      record.set(TRAIT_PERCENT_KEY, Json::array(TRAIT_STAT_KEYS.map(|_| PERCENT)));
   }
}

impl BattleProject {
   /// An entry by its name.
   pub fn entry(&self, kind: Kind, name: &str) -> Outcome<Ref<'_, Json>> {
      Ref::filter_map(self.part_of(kind.key()).data(), |data| {
         data
            .entries(kind.key())
            .iter()
            .find(|entry| is_named(entry, name))
      })
      .map_err(|_| no_entry(kind, name))
   }

   /// Whether a kind has an entry with a name.
   pub fn has_entry(&self, kind: Kind, name: &str) -> bool {
      self.list(kind.key()).iter().any(|entry| is_named(entry, name))
   }

   /// Changes an entry, inside a step of the battle.
   pub fn amend_entry<T>(&self, kind: Kind, name: &str, changes: impl FnOnce(&mut Json) -> T) -> Outcome<T> {
      self.amend(kind.key(), |data| {
         let entries = data.list_mut(kind.key()).into_iter().flatten();
         let mut entries = entries.filter(|entry| is_named(entry, name));
         entries.next().map(changes).ok_or_else(|| no_entry(kind, name))
      })
   }

   /// A name no entry of a kind has: the wanted one, or it with a number.
   pub fn unique_name(&self, kind: Kind, wanted: &str) -> String {
      if !self.has_entry(kind, wanted) {
         return wanted.to_string();
      }

      (FIRST_COPY_NUMBER..)
         .map(|number| format!("{wanted} {number}"))
         .find(|name| !self.has_entry(kind, name))
         .unwrap_or_default()
   }

   /// The fields of moves that hold a resource's uses.
   pub fn move_base_fields(&self) -> Vec<String> {
      let resources = self.list(RESOURCES_KEY);
      let of_moves = resources
         .iter()
         .filter(|resource| resource.text("scope") == Some("move"));
      of_moves
         .filter_map(|resource| resource.text("base").map(str::to_string))
         .collect()
   }

   /// What a new entry of a kind holds in this battle, without its name.
   fn blank_entry(&self, kind: Kind) -> Json {
      let mut entry = new_entry(kind);
      let first_type = first_name(&self.list(Kind::Types.key()))
         .or_else(|| first_name(new_battle().entries(Kind::Types.key())))
         .unwrap_or_default();

      match kind {
         Kind::Moves => {
            entry.set("type", first_type);
            let is_by_type = self
               .value(CATEGORY_BY_TYPE_KEY)
               .is_some_and(|rule| rule.as_object().is_some());

            if is_by_type {
               entry.remove("category");
            } else {
               let category = first_name(&self.list(Kind::Categories.key()))
                  .or_else(|| first_name(new_structure().entries(Kind::Categories.key())));
               entry.set("category", category.unwrap_or_default());
            }

            for field in self.move_base_fields() {
               entry.set(&field, NEW_RESOURCE_BASE);
            }
         }
         Kind::Species => {
            entry.set("types", Json::Array(vec![first_type]));
            let first_growth = |data: &Json| data.get("growth")?.as_object()?.keys().next().cloned();
            let growth = first_growth(&self.structure().data()).or_else(|| first_growth(&new_structure()));
            entry.set("growth", growth);
            entry.set(
               "base",
               Json::array(self.stat_keys().iter().map(|_| NEW_BASE_STAT)),
            );
         }
         Kind::Parties => {
            let parties = self.list(kind.key());
            let first = parties.iter().find(|party| party.as_object().is_some());

            if let Some(profile) = first.and_then(|party| party.text("ai")) {
               entry.set("ai", profile);
            }
         }
         _ => {}
      }

      entry
   }

   /// Adds an entry, new or a copy of another, inside a step of the battle.
   pub fn add_entry(&self, kind: Kind, name: &str, copy_of: Option<&str>) -> Outcome<()> {
      let name = checked_name(name)?;

      if self.has_entry(kind, name) {
         refuse!("there is already a {} {}", kind.singular(), repr_text(name));
      }

      let mut entry = match copy_of {
         Some(source) => self.entry(kind, source)?.clone(),
         None => self.blank_entry(kind),
      };
      entry.set("name", name);
      self.amend(kind.key(), |data| data.list_or_new(kind.key()).push(entry));

      if kind == Kind::Types {
         self.give_type_categories(name)?;
      }

      Ok(())
   }

   /// Adds an entry under a name no other has. Gives the name.
   pub fn add_unique_entry(&self, kind: Kind, wanted: &str, copy_of: Option<&str>) -> Outcome<String> {
      let name = self.unique_name(kind, checked_name(wanted)?);
      self.add_entry(kind, &name, copy_of)?;
      Ok(name)
   }

   /// Moves an entry up or down its list. Tells whether there was room.
   pub fn move_entry(&self, kind: Kind, name: &str, distance: isize) -> Outcome<bool> {
      let entries = self.list(kind.key());
      let Some(from) = entries.iter().position(|entry| is_named(entry, name)) else {
         return Err(no_entry(kind, name));
      };
      let to = from.checked_add_signed(distance).filter(|to| *to < entries.len());
      let first = entries
         .first()
         .and_then(|entry| entry.text("name"))
         .map(str::to_string);
      drop(entries);
      let Some(to) = to else {
         return Ok(false);
      };
      self.amend(kind.key(), |data| data.list_or_new(kind.key()).swap(from, to));

      if let Some(first) = first.filter(|_| kind == Kind::Categories) {
         self.keep_default_category(&first);
      }

      Ok(true)
   }

   /// Sets a field of an entry; nothing, or null, removes it.
   pub fn set_field(&self, kind: Kind, name: &str, key: &str, value: Json) -> Outcome<()> {
      self.change_field(kind, name, key, (!value.is_null()).then_some(value))
   }

   /// Sets a field of an entry, also to null; nothing removes it.
   pub fn change_field(&self, kind: Kind, name: &str, key: &str, value: Option<Json>) -> Outcome<()> {
      if key == "name" {
         refuse!("use rename to change a name");
      }

      self.amend_entry(kind, name, |entry| {
         match value {
            Some(value) => entry.set(key, value),
            None => {
               entry.remove(key);
            }
         }

         if kind == Kind::Traits {
            with_trait_percents(entry);
         }
      })
   }
}

/// The refusal of a name no entry has.
pub(super) fn no_entry(kind: Kind, name: &str) -> StudioError {
   StudioError::new(format!("no {} {}", kind.singular(), repr_text(name)))
}

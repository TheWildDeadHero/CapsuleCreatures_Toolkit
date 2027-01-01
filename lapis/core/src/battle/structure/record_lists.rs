//! Lists of records with names that are edited alike: delayed hits, field effects, field actions.

use super::{listed, moved_place, place_in, swap};
use crate::battle::project::BattleProject;
use crate::battle::renames::records_of;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

const NAME_KEY: &str = "name";

/// A list of the structure.
pub(super) struct RecordList {
   /// The structure's key of it.
   pub key: &'static str,
   /// What one of its records is called.
   pub word: &'static str,
   /// What the engine says about the whole list.
   pub check: fn(&BattleProject) -> Outcome<()>,
}

fn has_name(record: &Json, name: &str) -> bool {
   record.text(NAME_KEY) == Some(name)
}

impl RecordList {
   /// The records with a name.
   pub fn records(&self, project: &BattleProject) -> Vec<Json> {
      let records = project.list(self.key);
      let named = records.iter().filter(|record| record.text(NAME_KEY).is_some());
      named.cloned().collect()
   }

   /// Their names.
   pub fn names(&self, project: &BattleProject) -> Vec<String> {
      let records = project.list(self.key);
      records
         .iter()
         .filter_map(|record| record.text(NAME_KEY).map(str::to_string))
         .collect()
   }

   /// A record.
   pub fn find(&self, project: &BattleProject, name: &str) -> Outcome<Json> {
      let records = self.records(project);

      match records.into_iter().find(|record| has_name(record, name)) {
         Some(record) => Ok(record),
         None => refuse!(
            "no {} {} ({}s: {})",
            self.word,
            repr_text(name),
            self.word,
            listed(&self.names(project))
         ),
      }
   }

   /// A new name without the spaces around it; refused when it is none or taken.
   pub fn checked_name(&self, project: &BattleProject, name: &str, current: Option<&str>) -> Outcome<String> {
      let name = name.trim();

      if name.is_empty() {
         refuse!("a {} needs a name", self.word);
      }

      if Some(name) != current && self.names(project).iter().any(|own| own == name) {
         refuse!("there is already a {} {}", self.word, repr_text(name));
      }

      Ok(name.to_string())
   }

   /// Makes a change; refused when the list or the battle compiled before and does not any more.
   pub fn change<T>(&self, project: &BattleProject, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      project.guarded_section(|| (self.check)(project), change)
   }

   /// Changes the first record of a name.
   pub fn amend(&self, project: &BattleProject, name: &str, change: impl FnOnce(&mut Json)) -> Outcome<()> {
      self.find(project, name)?;
      self.change(project, || {
         self.write(project, name, change);
         Ok(())
      })
   }

   /// Changes the first record of a name without a check.
   pub fn write(&self, project: &BattleProject, name: &str, change: impl FnOnce(&mut Json)) {
      project.amend(self.key, |data| {
         if let Some(record) = records_of(data, self.key).find(|record| has_name(record, name)) {
            change(record);
         }
      });
   }

   /// Adds a record, at a place or at the end.
   pub fn add(&self, project: &BattleProject, record: Json, index: Option<i64>) -> Outcome<()> {
      self.change(project, || {
         project.amend(self.key, |data| {
            let records = data.list_or_new(self.key);
            records.insert(place_in(records.len(), index), record);
         });
         Ok(())
      })
   }

   /// Removes the first record of a name.
   pub fn remove(&self, project: &BattleProject, name: &str) -> Outcome<()> {
      self.change(project, || {
         project.amend(self.key, |data| {
            let records = data.list_or_new(self.key);

            if let Some(place) = records.iter().position(|record| has_name(record, name)) {
               records.remove(place);
            }
         });
         Ok(())
      })
   }

   /// Moves a record up or down, as far as the list goes.
   pub fn step(&self, project: &BattleProject, name: &str, distance: isize) -> Outcome<()> {
      let names = self.names(project);
      let Some(from) = names.iter().position(|own| own == name) else {
         refuse!("no {} {}", self.word, repr_text(name));
      };
      let Some(to) = moved_place(from, distance, names.len()) else {
         return Ok(());
      };
      self.change(project, || {
         project.amend(self.key, |data| swap(data.list_or_new(self.key), from, to));
         Ok(())
      })
   }
}

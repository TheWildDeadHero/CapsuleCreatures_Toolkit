//! The creatures in a test save's nurseries, and what waits there to be fetched.

use std::collections::BTreeMap;

use super::boxes::{HATCH_KEY, LEVEL_KEY, SLOT_KEY, SPECIES_KEY};
use super::{TestSave, check_whole, quoted, shown, whole};
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::common::name_of;
use crate::compilers::battle::save_layout::{HeldNursery, HeldRecord};
use crate::error::Outcome;
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// A test save's key of its creatures in nurseries.
const HELD_KEY: &str = "nursery";

/// A test save's key of what waits in the only nursery.
const RESULT_KEY: &str = "nursery_result";

/// A test save's key of what waits in each nursery, by name.
const RESULTS_KEY: &str = "nursery_results";

/// An entry's key of its nursery's name.
const HOME_KEY: &str = "nursery";

const GAINED_KEY: &str = "gained";

/// The highest level a nursery keeps.
pub const MAX_LEVEL: i64 = 0xFF;

/// The most experience a nursery keeps.
const MAX_GAINED: i64 = 0xFFFF_FFFF;

/// A creature to put into a nursery.
#[derive(Clone, Copy, Debug)]
pub struct HeldCreature<'a> {
   /// Its slot.
   pub slot: i64,
   /// Its species.
   pub species: &'a str,
   /// Its level when it came.
   pub level: i64,
   /// The experience it gained there.
   pub gained: i64,
}

/// What waits to be fetched.
#[derive(Clone, Copy, Debug)]
pub struct WaitingResult<'a> {
   /// Its species.
   pub species: &'a str,
   /// The steps it has left as an egg; nothing for a creature.
   pub hatch: Option<i64>,
   /// Its level.
   pub level: i64,
}

/// The name of a nursery in messages.
fn called(stated: Option<&Json>) -> String {
   match stated.filter(|stated| !stated.is_null()) {
      Some(stated) => format!("nursery {}", plain(stated)),
      None => "nursery".to_string(),
   }
}

impl TestSave {
   /// The nursery an entry is in: the first one when it names none.
   fn home(&self, stated: Option<&str>) -> Option<String> {
      stated
         .map(str::to_string)
         .or_else(|| self.project.nursery_names().into_iter().next())
   }

   /// The entries of the creatures in every nursery, by slot.
   fn held_entries(&self) -> Vec<Json> {
      let data = self.document.data();
      let entries = data
         .entries(HELD_KEY)
         .iter()
         .filter(|entry| entry.as_object().is_some());
      let mut entries: Vec<Json> = entries.cloned().collect();
      entries.sort_by_key(|entry| whole(entry.get(SLOT_KEY)).unwrap_or(-1));
      entries
   }

   /// The entries of the creatures in a nursery, by slot.
   pub fn held_creatures(&self, name: Option<&str>) -> Vec<Json> {
      let home = self.home(name);
      let mut entries = self.held_entries();
      entries.retain(|entry| self.home(entry.text(HOME_KEY)) == home);
      entries
   }

   /// What waits in each nursery, with the name it is under.
   fn result_entries(&self) -> Vec<(Option<String>, Json)> {
      let data = self.document.data();
      let one = data.get(RESULT_KEY).map(|result| (None, result.clone()));
      let several = data
         .get(RESULTS_KEY)
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      let several = several.map(|(name, result)| (Some(name.clone()), result.clone()));
      one.into_iter()
         .chain(several)
         .filter(|(_, result)| result.as_object().is_some())
         .collect()
   }

   /// What waits in a nursery.
   pub fn waiting_result(&self, name: Option<&str>) -> Option<Json> {
      let home = self.home(name);
      let mut results = self.result_entries().into_iter();
      results
         .find(|(stated, _)| self.home(stated.as_deref()) == home)
         .map(|(_, result)| result)
   }

   fn check_nursery(&self, name: Option<&str>) -> Outcome<()> {
      if self.project.nursery(name).is_none() {
         let name = name.map_or(String::new(), |name| format!(" {}", repr_text(name)));
         refuse!("the structure states no nursery{name}");
      }

      Ok(())
   }

   /// Puts a creature into a slot of a nursery, in place of the one there.
   pub fn put_held(&self, creature: &HeldCreature<'_>, name: Option<&str>) -> Outcome<()> {
      self.check_nursery(name)?;
      let last = self.project.nursery_slots(name) - 1;
      check_whole(creature.slot, (0, last), "nursery slot")?;
      self.project.check_species(creature.species)?;
      check_whole(creature.level, (1, MAX_LEVEL), "level")?;
      check_whole(creature.gained, (0, MAX_GAINED), "experience gained")?;
      self.remove_held(creature.slot, name);
      let mut entry = Json::object([]);

      if self.project.has_named_nurseries() {
         entry.set(HOME_KEY, self.home(name).map_or(Json::Null, Json::from));
      }

      entry.set(SLOT_KEY, creature.slot);
      entry.set(SPECIES_KEY, creature.species);
      entry.set(LEVEL_KEY, creature.level);

      if creature.gained != 0 {
         entry.set(GAINED_KEY, creature.gained);
      }

      self.document.amend(|save| save.list_or_new(HELD_KEY).push(entry));
      Ok(())
   }

   /// Takes a creature out of a nursery. Tells whether there was one.
   fn remove_held(&self, slot: i64, name: Option<&str>) -> bool {
      let home = self.home(name);
      self.document.amend(|save| {
         let is_meant = |entry: &Json| {
            entry.as_object().is_some()
               && whole(entry.get(SLOT_KEY)) == Some(slot)
               && self.home(entry.text(HOME_KEY)) == home
         };
         let place = save.entries(HELD_KEY).iter().position(is_meant);
         let Some(place) = place else {
            return false;
         };
         let entries = save.list_or_new(HELD_KEY);
         entries.remove(place);

         if entries.is_empty() {
            save.remove(HELD_KEY);
         }

         true
      })
   }

   /// Takes a creature out of a nursery.
   pub fn take_held(&self, slot: i64, name: Option<&str>) -> Outcome<()> {
      if !self.remove_held(slot, name) {
         refuse!("nursery slot {slot} is empty");
      }

      Ok(())
   }

   /// Takes away what waits in a nursery.
   fn drop_result(&self, name: Option<&str>) {
      let home = self.home(name);
      let is_first = self.home(None) == home;
      self.document.amend(|save| {
         if is_first {
            save.remove(RESULT_KEY);
         }

         if let Some(results) = save
            .get_mut(RESULTS_KEY)
            .filter(|results| results.as_object().is_some())
         {
            if let Some(home) = &home {
               results.remove(home);
            }

            if !results.is_true() {
               save.remove(RESULTS_KEY);
            }
         }
      });
   }

   /// Sets what waits in a nursery; nothing takes it away.
   pub fn set_result(&self, result: Option<&WaitingResult<'_>>, name: Option<&str>) -> Outcome<()> {
      let Some(result) = result else {
         self.drop_result(name);
         return Ok(());
      };
      self.check_nursery(name)?;
      self.project.check_species(result.species)?;
      check_whole(result.level, (1, MAX_LEVEL), "level")?;
      let mut entry = Json::object([
         (SPECIES_KEY, result.species.into()),
         (LEVEL_KEY, result.level.into()),
      ]);

      if let Some(steps) = result.hatch {
         self.check_hatch(steps)?;
         entry.set(HATCH_KEY, steps);
      }

      self.drop_result(name);
      let home = self.home(name).filter(|_| self.project.has_named_nurseries());
      self.document.amend(|save| match home {
         Some(home) => save.object_or_new(RESULTS_KEY).set(&home, entry),
         None => save.set(RESULT_KEY, entry),
      });
      Ok(())
   }

   /// What of the nurseries, and of the eggs in the boxes, does not fit the battle.
   pub fn nursery_problems(&self) -> Vec<String> {
      let mut problems = Vec::new();
      let held = self.held_entries();
      let results = self.result_entries();
      let names = self.project.nursery_names();

      if (!held.is_empty() || !results.is_empty()) && names.is_empty() {
         problems.push("nursery records, but the structure states no nursery".to_string());
      }

      let unknown = |home: &Option<String>| home.as_ref().filter(|home| !names.contains(home)).cloned();
      let mut seen = Vec::new();

      for entry in &held {
         let (slot, home) = (whole(entry.get(SLOT_KEY)), self.home(entry.text(HOME_KEY)));
         let what = called(entry.get(HOME_KEY));

         if let Some(home) = unknown(&home) {
            problems.push(format!(
               "{what}: the structure states no nursery {}",
               repr_text(&home)
            ));
         }

         let slots = self.project.nursery_slots(home.as_deref());
         let key = (home, slot.unwrap_or(-1));

         if !slot.is_some_and(|slot| (0..slots).contains(&slot)) {
            problems.push(format!(
               "{what}: slot {} (the nursery has {slots} slots)",
               quoted(entry, SLOT_KEY)
            ));
         } else if seen.contains(&key) {
            problems.push(format!("{what}: slot {} twice", key.1));
         }

         seen.push(key);
         let place = format!("{what} slot {}", shown(entry, SLOT_KEY));
         problems.extend(self.creature_problems(entry, entry.get(LEVEL_KEY), &place));
         let gained = entry.get(GAINED_KEY).cloned().unwrap_or(0.into());

         if !gained
            .as_integer()
            .is_some_and(|gained| (0..=MAX_GAINED).contains(&gained))
         {
            problems.push(format!("{place}: experience gained {}", repr(&gained)));
         }
      }

      let mut waiting = Vec::new();

      for (stated, result) in &results {
         let home = self.home(stated.as_deref());
         let what = called(stated.as_deref().map(Json::from).as_ref());

         if let Some(home) = unknown(&home) {
            problems.push(format!(
               "{what} result: the structure states no nursery {}",
               repr_text(&home)
            ));
         } else if waiting.contains(&home) {
            problems.push(format!("{what} result: twice"));
         }

         waiting.push(home);
         problems.extend(self.creature_problems(result, result.get(LEVEL_KEY), &format!("{what} result")));
      }

      for entry in self.boxed_entries().iter().filter(|entry| entry.has(HATCH_KEY)) {
         let place = format!("boxes: slot {}", shown(entry, SLOT_KEY));
         problems.extend(self.creature_problems(entry, entry.get(LEVEL_KEY), &place));
      }

      problems
   }

   /// What nurseries hold as records, by the nursery's number.
   pub(super) fn nursery_records(&self, battle: &CompiledBattle) -> Outcome<BTreeMap<usize, HeldNursery>> {
      let mut nurseries: BTreeMap<usize, HeldNursery> = BTreeMap::new();
      let place = |stated: Option<&str>| match stated {
         None => Ok(0),
         Some(stated) => {
            match battle
               .combine
               .nurseries
               .iter()
               .position(|own| name_of(own) == stated)
            {
               Some(place) => Ok(place),
               None => refuse!(
                  "the test save's nursery {}: the structure states none of that name",
                  repr_text(stated)
               ),
            }
         }
      };
      let record = |entry: &Json, level: i64| {
         let hatch = whole(entry.get(HATCH_KEY));
         battle.plain_record(entry.text(SPECIES_KEY).unwrap_or_default(), level, hatch)
      };

      for entry in self.held_entries() {
         let level = whole(entry.get(LEVEL_KEY)).unwrap_or_default();
         let creature = HeldRecord {
            level: level as u8,
            gained: whole(entry.get(GAINED_KEY)).unwrap_or_default() as u32,
            record: record(&entry, level)?,
         };
         let slot = whole(entry.get(SLOT_KEY)).unwrap_or_default() as usize;
         nurseries
            .entry(place(entry.text(HOME_KEY))?)
            .or_default()
            .slots
            .insert(slot, creature);
      }

      for (stated, result) in self.result_entries() {
         let level = whole(result.get(LEVEL_KEY)).unwrap_or(1);
         nurseries.entry(place(stated.as_deref())?).or_default().result = Some(record(&result, level)?);
      }

      Ok(nurseries)
   }

   /// The nurseries as text.
   pub fn nursery_lines(&self) -> Vec<String> {
      let mut held = self.held_entries();
      let home = |entry: &Json| {
         entry
            .get(HOME_KEY)
            .filter(|home| home.is_true())
            .map_or(String::new(), plain)
      };
      held.sort_by_key(home);
      let creature = |entry: &Json| {
         let gained = entry.get(GAINED_KEY).map_or("0".to_string(), plain);
         format!(
            "{} slot {}: {} level {}, gained {gained}",
            called(entry.get(HOME_KEY)),
            shown(entry, SLOT_KEY),
            shown(entry, SPECIES_KEY),
            shown(entry, LEVEL_KEY)
         )
      };
      let waiting = |(stated, result): &(Option<String>, Json)| {
         let egg = result
            .get(HATCH_KEY)
            .map(|steps| format!(" (egg, {} steps)", plain(steps)));
         let level = result.get(LEVEL_KEY).map_or("1".to_string(), plain);
         format!(
            "{} result: {} level {level}{}",
            called(stated.as_deref().map(Json::from).as_ref()),
            shown(result, SPECIES_KEY),
            egg.unwrap_or_default()
         )
      };
      held
         .iter()
         .map(creature)
         .chain(self.result_entries().iter().map(waiting))
         .collect()
   }
}

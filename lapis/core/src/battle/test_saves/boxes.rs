//! The creatures in a test save's boxes.

use std::collections::BTreeMap;

use super::{TestSave, quoted, shown, whole};
use crate::compilers::battle::CompiledBattle;
use crate::error::Outcome;
use crate::json::{Json, plain, repr};
use crate::refuse;

/// A test save's key of its boxed creatures.
const BOXES_KEY: &str = "boxes";

/// A test save's key of the box that is open.
const CURRENT_KEY: &str = "current_box";

pub(super) const SLOT_KEY: &str = "slot";
pub(super) const SPECIES_KEY: &str = "species";
pub(super) const LEVEL_KEY: &str = "level";

/// The key of the steps an egg has left; nothing for a creature.
pub(super) const HATCH_KEY: &str = "hatch";

/// The level of a new creature.
pub const NEW_LEVEL: i64 = 5;

/// A creature in the boxes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxedCreature {
   /// Its slot, counted through every box.
   pub slot: i64,
   /// Its species.
   pub species: String,
   /// Its level.
   pub level: i64,
   /// The steps it has left as an egg.
   pub hatch: Option<i64>,
}

/// The creature an entry of a test save is.
fn creature_of(entry: &Json) -> BoxedCreature {
   BoxedCreature {
      slot: whole(entry.get(SLOT_KEY)).unwrap_or(-1),
      species: shown(entry, SPECIES_KEY),
      level: whole(entry.get(LEVEL_KEY)).unwrap_or_default(),
      hatch: whole(entry.get(HATCH_KEY)),
   }
}

impl TestSave {
   /// The entries of the boxed creatures, by slot.
   pub fn boxed_entries(&self) -> Vec<Json> {
      let data = self.document.data();
      let entries = data
         .entries(BOXES_KEY)
         .iter()
         .filter(|entry| entry.as_object().is_some());
      let mut entries: Vec<Json> = entries.cloned().collect();
      entries.sort_by_key(|entry| whole(entry.get(SLOT_KEY)).unwrap_or(-1));
      entries
   }

   /// The creatures in the boxes, by slot.
   pub fn boxed_creatures(&self) -> Vec<BoxedCreature> {
      self.boxed_entries().iter().map(creature_of).collect()
   }

   /// The box that is open.
   pub fn current_box(&self) -> i64 {
      whole(self.document.data().get(CURRENT_KEY)).unwrap_or_default()
   }

   /// The first empty slot of a box, or of every box.
   fn free_slot(&self, chosen: Option<i64>) -> Option<i64> {
      let storage = self.project.storage();
      let size = storage.size.as_integer().unwrap_or_default();
      let mut slots = match chosen {
         Some(chosen) => chosen * size..(chosen + 1) * size,
         None => 0..storage.slots(),
      };
      let used: Vec<i64> = self
         .boxed_creatures()
         .iter()
         .map(|creature| creature.slot)
         .collect();
      slots.find(|slot| !used.contains(slot))
   }

   /// Puts a creature in a slot of the boxes, or in the first empty one. Gives its slot.
   pub fn put_creature(&self, species: &str, level: i64, slot: Option<i64>) -> Outcome<i64> {
      let storage = self.project.storage();
      let slots = storage.slots();

      if slots == 0 {
         refuse!("the structure states no storage boxes");
      }

      self.project.check_species(species)?;

      if level < 1 {
         refuse!("a level is 1 or more (got {level})");
      }

      let last = (storage.count.as_integer().unwrap_or_default() - 1).max(0);
      let free = || {
         self
            .free_slot(Some(self.current_box().min(last)))
            .or_else(|| self.free_slot(None))
      };
      let Some(slot) = slot.or_else(free) else {
         refuse!("every box is full ({slots} slots)");
      };

      if !(0..slots).contains(&slot) {
         refuse!("storage slot {slot}: the boxes have {slots} slots");
      }

      if self
         .boxed_creatures()
         .iter()
         .any(|creature| creature.slot == slot)
      {
         refuse!("storage slot {slot} holds a creature already");
      }

      let entry = Json::object([
         (SLOT_KEY, slot.into()),
         (SPECIES_KEY, species.into()),
         (LEVEL_KEY, level.into()),
      ]);
      self
         .document
         .amend(|save| save.list_or_new(BOXES_KEY).push(entry));
      Ok(slot)
   }

   /// Changes the entries of the boxes with the place of the creature in a slot.
   fn change_boxed<T>(&self, slot: i64, change: impl FnOnce(&mut Vec<Json>, usize) -> T) -> Outcome<T> {
      self.document.amend(|save| {
         let entries = save.list_mut(BOXES_KEY);
         let place = |entries: &&mut Vec<Json>| {
            entries
               .iter()
               .position(|entry| whole(entry.get(SLOT_KEY)) == Some(slot))
         };

         match entries.and_then(|entries| Some((place(&entries)?, entries))) {
            Some((place, entries)) => Ok(change(entries, place)),
            None => refuse!("storage slot {slot} is empty"),
         }
      })
   }

   /// Takes a creature out of the boxes.
   pub fn remove_creature(&self, slot: i64) -> Outcome<BoxedCreature> {
      let entry = self.change_boxed(slot, |entries, place| entries.remove(place))?;
      Ok(creature_of(&entry))
   }

   /// Makes a boxed creature an egg with some steps left, or a creature again.
   pub fn set_boxed_hatch(&self, slot: i64, steps: Option<i64>) -> Outcome<()> {
      self.change_boxed(slot, |_, _| ())?;

      if let Some(steps) = steps {
         self.check_hatch(steps)?;
      }

      self.change_boxed(slot, |entries, place| match steps {
         Some(steps) => entries[place].set(HATCH_KEY, steps),
         None => {
            entries[place].remove(HATCH_KEY);
         }
      })
   }

   /// Sets the box that is open; the first is left out.
   pub fn set_current_box(&self, chosen: i64) -> Outcome<()> {
      let count = self.project.storage().count;

      if !(0..count.as_integer().unwrap_or_default().max(1)).contains(&chosen) {
         refuse!("no box {chosen} ({} boxes)", plain(&count));
      }

      self.document.amend(|save| {
         if chosen == 0 {
            save.remove(CURRENT_KEY);
         } else {
            save.set(CURRENT_KEY, chosen);
         }
      });
      Ok(())
   }

   /// What of the boxes does not fit the battle.
   pub(super) fn box_problems(&self) -> Vec<String> {
      let storage = self.project.storage();
      let slots = storage.slots();
      let entries = self.boxed_entries();

      if !entries.is_empty() && slots == 0 {
         return vec![format!(
            "{} boxed creature(s), but the structure states no storage boxes",
            entries.len()
         )];
      }

      let species = self.project.species_words();
      let mut problems = Vec::new();
      let mut seen = Vec::new();

      for entry in &entries {
         let slot = whole(entry.get(SLOT_KEY));
         let shown_slot = shown(entry, SLOT_KEY);

         match slot.filter(|slot| (0..slots).contains(slot)) {
            None => problems.push(format!(
               "boxes: slot {} (the boxes have {slots} slots)",
               quoted(entry, SLOT_KEY)
            )),
            Some(slot) if seen.contains(&slot) => problems.push(format!("boxes: slot {slot} twice")),
            Some(_) => {}
         }

         seen.push(slot.unwrap_or(-1));

         if !entry
            .text(SPECIES_KEY)
            .is_some_and(|own| species.iter().any(|name| name == own))
         {
            problems.push(format!(
               "boxes: slot {shown_slot}: unknown species {}",
               quoted(entry, SPECIES_KEY)
            ));
         }

         if entry.integer(LEVEL_KEY).is_none_or(|level| level < 1) {
            problems.push(format!(
               "boxes: slot {shown_slot}: level {}",
               quoted(entry, LEVEL_KEY)
            ));
         }
      }

      let (current, count) = (self.current_box(), storage.count.as_integer().unwrap_or_default());

      if current != 0 && !(0..count).contains(&current) {
         problems.push(format!("current box {current} ({} boxes)", plain(&storage.count)));
      }

      problems
   }

   /// The boxed creatures' records, by slot.
   pub(super) fn box_records(&self, battle: &CompiledBattle) -> Outcome<BTreeMap<usize, Vec<u8>>> {
      let mut records = BTreeMap::new();

      for creature in self.boxed_creatures() {
         let slot = creature.slot;

         match battle.plain_record(&creature.species, creature.level, creature.hatch) {
            Ok(record) => records.insert(slot as usize, record),
            Err(problem) => refuse!("boxes: slot {slot}: {problem}"),
         };
      }

      Ok(records)
   }

   /// The boxed creatures as text.
   pub(super) fn box_lines(&self) -> Vec<String> {
      let entries = self.boxed_entries();

      if entries.is_empty() {
         return Vec::new();
      }

      let storage = self.project.storage();
      let names = storage.box_names();
      let size = storage.size.as_integer().filter(|size| *size != 0).unwrap_or(1);
      let name = |index: i64| {
         usize::try_from(index)
            .ok()
            .and_then(|index| names.get(index))
            .cloned()
      };
      let current = self.current_box();
      let current_name = name(current).unwrap_or_else(|| current.to_string());
      let mut lines = vec![format!("current box: {current_name}")];

      for entry in &entries {
         let index = whole(entry.get(SLOT_KEY)).map_or(0, |slot| slot.div_euclid(size));
         let place = name(index).unwrap_or_else(|| format!("box {}", index + 1));
         let egg = entry
            .get(HATCH_KEY)
            .map(|steps| format!(" (egg, {} steps)", plain(steps)));
         lines.push(format!(
            "{place} slot {}: {} level {}{}",
            shown(entry, SLOT_KEY),
            shown(entry, SPECIES_KEY),
            shown(entry, LEVEL_KEY),
            egg.unwrap_or_default()
         ));
      }

      lines
   }

   /// Checks the steps an egg has left.
   pub(super) fn check_hatch(&self, steps: i64) -> Outcome<()> {
      if self.project.eggs().is_none() {
         refuse!("the structure states no eggs");
      }

      super::check_whole(steps, (0, self.project.highest_hatch_counter()), "hatch counter")
   }

   /// What is wrong with an entry's species, level and egg.
   pub(super) fn creature_problems(&self, entry: &Json, level: Option<&Json>, place: &str) -> Vec<String> {
      let mut problems = Vec::new();
      let species = self.project.species_words();

      if !entry
         .text(SPECIES_KEY)
         .is_some_and(|own| species.iter().any(|name| name == own))
      {
         problems.push(format!("{place}: unknown species {}", quoted(entry, SPECIES_KEY)));
      }

      let fits = level
         .and_then(Json::as_integer)
         .is_some_and(|level| (1..=super::nurseries::MAX_LEVEL).contains(&level));

      if !fits {
         problems.push(format!(
            "{place}: level {}",
            level.map_or("None".to_string(), repr)
         ));
      }

      if let Some(steps) = entry.get(HATCH_KEY) {
         let most = self.project.highest_hatch_counter();

         if self.project.eggs().is_none() {
            problems.push(format!("{place}: an egg, but the structure states no eggs"));
         } else if steps
            .as_integer()
            .is_none_or(|steps| !(0..=most).contains(&steps))
         {
            problems.push(format!("{place}: hatch counter {} (0-{most})", repr(steps)));
         }
      }

      problems
   }
}

//! The passive slots of the species: how many passives a species can have, and which of them creatures roll.

use super::{PLACE, moved_place, place_in, set_or_remove, swap};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::{records_of, shown_name};
use crate::compilers::battle::common::is_lower_name;
use crate::compilers::battle::content::{compile_passive_slots, default_passive_slots};
use crate::compilers::battle::limits::platform_limits;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The structure's key of the slots.
pub const SLOTS_KEY: &str = "passive_slots";

/// The role that holds the number of a creature's slot.
pub const SELECTOR_ROLE: &str = "passive_selector";

const ROLLED_KEY: &str = "rolled";

/// A slot is rolled unless it says otherwise.
const DEFAULT_ROLLED: bool = true;

/// A species' passives, one per slot.
const SPECIES_KEY: &str = "passives";

/// A party member's slot: its number or its name.
const MEMBER_KEY: &str = "passive";

/// The key of the members of a party or of a scenario's party.
const MEMBERS_KEY: &str = "members";

/// A passive slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassiveSlotRow {
   /// Its name.
   pub name: String,
   /// Whether new creatures can roll it.
   pub is_rolled: bool,
   /// The species with a passive in it.
   pub species: usize,
   /// The party members that have it.
   pub members: usize,
}

/// The slot a party member has; nothing for a value that names none.
fn member_slot(member: &Json, names: &[String]) -> Option<usize> {
   match member.get(MEMBER_KEY) {
      None => Some(0),
      Some(Json::Text(name)) => names.iter().position(|own| own == name),
      Some(number) => usize::try_from(number.as_integer()?)
         .ok()
         .filter(|slot| *slot < names.len()),
   }
}

/// A slot number after a change; nothing when the slot went.
type Renumber<'a> = &'a dyn Fn(i64) -> Option<i64>;

/// Gives a member its new slot number. Tells whether it changed.
fn renumber_member(member: &mut Json, renumber: Renumber<'_>) -> bool {
   let Some(old) = member.integer(MEMBER_KEY) else {
      return false;
   };
   let new = renumber(old);
   set_or_remove(member, MEMBER_KEY, new.map(Json::from));
   new != Some(old)
}

/// The members of every party of a battle or a scenario.
fn members_of(data: &mut Json) -> impl Iterator<Item = &mut Json> {
   records_of(data, Kind::Parties.key()).flat_map(|party| records_of(party, MEMBERS_KEY))
}

/// Takes the empty slots at the end away.
fn trim(passives: &mut Vec<Json>) {
   while passives.last().is_some_and(Json::is_null) {
      passives.pop();
   }
}

/// The most passive slots on every one of some platforms.
pub fn passive_slot_limit(targets: &[String]) -> Outcome<i64> {
   targets.iter().try_fold(i64::MAX, |most, target| {
      Ok(most.min(platform_limits(Some(target))?.passive_slots))
   })
}

impl BattleProject {
   fn passive_slot_entries(&self) -> Vec<Json> {
      let given = self.value(SLOTS_KEY).and_then(|slots| slots.as_array().cloned());
      let slots = given.unwrap_or_else(default_passive_slots);
      slots
         .into_iter()
         .filter(|slot| slot.text("name").is_some())
         .collect()
   }

   /// The passive slots with what uses them.
   pub fn passive_slots(&self) -> Vec<PassiveSlotRow> {
      let names = self.passive_slot_names();
      let species = self.list(Kind::Species.key());
      let mut battle = self.battle().data().clone();
      let members: Vec<Option<usize>> = members_of(&mut battle)
         .map(|member| member_slot(member, &names))
         .collect();
      let row = |(at, slot): (usize, Json)| {
         let fills = |species: &&Json| {
            let passive = species.entries(SPECIES_KEY).get(at);
            passive.is_some_and(|passive| !passive.is_null())
         };
         PassiveSlotRow {
            name: slot.text("name").unwrap_or_default().to_string(),
            is_rolled: slot.get(ROLLED_KEY).map_or(DEFAULT_ROLLED, Json::is_true),
            species: species.iter().filter(fills).count(),
            members: members.iter().filter(|member| **member == Some(at)).count(),
         }
      };
      self
         .passive_slot_entries()
         .into_iter()
         .enumerate()
         .map(row)
         .collect()
   }

   /// Whether the structure states its slots; else the engine's own apply.
   pub fn states_passive_slots(&self) -> bool {
      self.value(SLOTS_KEY).is_some()
   }

   /// The highest slot number a creature's record holds; nothing without such a role.
   pub fn highest_passive_selector(&self) -> Option<i64> {
      let layout = self.compile_record().ok()?;
      layout.role(SELECTOR_ROLE)?;
      Some(layout.highest_value(SELECTOR_ROLE))
   }

   fn passive_slot_place(&self, name: &str) -> Outcome<usize> {
      Self::place_of(&self.passive_slot_names(), name, "passive slot", "slots")
   }

   /// What names a slot: species with a passive in it, party members that have it.
   pub fn passive_slot_users(&self, name: &str) -> Outcome<Vec<String>> {
      let at = self.passive_slot_place(name)?;
      let names = self.passive_slot_names();
      let mut users = Vec::new();

      for species in self.list(Kind::Species.key()).iter() {
         if species
            .entries(SPECIES_KEY)
            .get(at)
            .is_some_and(|passive| !passive.is_null())
         {
            users.push(format!("species {}", shown_name(species)));
         }
      }

      for party in self.list(Kind::Parties.key()).iter() {
         for (number, member) in party.entries(MEMBERS_KEY).iter().enumerate() {
            if member.has(MEMBER_KEY) && member_slot(member, &names) == Some(at) {
               users.push(format!("party {} member {number}", shown_name(party)));
            }
         }
      }

      Ok(users)
   }

   /// Compiles the slots for every platform of the game.
   pub fn check_passive_slots(&self) -> Outcome<()> {
      let most = passive_slot_limit(&self.targets()?)?;
      compile_passive_slots(self.merged().get(SLOTS_KEY), most, PLACE)?;
      Ok(())
   }

   fn change_passive_slots<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      self.targets()?;
      self.guarded_section(|| self.check_passive_slots(), change)
   }

   fn amend_passive_slots(&self, change: impl FnOnce(&mut Vec<Json>)) {
      self.amend(SLOTS_KEY, |data| {
         if data.list(SLOTS_KEY).is_none() {
            data.set(SLOTS_KEY, Json::Array(default_passive_slots()));
         }

         change(data.list_or_new(SLOTS_KEY));
      });
   }

   fn checked_passive_slot_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if !is_lower_name(own) {
         refuse!(
            "a passive slot's name is a lower-case identifier (got {})",
            repr_text(name)
         );
      }

      if Some(own) != current && self.passive_slot_names().iter().any(|known| known == own) {
         refuse!("there is already a passive slot {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   /// Changes the passives every species lists.
   fn amend_species_passives(&self, change: impl Fn(&mut Vec<Json>)) {
      self.amend(Kind::Species.key(), |data| {
         let species = records_of(data, Kind::Species.key());
         species
            .filter_map(|species| species.list_mut(SPECIES_KEY))
            .for_each(change);
      });
   }

   /// Gives party members and the scenarios' members their new slot numbers. A name that is no slot goes.
   fn renumber_passive_slots(&self, renumber: Renumber<'_>, label: &str) -> Outcome<()> {
      let names = self.passive_slot_names();
      self.amend(Kind::Parties.key(), |data| {
         for member in members_of(data) {
            renumber_member(member, renumber);
            let is_lost = member
               .text(MEMBER_KEY)
               .is_some_and(|name| !names.iter().any(|own| own == name));

            if is_lost {
               member.remove(MEMBER_KEY);
            }
         }
      });
      let has_change =
         |data: &Json| members_of(&mut data.clone()).any(|member| renumber_member(member, renumber));

      for scenario in self.scenarios_where(has_change) {
         scenario.edit(label, |data| {
            members_of(data).for_each(|member| {
               renumber_member(member, renumber);
            });
            Ok(())
         })?;
      }

      Ok(())
   }

   /// Adds a slot, at a place or at the end; what comes behind it moves with it. Gives its place.
   pub fn add_passive_slot(&self, name: &str, is_rolled: bool, index: Option<i64>) -> Outcome<usize> {
      let name = self.checked_passive_slot_name(name, None)?;
      let most = passive_slot_limit(&self.targets()?)?;
      let count = self.passive_slot_names().len();

      if count as i64 >= most {
         refuse!("at most {most} passive slots (the engine's limit on every target)");
      }

      let at = place_in(count, index);
      let mut slot = Json::object([("name", name.into())]);
      set_or_remove(
         &mut slot,
         ROLLED_KEY,
         (is_rolled != DEFAULT_ROLLED).then_some(is_rolled.into()),
      );
      let renumber = |number: i64| Some(number + i64::from(number >= at as i64));
      self.change_passive_slots(|| {
         self.amend_species_passives(|passives| {
            if passives.len() > at {
               passives.insert(at, Json::Null);
               trim(passives);
            }
         });
         self.renumber_passive_slots(&renumber, "Add passive slot")?;
         self.amend_passive_slots(|slots| slots.insert(at.min(slots.len()), slot));
         Ok(at)
      })
   }

   /// Removes a slot with the species' passives in it; its members get the first one. Gives what lost it.
   pub fn remove_passive_slot(&self, name: &str) -> Outcome<Vec<String>> {
      let at = self.passive_slot_place(name)?;

      if self.passive_slot_names().len() <= 1 {
         refuse!("a structure has at least one passive slot");
      }

      let lost = self.passive_slot_users(name)?;
      let removed = at as i64;
      let renumber = |number: i64| (number != removed).then_some(number - i64::from(number > removed));
      self.change_passive_slots(|| {
         self.amend_species_passives(|passives| {
            if passives.len() > at {
               passives.remove(at);
               trim(passives);
            }
         });
         self.amend_passive_slots(|slots| {
            slots.remove(at);
         });
         self.renumber_passive_slots(&renumber, "Remove passive slot")
      })?;
      Ok(lost)
   }

   /// Renames a slot; the members that name it follow. Gives how many did.
   pub fn rename_passive_slot(&self, old: &str, new: &str) -> Outcome<usize> {
      let at = self.passive_slot_place(old)?;
      let new = self.checked_passive_slot_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      self.change_passive_slots(|| {
         let count = self.amend(Kind::Parties.key(), |data| {
            let members = members_of(data).filter(|member| member.text(MEMBER_KEY) == Some(old));
            members.map(|member| member.set(MEMBER_KEY, new.as_str())).count()
         });
         self.amend_passive_slots(|slots| slots[at].set("name", new.as_str()));
         Ok(count)
      })
   }

   /// Moves a slot up or down with the passives in it. Tells whether there was room.
   pub fn move_passive_slot(&self, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.passive_slot_place(name)?;
      let Some(to) = moved_place(from, distance, self.passive_slot_names().len()) else {
         return Ok(false);
      };
      let (one, other) = (from as i64, to as i64);
      let renumber = |number: i64| {
         Some(match number {
            number if number == one => other,
            number if number == other => one,
            number => number,
         })
      };
      self.change_passive_slots(|| {
         self.amend_species_passives(|passives| {
            let width = from.max(to) + 1;
            passives.resize(passives.len().max(width), Json::Null);
            passives.swap(from, to);
            trim(passives);
         });
         self.amend_passive_slots(|slots| swap(slots, from, to));
         self.renumber_passive_slots(&renumber, "Move passive slot")
      })?;
      Ok(true)
   }

   /// Sets whether new creatures can roll a slot.
   pub fn set_passive_slot_rolled(&self, name: &str, is_rolled: bool) -> Outcome<()> {
      let at = self.passive_slot_place(name)?;
      let value = (is_rolled != DEFAULT_ROLLED).then_some(is_rolled.into());
      self.change_passive_slots(|| {
         self.amend_passive_slots(|slots| set_or_remove(&mut slots[at], ROLLED_KEY, value));
         Ok(())
      })
   }

   /// What moving a slot (or removing it, without a distance) does to creatures in saved games: they keep their slot
   /// numbers. Nothing when it does nothing to them.
   pub fn passive_slot_warning(&self, name: &str, distance: Option<isize>) -> Outcome<Option<String>> {
      if self.highest_passive_selector().is_none() {
         return Ok(None);
      }

      let names = self.passive_slot_names();
      let at = self.passive_slot_place(name)?;
      let shown: Vec<String> = names.iter().map(|name| repr_text(name)).collect();
      let kept = format!(
         "Saved creature records keep the slot number their {SELECTOR_ROLE} role holds (the data's numbers follow, \
          saved games do not)"
      );

      if let Some(distance) = distance {
         return Ok(moved_place(at, distance, names.len()).map(|to| {
            format!(
               "{kept}: after the move saved creatures of slot {at} ({0}) get the passive of {1} and those of slot \
                {to} ({1}) the passive of {0}.",
               shown[at], shown[to]
            )
         }));
      }

      let last = names.len() - 1;
      let pairs = shown[at..].windows(2);
      let mut changes: Vec<String> = pairs
         .map(|pair| format!("those of {} the passive of {}", pair[0], pair[1]))
         .collect();
      changes.push(format!(
         "those of {} (number {last}, then no slot) the first filled rolled slot's passive",
         shown[last]
      ));
      Ok(Some(format!(
         "{kept}: after the removal saved creatures get another passive: {}.",
         changes.join("; ")
      )))
   }

   /// How many slots there are, how many there can be, and what a creature's record holds.
   pub fn passive_slot_budget(&self, targets: &[String]) -> Outcome<String> {
      let count = self.passive_slot_names().len() as i64;
      let used = format!(
         "{count}/{} passive slots ({})",
         passive_slot_limit(targets)?,
         targets.join(", ")
      );
      let Some(highest) = self.highest_passive_selector() else {
         return Ok(format!(
            "{used}; the record has no {SELECTOR_ROLE} role (every creature has the first slot)"
         ));
      };
      let last = count - 1;
      let verdict = if last <= highest {
         String::new()
      } else {
         format!(": too narrow for slot {last}")
      };
      Ok(format!("{used}; {SELECTOR_ROLE} holds 0-{highest}{verdict}"))
   }

   /// The slots as text, then the budget.
   pub fn passive_slot_lines(&self) -> Outcome<Vec<String>> {
      let line = |(at, row): (usize, &PassiveSlotRow)| {
         let rolled = if row.is_rolled { "rolled" } else { "not rolled" };
         format!(
            "{at} {}: {rolled}, {} species, {} member(s)",
            row.name, row.species, row.members
         )
      };
      let rows = self.passive_slots();
      let mut lines: Vec<String> = rows.iter().enumerate().map(line).collect();

      if !self.states_passive_slots() {
         lines.push("(the engine's default: the structure states no passive_slots)".to_string());
      }

      lines.push(self.passive_slot_budget(&self.targets()?)?);
      Ok(lines)
   }
}

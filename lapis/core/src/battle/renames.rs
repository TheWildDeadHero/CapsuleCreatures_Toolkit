//! Renaming and removing entries: everything that names one follows, in the battle, in its effect sources and in the
//! game's other files.

use std::rc::Rc;

use super::chart::{drop_type, follow_type};
use super::kinds::Kind;
use super::project::BattleProject;
use super::rename_places::{
   follow_battle_words, follow_combinations, follow_item_rules, follow_items_in_expressions,
   follow_species_in_transforms, follow_status_bonus,
};
use super::{bestiary_names, members};
use crate::compilers::battle::stats::{CATEGORY_BY_TYPE_KEY, HIT_CATEGORY_KEY};
use crate::compilers::battle::unowned_items::UNOWNED_ITEMS_KEY;
use crate::error::Outcome;
use crate::json::{self, Json, repr_text};
use crate::plugins::{self, data::follow_battle_rename};
use crate::refuse;

/// Places a refusal names at most.
pub const REFERENCES_SHOWN: usize = 6;

/// The tables whose keys are types and whose values are categories.
const TYPE_TABLES: [&str; 2] = [CATEGORY_BY_TYPE_KEY, HIT_CATEGORY_KEY];

/// The place a type has in the chart.
const CHART_PLACE: &str = "chart";

/// The key of the moves a species can be combined with.
pub const COMBINE_MOVES_KEY: &str = "combine_moves";

/// A rename of an entry or of a name of the battle context, for what follows it outside the battle.
pub struct RenameChange<'a> {
   /// The battle.
   pub project: &'a BattleProject,
   /// The list it is in: the key of a kind's list, or one of the battle context's lists.
   pub list: &'a str,
   /// Its name.
   pub old: &'a str,
   /// Its new name; nothing to only find what names it.
   pub new: Option<&'a str>,
   /// What the edits are called.
   pub label: &'a str,
}

/// Lets other data of the game (a plugin's) follow a rename: it gives the places that name the entry and, with a new
/// name, changes them. Documents it changes come from [`BattleProject::game_document`].
pub type RenameFollower = Rc<dyn Fn(&RenameChange<'_>) -> Outcome<Vec<String>>>;

/// A rename under way in the manifests: what is looked for, what it becomes and where it was found.
pub(super) struct Renaming<'a> {
   pub old: &'a str,
   /// Nothing while the places are only looked for.
   pub new: Option<&'a str>,
   pub found: Vec<String>,
}

impl Renaming<'_> {
   /// A value that may be the name.
   pub fn value(&mut self, value: Option<&mut Json>, place: impl FnOnce() -> String) {
      let Some(value) = value.filter(|value| value.as_text() == Some(self.old)) else {
         return;
      };
      self.found.push(place());

      if let Some(new) = self.new {
         *value = new.into();
      }
   }

   /// A key whose value may be the name.
   pub fn key(&mut self, record: &mut Json, key: &str, place: impl FnOnce() -> String) {
      self.value(record.get_mut(key), place);
   }

   /// A list that may hold the name.
   pub fn list(&mut self, record: &mut Json, key: &str, place: impl Fn() -> String) {
      for value in record.list_mut(key).into_iter().flatten() {
         self.value(Some(value), &place);
      }
   }
}

/// An entry's name as places show it.
pub(super) fn shown_name(entry: &Json) -> String {
   entry.get("name").map_or("None".to_string(), json::plain)
}

/// The objects of a list, to change.
pub(super) fn records_of<'a>(data: &'a mut Json, key: &str) -> impl Iterator<Item = &'a mut Json> {
   let entries = data.list_mut(key).into_iter().flatten();
   entries.filter(|entry| entry.as_object().is_some())
}

/// Runs a change on every member of every party.
fn each_member(battle: &mut Json, mut change: impl FnMut(&mut Json, &str)) {
   for party in records_of(battle, Kind::Parties.key()) {
      let place = format!("party {}", shown_name(party));
      records_of(party, members::MEMBERS_KEY).for_each(|member| change(member, &place));
   }
}

fn follow_type_name(battle: &mut Json, structure: &mut Json, renaming: &mut Renaming<'_>) {
   for entry in records_of(battle, Kind::Moves.key()) {
      let place = format!("move {}", shown_name(entry));
      renaming.key(entry, "type", || place);
   }

   for species in records_of(battle, Kind::Species.key()) {
      let place = format!("species {}", shown_name(species));
      renaming.list(species, "types", || place.clone());

      for form in records_of(species, "forms") {
         let place = format!("{place} form {}", shown_name(form));
         renaming.list(form, "types", || place.clone());
      }
   }

   for status in records_of(structure, Kind::Statuses.key()) {
      let place = format!("status {}", shown_name(status));
      renaming.list(status, "immune_types", || place.clone());
      renaming.key(status, "thawed_by_hit", || place);
   }

   for weather in records_of(structure, Kind::Weathers.key()) {
      let place = format!("weather {}", shown_name(weather));
      renaming.list(weather, "immune_types", || place.clone());
   }

   if follow_type(structure, renaming.old, renaming.new) {
      renaming.found.push(CHART_PLACE.to_string());
   }

   for key in TYPE_TABLES {
      if rename_key(structure.get_mut(key), renaming.old, renaming.new) {
         renaming.found.push(key.to_string());
      }
   }
}

/// Renames a key in its place. Tells whether there is one.
pub(super) fn rename_key(table: Option<&mut Json>, old: &str, new: Option<&str>) -> bool {
   let Some(table) = table
      .and_then(Json::as_object_mut)
      .filter(|table| table.contains_key(old))
   else {
      return false;
   };

   if let Some(new) = new {
      let renamed = |(key, value): (String, Json)| (if key == old { new.to_string() } else { key }, value);
      *table = std::mem::take(table).into_iter().map(renamed).collect();
   }

   true
}

fn follow_category(battle: &mut Json, structure: &mut Json, renaming: &mut Renaming<'_>) {
   for entry in records_of(battle, Kind::Moves.key()) {
      let place = format!("move {}", shown_name(entry));
      renaming.key(entry, "category", || place);
   }

   let self_hit = structure
      .get_mut("rules")
      .and_then(|rules| rules.get_mut("self_hit"));

   if let Some(self_hit) = self_hit {
      renaming.key(self_hit, "category", || "rules.self_hit.category".to_string());
   }

   for key in TYPE_TABLES {
      let table = structure.get_mut(key).and_then(Json::as_object_mut);

      for (name, category) in table.into_iter().flatten() {
         renaming.value(Some(category), || format!("{key} {name}"));
      }
   }
}

fn follow_move(battle: &mut Json, structure: &mut Json, renaming: &mut Renaming<'_>) {
   /// The parts of a learnset's entry: the level and the move.
   const LEARNSET_PARTS: usize = 2;

   for species in records_of(battle, Kind::Species.key()) {
      let place = format!("species {} learnset", shown_name(species));

      for entry in species.list_mut(members::LEARNSET_KEY).into_iter().flatten() {
         let pair = entry.as_array_mut().filter(|pair| pair.len() == LEARNSET_PARTS);
         renaming.value(pair.and_then(|pair| pair.last_mut()), || place.clone());
      }
   }

   each_member(battle, |member, place| {
      renaming.list(member, "moves", || place.to_string())
   });

   if let Some(rules) = structure.get_mut("rules") {
      renaming.key(rules, "fallback_move", || "rules.fallback_move".to_string());
   }

   for (key, word) in [
      (members::TEACHABLE_KEY, "teachable"),
      (COMBINE_MOVES_KEY, "combine_moves"),
   ] {
      for species in records_of(battle, Kind::Species.key()) {
         let place = format!("species {} {word}", shown_name(species));
         renaming.list(species, key, || place.clone());
      }
   }
}

fn follow_passive(battle: &mut Json, renaming: &mut Renaming<'_>) {
   for species in records_of(battle, Kind::Species.key()) {
      let place = format!("species {}", shown_name(species));
      renaming.list(species, "passives", || place.clone());

      for form in records_of(species, "forms") {
         let place = format!("{place} form {}", shown_name(form));
         renaming.list(form, "passives", || place.clone());
      }
   }
}

fn follow_item(battle: &mut Json, structure: &mut Json, renaming: &mut Renaming<'_>) {
   each_member(battle, |member, place| {
      renaming.key(member, "item", || place.to_string())
   });

   for species in records_of(battle, Kind::Species.key()) {
      let place = format!("species {} {UNOWNED_ITEMS_KEY}", shown_name(species));
      records_of(species, UNOWNED_ITEMS_KEY).for_each(|row| renaming.key(row, "item", || place.clone()));
   }

   for shop in records_of(battle, "shops") {
      let place = format!("shop {}", shown_name(shop));
      renaming.list(shop, "items", || place.clone());
   }

   follow_items_in_expressions(battle, structure, renaming);

   for party in records_of(battle, Kind::Parties.key()) {
      let place = format!("party {} items", shown_name(party));
      renaming.list(party, "items", || place.clone());
   }

   follow_item_rules(battle, renaming);
}

impl BattleProject {
   /// Lets other data of the game follow the battle's renames too.
   pub fn add_rename_follower(&self, follower: RenameFollower) {
      self.rename_followers.borrow_mut().push(follower);
   }

   /// Works on both manifests at once: on the documents inside a step, or on copies only to look at.
   pub(super) fn with_both<T>(&self, is_writing: bool, work: impl FnOnce(&mut Json, &mut Json) -> T) -> T {
      if is_writing {
         return self
            .battle()
            .amend(|battle| self.structure().amend(|structure| work(battle, structure)));
      }

      let (mut battle, mut structure) = (self.battle().data().clone(), self.structure().data().clone());
      work(&mut battle, &mut structure)
   }

   /// The places that name an entry. With a new name they are changed too, inside a step of the battle; the entry
   /// itself keeps its name ([`BattleProject::rename_entry`] changes it).
   pub fn references(&self, kind: Kind, name: &str, new: Option<&str>) -> Outcome<Vec<String>> {
      let label = format!("Rename {} {name}", kind.singular());
      let change = RenameChange {
         project: self,
         list: kind.key(),
         old: name,
         new,
         label: &label,
      };
      let mut found = self.with_both(new.is_some(), |battle, structure| {
         let mut renaming = Renaming {
            old: name,
            new,
            found: Vec::new(),
         };

         match kind {
            Kind::Types => follow_type_name(battle, structure, &mut renaming),
            Kind::Categories => follow_category(battle, structure, &mut renaming),
            Kind::Moves => follow_move(battle, structure, &mut renaming),
            Kind::Species => each_member(battle, |member, place| {
               renaming.key(member, "species", || place.to_string());
            }),
            Kind::Passives => follow_passive(battle, &mut renaming),
            Kind::Items => follow_item(battle, structure, &mut renaming),
            Kind::Traits => each_member(battle, |member, place| {
               renaming.key(member, "trait", || place.to_string());
            }),
            Kind::Presenters => {
               for party in records_of(battle, Kind::Parties.key()) {
                  let place = format!("party {}", shown_name(party));
                  renaming.list(party, members::SHOWN_KEY, || place.clone());
               }
            }
            Kind::Statuses | Kind::Parties | Kind::Weathers | Kind::Formats => {}
         }

         renaming.found
      });

      match kind {
         Kind::Moves => found.extend(bestiary_names::follow_moves(&change)?),
         Kind::Species => found.extend(bestiary_names::follow_species(&change)?),
         _ => {}
      }

      found.extend(self.with_both(new.is_some(), |battle, structure| {
         let mut renaming = Renaming {
            old: name,
            new,
            found: Vec::new(),
         };

         if kind == Kind::Species {
            follow_species_in_transforms(battle, &mut renaming);
         }

         if kind == Kind::Statuses {
            follow_status_bonus(structure, &mut renaming);
         }

         follow_battle_words(structure, kind, &mut renaming);
         follow_combinations(structure, kind, &mut renaming);
         renaming.found
      }));

      if kind.is_in_logic() {
         found.extend(self.logic_references(&[kind.key()], name, new, &label)?);
      }

      found.extend(self.follow_outside(&change)?);
      Ok(found)
   }

   /// The places outside the battle that name an entry; with a new name, they are changed too.
   pub(super) fn follow_outside(&self, change: &RenameChange<'_>) -> Outcome<Vec<String>> {
      let followers = self.rename_followers.borrow().clone();
      let mut found = follow_battle_rename(change)?;

      if let Some(plugins) = plugins::active() {
         found.extend(plugins.follow_rename(change)?);
      }

      for follower in followers {
         found.extend(follower(change)?);
      }

      Ok(found)
   }

   /// Renames an entry and everything that names it, inside a step of the battle. Gives the number of places.
   pub fn rename_entry(&self, kind: Kind, old: &str, new: &str) -> Outcome<usize> {
      let new = new.trim();

      if new.is_empty() {
         refuse!("names can't be empty");
      }

      if new == old {
         return Ok(0);
      }

      if self.has_entry(kind, new) {
         refuse!("there is already a {} {}", kind.singular(), repr_text(new));
      }

      self.entry(kind, old)?;
      let mut count = self.references(kind, old, Some(new))?.len();

      if !kind.is_in_logic() {
         let label = format!("Rename {}", kind.singular());
         count += self.follow_in_scenarios(kind.key(), old, new, &label)?.len();
      }

      self.amend_entry(kind, old, |entry| entry.set("name", new))?;
      Ok(count)
   }

   /// Removes an entry nothing names, inside a step of the battle.
   pub fn remove_entry(&self, kind: Kind, name: &str) -> Outcome<()> {
      self.entry(kind, name)?;
      let is_own_place = |place: &String| {
         kind == Kind::Types && (place == CHART_PLACE || TYPE_TABLES.contains(&place.as_str()))
      };
      let mut places = self.references(kind, name, None)?;
      places.retain(|place| !is_own_place(place));

      if !places.is_empty() {
         places.sort();
         places.dedup();
         places.truncate(REFERENCES_SHOWN);
         refuse!(
            "{} {} is still used by: {}",
            kind.singular(),
            repr_text(name),
            places.join(", ")
         );
      }

      let before = self.ruleset_problem();

      if kind == Kind::Types {
         self.structure().amend(|structure| {
            drop_type(structure, name);

            for key in TYPE_TABLES {
               structure.get_mut(key).and_then(|table| table.remove(name));
            }
         });
      }

      self.amend(kind.key(), |data| {
         let entries = data.list_or_new(kind.key());
         let index = entries.iter().position(|entry| entry.text("name") == Some(name));
         index.map(|index| entries.remove(index))
      });
      let what = format!("{} {}", kind.singular(), repr_text(name));
      self.check_ruleset_kept(&what, before.as_deref())
   }
}

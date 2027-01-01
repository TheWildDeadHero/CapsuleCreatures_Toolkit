//! Edits of the record's roles. A role battles need or something names is not removed; a new name follows into
//! everything that names the role.

use super::followers::{follow_resource_role, follow_role};
use super::generation::{Way, is_unstored_way};
use super::place_in;
use super::record::{
   COUNT_KEY, CUSTOM_KEY, DEFAULT_KEY, MOVE_SLOTS_KEY, ROLE_FIELDS, ROLE_KEY, ROLES_KEY, STORED_KEY,
   WIDTH_KEY, engine_roles, is_custom, is_stored, whole_in,
};
use super::species_fields::per_owner;
use crate::battle::project::BattleProject;
use crate::battle::renames::{REFERENCES_SHOWN, Renaming};
use crate::compilers::battle::common::is_lower_name;
use crate::compilers::battle::layout::{
   CountRule, MAX_CUSTOM_COUNT, MAX_CUSTOM_ROLES, MAX_ROLE_BITS, REQUIRED_ROLES, chosen_count_limit,
   chosen_width_limit, engine_role, highest, is_retired,
};
use crate::compilers::battle::progression::UNSTORED_KINDS;
use crate::error::Outcome;
use crate::json::{Json, JsonArray, repr_text};
use crate::refuse;

/// The lists of effect logic with the roles.
const ROLE_LISTS: [&str; 1] = ["roles"];

/// What edits of effect logic are called when they follow a role's name.
const RENAME_LABEL: &str = "Rename role";

/// A role of the game's own to add.
#[derive(Clone, Copy, Debug, Default)]
pub struct NewRole<'a> {
   /// Its name.
   pub name: &'a str,
   /// Bits of an element.
   pub width: i64,
   /// Its elements; else one.
   pub count: Option<i64>,
   /// What a new record has; else 0.
   pub default: Option<i64>,
   /// Its place, or the end.
   pub index: Option<i64>,
}

/// Writes the role of an entry out, when it is one of the engine's old ones.
fn write_out(entry: &mut Json) {
   let Some(role) = entry.as_text().and_then(engine_role) else {
      return;
   };
   let mut written = Json::object([(CUSTOM_KEY, role.name.into()), (WIDTH_KEY, role.width.into())]);

   if role.count != 1 {
      written.set(COUNT_KEY, role.count);
   }

   *entry = written;
}

/// Sets a field of an engine role; null puts the engine's own back.
fn set_engine_field(entry: &mut Json, name: &str, field: &str, value: &Json) -> Outcome<()> {
   let Some(role) = engine_role(name) else {
      refuse!("unknown role {}", repr_text(name));
   };

   if field == DEFAULT_KEY {
      refuse!(
         "{} is an engine role: only custom roles have a default here",
         repr_text(name)
      );
   }

   if !value.is_null() {
      let most = if field == WIDTH_KEY {
         chosen_width_limit(name)
      } else {
         chosen_count_limit(name)
      };
      let Some(most) = most else {
         if field == WIDTH_KEY {
            refuse!(
               "the width of role {} is fixed ({} bits)",
               repr_text(name),
               role.width
            );
         }

         let by = match role.rule {
            CountRule::Move => MOVE_SLOTS_KEY,
            CountRule::Stat => "the stats",
            _ => "1",
         };
         refuse!(
            "the count of role {} is fixed by the layout ({by})",
            repr_text(name)
         );
      };
      whole_in(value, 1, most, &format!("{name} {field}"))?;
   }

   if entry.as_object().is_none() {
      *entry = Json::object([(ROLE_KEY, name.into())]);
   }

   super::set_or_remove(entry, field, (!value.is_null()).then(|| value.clone()));
   let is_plain = entry
      .as_object()
      .is_some_and(|entry| entry.len() == 1 && entry.contains_key(ROLE_KEY));

   if is_plain {
      *entry = name.into();
   }

   Ok(())
}

/// Sets a field of a role of the game's own; null puts the usual value back.
fn set_custom_field(entry: &mut Json, field: &str, value: &Json) -> Outcome<()> {
   write_out(entry);

   match field {
      WIDTH_KEY => {
         if value.is_null() {
            refuse!("a custom role needs a width (1-{MAX_ROLE_BITS} bits)");
         }

         let width = whole_in(value, 1, MAX_ROLE_BITS, WIDTH_KEY)?;
         let default = entry.integer(DEFAULT_KEY).unwrap_or_default();

         if default > highest(width) {
            refuse!("the default {default} does not fit in {width} bits");
         }
      }
      COUNT_KEY if !value.is_null() => {
         whole_in(value, 1, MAX_CUSTOM_COUNT, COUNT_KEY)?;
      }
      DEFAULT_KEY if !value.is_null() => {
         let width = entry.integer(WIDTH_KEY).unwrap_or(MAX_ROLE_BITS);
         let most = highest(width.clamp(0, MAX_ROLE_BITS));
         whole_in(value, 0, most, DEFAULT_KEY)?;
      }
      _ => {}
   }

   super::set_or_remove(entry, field, (!value.is_null()).then(|| value.clone()));
   Ok(())
}

impl BattleProject {
   fn amend_roles<T>(&self, change: impl FnOnce(&mut JsonArray) -> T) -> T {
      self.amend_layout(|layout| change(layout.list_or_new(ROLES_KEY)))
   }

   fn checked_role_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if !is_lower_name(own) {
         refuse!(
            "a custom role's name is a lower-case identifier (got {})",
            repr_text(own)
         );
      }

      if engine_role(own).is_some() && !is_retired(own) {
         refuse!("{} is an engine role (add it as one)", repr_text(own));
      }

      if Some(own) != current && self.role_names().iter().any(|held| held == own) {
         refuse!("the record already holds a role {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   fn insert_role(&self, entry: Json, index: Option<i64>) -> Outcome<usize> {
      self.guarded_layout(|| {
         Ok(self.amend_roles(|roles| {
            let at = place_in(roles.len(), index);
            roles.insert(at, entry);
            at
         }))
      })
   }

   /// Adds one of the engine's roles, inside a step of the battle, with a width and count where they can be chosen.
   /// Gives its place.
   pub fn add_engine_role(
      &self,
      name: &str,
      index: Option<i64>,
      width: Option<i64>,
      count: Option<i64>,
   ) -> Outcome<usize> {
      if is_retired(name) {
         refuse!(
            "{} is a custom role now (add it as a custom role)",
            repr_text(name)
         );
      }

      if engine_role(name).is_none() {
         refuse!(
            "unknown engine role {} (engine roles: {})",
            repr_text(name),
            engine_roles().join(", ")
         );
      }

      if self.role_names().iter().any(|held| held == name) {
         refuse!("the record already holds {}", repr_text(name));
      }

      let at = self.insert_role(name.into(), index)?;

      for (field, value) in [(WIDTH_KEY, width), (COUNT_KEY, count)] {
         if let Some(value) = value {
            self.set_role(name, field, &value.into())?;
         }
      }

      Ok(at)
   }

   /// Adds a role of the game's own, inside a step of the battle. Gives its place.
   pub fn add_custom_role(&self, new: &NewRole<'_>) -> Outcome<usize> {
      let name = self.checked_role_name(new.name, None)?;
      let count = self
         .role_entries()
         .iter()
         .filter(|entry| is_custom(entry))
         .count();

      if count >= MAX_CUSTOM_ROLES {
         refuse!("at most {MAX_CUSTOM_ROLES} custom roles");
      }

      let width = whole_in(&new.width.into(), 1, MAX_ROLE_BITS, WIDTH_KEY)?;
      let mut entry = Json::object([(CUSTOM_KEY, name.into()), (WIDTH_KEY, width.into())]);

      for (field, value, lowest, most) in [
         (COUNT_KEY, new.count, 1, MAX_CUSTOM_COUNT),
         (DEFAULT_KEY, new.default, 0, highest(width)),
      ] {
         if let Some(value) = value {
            entry.set(field, whole_in(&value.into(), lowest, most, field)?);
         }
      }

      self.insert_role(entry, new.index)
   }

   /// What names a role besides the record itself, the resources and the generation.
   fn role_references(&self, name: &str) -> Outcome<Vec<String>> {
      let mut found = per_owner(&self.logic_references(&ROLE_LISTS, name, None, RENAME_LABEL)?);
      found.extend(self.with_both(false, |_, structure| {
         let mut renaming = Renaming {
            old: name,
            new: None,
            found: Vec::new(),
         };
         follow_role(structure, &mut renaming);
         renaming.found
      }));
      Ok(found)
   }

   /// Removes a role, inside a step of the battle; refused while something names it.
   pub fn remove_role(&self, name: &str) -> Outcome<()> {
      let place = self.role_place(name)?;

      if REQUIRED_ROLES.contains(&name) {
         refuse!("battles need the role {}", repr_text(name));
      }

      let held = self.with_both(false, |_, structure| {
         let mut renaming = Renaming {
            old: name,
            new: None,
            found: Vec::new(),
         };
         follow_resource_role(structure, &mut renaming);
         renaming.found
      });

      if !held.is_empty() {
         refuse!(
            "role {} holds {}: change that on the Resources page first",
            repr_text(name),
            held.join(", ")
         );
      }

      let mut users = self.role_references(name)?;

      if !users.is_empty() {
         users.truncate(REFERENCES_SHOWN);
         refuse!("role {} is still used by: {}", repr_text(name), users.join(", "));
      }

      let is_own = is_custom(&self.role_entries()[place]);
      self.drop_generation_role(name, is_own)?;
      self.guarded_layout(|| {
         self.amend_roles(|roles| roles.remove(place));
         Ok(())
      })?;
      self.drop_role_from_transfer(name);
      Ok(())
   }

   /// Moves a role to a place, inside a step of the battle; the end when the record has fewer. Tells whether it moved.
   pub fn move_role_to(&self, name: &str, index: i64) -> Outcome<bool> {
      let from = self.role_place(name)?;
      let to = place_in(self.role_entries().len() - 1, Some(index));

      if from == to {
         return Ok(false);
      }

      self.guarded_layout(|| {
         self.amend_roles(|roles| {
            let role = roles.remove(from);
            roles.insert(to, role);
         });
         Ok(true)
      })
   }

   /// Moves a role up or down, inside a step of the battle. Tells whether there was room.
   pub fn move_role(&self, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.role_place(name)?;

      match super::moved_place(from, distance, self.role_entries().len()) {
         Some(to) => self.move_role_to(name, to as i64),
         None => Ok(false),
      }
   }

   /// Renames a role of the game's own and what names it, inside a step of the battle. Tells whether the name is
   /// another one.
   pub fn rename_role(&self, old: &str, new: &str) -> Outcome<bool> {
      let place = self.role_place(old)?;

      if !is_custom(&self.role_entries()[place]) {
         refuse!("{} is an engine role: its name is fixed", repr_text(old));
      }

      let new = self.checked_role_name(new, Some(old))?;

      if new == old {
         return Ok(false);
      }

      let before = self.compile_record().ok();
      self.guarded_layout(|| {
         self.amend_roles(|roles| {
            write_out(&mut roles[place]);
            roles[place].set(CUSTOM_KEY, new.as_str());
         });
         self.with_both(true, |_, structure| {
            let mut renaming = Renaming {
               old,
               new: Some(&new),
               found: Vec::new(),
            };
            follow_resource_role(structure, &mut renaming);

            for (section, key) in [("recruit", "item_role"), ("transformation", "form_role")] {
               if let Some(section) = structure.get_mut(section) {
                  renaming.key(section, key, || key.to_string());
               }
            }

            follow_role(structure, &mut renaming);
         });
         Ok(())
      })?;
      self.rename_generation_role(old, &new, before.as_ref());
      self.logic_references(&ROLE_LISTS, old, Some(&new), RENAME_LABEL)?;
      Ok(true)
   }

   /// Sets one of [`ROLE_FIELDS`], inside a step of the battle; null puts the usual value back. Tells whether that
   /// changes the role.
   pub fn set_role(&self, name: &str, field: &str, value: &Json) -> Outcome<bool> {
      if !ROLE_FIELDS.contains(&field) {
         refuse!(
            "unknown role property {} (properties: {}; the name: rename)",
            repr_text(field),
            ROLE_FIELDS.join(", ")
         );
      }

      let place = self.role_place(name)?;
      let before = self.role_entries()[place].clone();
      let mut after = before.clone();
      self.guarded_layout(|| {
         if is_custom(&before) {
            set_custom_field(&mut after, field, value)?;
         } else {
            set_engine_field(&mut after, name, field, value)?;
         }

         self.amend_roles(|roles| roles[place] = after.clone());
         Ok(())
      })?;
      Ok(after != before)
   }

   /// Why a role cannot be computed on read: it needs exactly one entry of the generation that always gives the same.
   pub fn unstored_problem(&self, name: &str) -> Option<String> {
      let ways = self.generation_ways(name);

      if let [way] = ways[..]
         && is_unstored_way(way)
      {
         return None;
      }

      let words: Vec<&str> = ways.iter().map(|way| way.map_or("None", Way::key)).collect();
      Some(format!(
         "role {} is computed on read when unstored: give it exactly one {} generation entry first (Progression page; \
          it has {})",
         repr_text(name),
         UNSTORED_KINDS.join(" or "),
         super::listed(&words)
      ))
   }

   /// Sets whether the record holds a role of the game's own or computes it on read, inside a step of the battle.
   /// Tells whether that changes it.
   pub fn set_role_stored(&self, name: &str, is_wanted: bool) -> Outcome<bool> {
      let place = self.role_place(name)?;
      let entry = self.role_entries()[place].clone();

      if !is_custom(&entry) {
         refuse!(
            "{} is an engine role: the record always holds it",
            repr_text(name)
         );
      }

      if is_stored(&entry) == is_wanted {
         return Ok(false);
      }

      if let Some(problem) = self.unstored_problem(name).filter(|_| !is_wanted) {
         refuse!("{problem}");
      }

      let was_generation_fine = self.check_generation().is_ok();
      self.guarded_layout(|| {
         self.amend_roles(|roles| {
            write_out(&mut roles[place]);
            super::set_or_remove(&mut roles[place], STORED_KEY, (!is_wanted).then(|| false.into()));
         });
         Ok(())
      })?;

      if was_generation_fine {
         self.check_generation()?;
      }

      Ok(true)
   }
}

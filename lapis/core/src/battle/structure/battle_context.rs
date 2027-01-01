//! The battle's context: the names effect logic compares what a battle is about with. A name that gets another one is
//! renamed in the logic and in the game's other data too.

use std::path::Path;

use super::species_fields::per_owner;
use super::{comma_words, listed};
use crate::battle::project::BattleProject;
use crate::battle::renames::RenameChange;
use crate::compilers::battle::context::{
   BATTLE_KINDS, CONTEXT_KEY, ENCOUNTER_METHODS, LISTS, MAP_KINDS, TIMES_OF_DAY,
};
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, plain, repr_text};
use crate::refuse;

/// The lists that are the world's, in its order.
pub const WORLD_LISTS: [&str; 2] = [ENCOUNTER_METHODS, MAP_KINDS];

/// The most places a refusal names.
const USES_SHOWN: usize = 5;

/// What effect logic reads that is compared with a list's names.
pub fn context_read(list: &str) -> &'static str {
   match list {
      ENCOUNTER_METHODS => "field.encounter_method",
      MAP_KINDS => "field.map_kind",
      BATTLE_KINDS => "field.battle_kind",
      _ => "field.time_of_day",
   }
}

fn check_list(list: &str) -> Outcome<()> {
   if !LISTS.contains(&list) {
      refuse!(
         "no battle context list {} (lists: {})",
         repr_text(list),
         LISTS.join(", ")
      );
   }

   Ok(())
}

/// The rename a new list makes of an old one: one name changed in its place, the others kept.
pub fn renamed_pair(before: &[String], after: &[String]) -> Option<(String, String)> {
   if before.len() != after.len() {
      return None;
   }

   let mut changed = before.iter().zip(after).filter(|(old, new)| old != new);
   let (old, new) = changed.next().filter(|_| changed.next().is_none())?;
   let is_rename = !after.contains(old) && !before.contains(new);
   is_rename.then(|| (old.clone(), new.clone()))
}

/// The names of a list written with commas between them.
pub fn context_names(text: &str) -> Vec<String> {
   comma_words(text)
}

/// A world's encounter methods and map kinds, one list for each of [`WORLD_LISTS`].
fn world_lists(world: &Json) -> [Vec<String>; 2] {
   let methods = world.entries(ENCOUNTER_METHODS).iter();
   let kinds = world.entries(MAP_KINDS).iter();
   [
      methods
         .filter_map(|method| method.get("name").map(plain))
         .collect(),
      kinds
         .filter_map(|kind| kind.as_text().map(str::to_string))
         .collect(),
   ]
}

/// Reads a world's manifest, only to look at its names.
pub fn read_world(path: &Path) -> Outcome<Json> {
   let shown = path.display();
   let text = std::fs::read_to_string(path)
      .map_err(|problem| StudioError::new(format!("{shown}: {}", system_message(&problem, path))))?;
   let world = json::parse(&text).map_err(|problem| StudioError::new(format!("{shown}: {problem}")))?;

   if world.as_object().is_none() {
      refuse!("{shown}: not a world manifest");
   }

   Ok(world)
}

impl BattleProject {
   /// The names of a list as the engine reads them: the times of day come from the transformation when the battle
   /// lists none.
   pub fn context_list(&self, list: &str) -> Outcome<Vec<String>> {
      check_list(list)?;
      Ok(self.logic_names(list))
   }

   /// Whether the battle writes a list.
   pub fn has_context_list(&self, list: &str) -> bool {
      self.value(CONTEXT_KEY).is_some_and(|context| context.has(list))
   }

   /// The places that name something of a list; with a new name, they are changed too.
   fn follow_context(&self, list: &str, old: &str, new: Option<&str>, label: &str) -> Outcome<Vec<String>> {
      let mut found = self.logic_references(&[list], old, new, label)?;
      found.extend(self.follow_outside(&RenameChange {
         project: self,
         list,
         old,
         new,
         label,
      })?);
      Ok(found)
   }

   /// Where a list's name is used.
   pub fn context_uses(&self, list: &str, name: &str) -> Outcome<Vec<String>> {
      check_list(list)?;
      self.follow_context(list, name, None, "")
   }

   /// What a list holds after it was taken out.
   fn context_default(&self, list: &str) -> Vec<String> {
      let transformation = self.value("transformation");
      let values = transformation
         .iter()
         .filter(|_| list == TIMES_OF_DAY)
         .flat_map(|own| own.entries("context_values"));
      let mut periods = values.filter(|value| value.text("name") == Some("time_of_day"));
      let periods = periods.find_map(|value| value.list("values"));
      periods.into_iter().flatten().map(plain).collect()
   }

   /// Sets a list's names, or takes the list out, inside a step of the battle. One name changed in its place is a
   /// rename: what names it follows, and the places are given back. A name that is used cannot be taken out.
   pub fn set_context_list(&self, list: &str, names: Option<&[String]>) -> Outcome<Vec<String>> {
      let before = self.context_list(list)?;
      let after = names.map_or_else(|| self.context_default(list), <[String]>::to_vec);
      let pair = renamed_pair(&before, &after);
      let is_renamed = |name: &String| pair.as_ref().is_some_and(|(old, _)| old == name);

      for name in before
         .iter()
         .filter(|name| !after.contains(name) && !is_renamed(name))
      {
         let uses = self.context_uses(list, name)?;

         if !uses.is_empty() {
            let mut owners = per_owner(&uses);
            owners.truncate(USES_SHOWN);
            refuse!(
               "{list} {} is still used by: {} (rename it in its place instead, or change what uses it first)",
               repr_text(name),
               owners.join(", ")
            );
         }
      }

      self.guarded(|| {
         let followed = match &pair {
            Some((old, new)) => self.follow_context(list, old, Some(new), &format!("Rename {list} {old}"))?,
            None => Vec::new(),
         };
         self.amend(CONTEXT_KEY, |data| {
            let context = data.object_or_new(CONTEXT_KEY);

            match names {
               Some(names) => context.set(list, Json::array(names.iter().map(String::as_str))),
               None => {
                  context.remove(list);
               }
            }

            if context.as_object().is_none_or(|context| context.is_empty()) {
               data.remove(CONTEXT_KEY);
            }
         });
         Ok(followed)
      })
   }

   /// Renames something of a list in its place, inside a step of the battle. Gives the places that followed.
   pub fn rename_in_context(&self, list: &str, old: &str, new: &str) -> Outcome<Vec<String>> {
      let now = self.context_list(list)?;
      let new = new.trim();

      if !now.iter().any(|name| name == old) {
         refuse!("{list} has no {} (names: {})", repr_text(old), listed(&now));
      }

      if new.is_empty() {
         refuse!("names can't be empty");
      }

      if new == old {
         return Ok(Vec::new());
      }

      if now.iter().any(|name| name == new) {
         refuse!("{list} already has {}", repr_text(new));
      }

      let renamed = now.iter().map(|name| if name == old { new } else { name });
      let renamed: Vec<String> = renamed.map(str::to_string).collect();
      self.set_context_list(list, Some(&renamed))
   }

   /// Takes a world's encounter methods and map kinds over. Gives the lists that changed.
   pub fn context_from_world(&self, world: &Json) -> Outcome<Vec<&'static str>> {
      let mut changed = Vec::new();

      for (list, wanted) in WORLD_LISTS.into_iter().zip(world_lists(world)) {
         let wanted = Some(wanted).filter(|names| !names.is_empty());
         let value = wanted
            .as_ref()
            .map(|names| Json::array(names.iter().map(String::as_str)));
         let is_same = {
            let context = self.value(CONTEXT_KEY);
            context.as_ref().and_then(|context| context.given(list)) == value.as_ref()
         };

         if !is_same {
            self.set_context_list(list, wanted.as_deref())?;
            changed.push(list);
         }
      }

      Ok(changed)
   }

   /// Where the lists that are the world's differ from a world.
   pub fn context_problems(&self, world: &Json) -> Vec<String> {
      let mut problems = Vec::new();

      for (list, wanted) in WORLD_LISTS.into_iter().zip(world_lists(world)) {
         let own = self.logic_names(list);

         if !own.is_empty() && own != wanted {
            problems.push(format!(
               "{list}: {} (the world's: {})",
               own.join(", "),
               listed(&wanted)
            ));
         }
      }

      problems
   }

   /// The lists as text.
   pub fn context_lines(&self) -> Vec<String> {
      let line = |list: &str| {
         let names = self.logic_names(list);
         let is_default = list == TIMES_OF_DAY && !self.has_context_list(list) && !names.is_empty();
         let note = if is_default { " (the transformation's)" } else { "" };
         format!("{list} ({}): {}{note}", context_read(list), listed(&names))
      };
      LISTS.into_iter().map(line).collect()
   }
}

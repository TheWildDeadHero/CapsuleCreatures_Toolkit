//! Changes of what the engine computes for a bestiary.

use super::research::{COUNTER_KEY, LEVELS_KEY, TASKS_KEY, tasks_mut};
use super::reveal::{PARAMETER_KEY, RULES_KEY, SHOWN_KEY, WHEN_KEY};
use super::values::{drop_values, rename_values};
use super::{Bestiary, ItemKind, RESEARCH_KIND, REVEAL_KIND, clean, drop_from, rename_in};
use crate::compilers::bestiary::reveal::RESEARCH_LEVEL;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The rules of every reveal function.
fn rules_mut(data: &mut Json) -> impl Iterator<Item = &mut Vec<Json>> {
   let functions = data.list_mut("functions").into_iter().flatten();
   functions
      .filter(|function| function.text("kind") == Some(REVEAL_KIND))
      .filter_map(|function| function.list_mut(RULES_KEY))
}

/// Makes the reveal rules and the research tasks follow a renamed parameter or function.
pub(super) fn rename_subject(data: &mut Json, old: &str, new: &str) {
   for rule in rules_mut(data).flatten() {
      rename_in(rule.list_mut(SHOWN_KEY), old, new);
      let conditions = match rule.get_mut(WHEN_KEY) {
         Some(Json::Array(conditions)) => conditions.as_mut_slice(),
         Some(condition) => std::slice::from_mut(condition),
         None => continue,
      };

      for condition in conditions {
         if condition.text(PARAMETER_KEY) == Some(old) {
            condition.set(PARAMETER_KEY, new);
         }

         if condition.has(RESEARCH_LEVEL) && condition.text(RESEARCH_KIND) == Some(old) {
            condition.set(RESEARCH_KIND, new);
         }
      }
   }

   for task in tasks_mut(data) {
      if task.text(COUNTER_KEY) == Some(old) {
         task.set(COUNTER_KEY, new);
      }
   }
}

/// Takes a removed parameter or function out of the reveal rules; one that shows nothing any more goes. Conditions
/// that count with it stay, so the compiler refuses to remove it.
pub(super) fn drop_subject(data: &mut Json, name: &str) {
   for rules in rules_mut(data) {
      rules.retain_mut(|rule| {
         let shown = rule.list_mut(SHOWN_KEY);

         if !shown
            .as_ref()
            .is_some_and(|shown| shown.iter().any(|own| own.as_text() == Some(name)))
         {
            return true;
         }

         drop_from(shown, name);
         !rule.entries(SHOWN_KEY).is_empty()
      });
   }
}

impl Bestiary {
   /// Adds a function the engine computes.
   pub fn add_function(&self, name: &str, kind: &str) -> Outcome<()> {
      let name = clean(name, "function")?;
      let mut function = Json::object([("name", name.as_str().into()), ("kind", kind.into())]);
      let lists: &[&str] = match kind {
         REVEAL_KIND => &[RULES_KEY],
         RESEARCH_KIND => &[TASKS_KEY, LEVELS_KEY],
         _ => &[],
      };

      for list in lists {
         function.set(list, Vec::new());
      }

      self.change(&format!("Add function {name}"), |data| {
         data.list_or_new("functions").push(function);
         Ok(())
      })
   }

   fn check_function(&self, name: &str) -> Outcome<()> {
      if !self.has(ItemKind::Function, name) {
         refuse!("no function {}", repr_text(name));
      }

      Ok(())
   }

   /// Removes a function with the entries' changes of it. Gives how many there were.
   pub fn remove_function(&self, name: &str) -> Outcome<usize> {
      self.check_function(name)?;
      self.change(&format!("Remove function {name}"), |data| {
         data
            .list_or_new("functions")
            .retain(|own| own.text("name") != Some(name));
         drop_subject(data, name);
         Ok(drop_values(data, name))
      })
   }

   /// Renames a function, which the entries' changes of it follow. Gives how many did.
   pub fn rename_function(&self, old: &str, new: &str) -> Outcome<usize> {
      let new = clean(new, "function")?;
      self.check_function(old)?;
      self.change(&format!("Rename function {old}"), |data| {
         ItemKind::Function.item(data, old)?.set("name", new.as_str());
         rename_subject(data, old, &new);
         Ok(rename_values(data, old, &new))
      })
   }
}

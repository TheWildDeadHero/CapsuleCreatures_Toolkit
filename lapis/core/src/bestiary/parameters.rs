//! Changes of the parameters every entry has.

use super::functions::{drop_subject, rename_subject};
use super::reading::ItemKind;
use super::values::{drop_values, rename_values};
use super::{Bestiary, KINDS, already, clean, insertion};
use crate::compilers::bestiary::parameters::parameter_keys;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The keys every parameter has; the others are its settings.
pub const DECLARATION_KEYS: [&str; 2] = ["name", "kind"];

/// The setting another kind keeps: the others mean something else there.
const KEPT_SETTING: &str = "storage";

/// Settings of a parameter. One without a value goes back to its default.
pub type Settings = Vec<(String, Option<Json>)>;

/// The settings a kind of parameter has, sorted.
pub fn setting_keys(kind: &str) -> Outcome<Vec<&'static str>> {
   if !KINDS.contains(&kind) {
      refuse!(
         "unknown parameter kind {} (kinds: {})",
         repr_text(kind),
         KINDS.join(", ")
      );
   }

   let mut keys = parameter_keys(kind).to_vec();
   keys.retain(|key| !DECLARATION_KEYS.contains(key));
   Ok(keys)
}

/// Refuses settings a kind does not have.
fn check<'a>(kind: &str, given: impl Iterator<Item = &'a str>) -> Outcome<()> {
   let allowed = setting_keys(kind)?;
   let mut unknown: Vec<&str> = given.filter(|key| !allowed.contains(key)).collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "a {kind} parameter has no {} (it takes: {})",
         unknown.join(", "),
         allowed.join(", ")
      );
   }

   Ok(())
}

impl Bestiary {
   /// Adds a parameter every entry has.
   pub fn add_parameter(&self, name: &str, kind: &str, settings: Settings, at: Option<i64>) -> Outcome<()> {
      let name = clean(name, "parameter")?;

      if self.has(ItemKind::Parameter, &name) {
         return already("a parameter", &name);
      }

      check(kind, settings.iter().map(|(key, _)| key.as_str()))?;
      let mut parameter = Json::object([("name", name.as_str().into()), ("kind", kind.into())]);

      for (key, value) in settings {
         parameter.set(&key, value);
      }

      self.change(&format!("Add parameter {name}"), |data| {
         let parameters = data.list_or_new("parameters");
         parameters.insert(insertion(parameters.len(), at), parameter);
         Ok(())
      })
   }

   /// Removes a parameter with its values. Gives how many there were.
   pub fn remove_parameter(&self, name: &str) -> Outcome<usize> {
      self.item(ItemKind::Parameter, name)?;
      self.change(&format!("Remove parameter {name}"), |data| {
         data
            .list_or_new("parameters")
            .retain(|own| own.text("name") != Some(name));
         drop_subject(data, name);
         Ok(drop_values(data, name))
      })
   }

   /// Renames a parameter, which its values, the reveal rules and the research tasks follow. Gives how many values
   /// did.
   pub fn rename_parameter(&self, old: &str, new: &str) -> Outcome<usize> {
      let new = clean(new, "parameter")?;
      self.item(ItemKind::Parameter, old)?;

      if new == old {
         return Ok(0);
      }

      if self.has(ItemKind::Parameter, &new) {
         return already("a parameter", &new);
      }

      self.change(&format!("Rename parameter {old}"), |data| {
         ItemKind::Parameter.item(data, old)?.set("name", new.as_str());
         rename_subject(data, old, &new);
         Ok(rename_values(data, old, &new))
      })
   }

   /// Moves a parameter up or down. Gives its place.
   pub fn move_parameter(&self, name: &str, by: i64) -> Outcome<usize> {
      self.move_item(ItemKind::Parameter, name, by)
   }

   /// Changes a parameter's kind or settings. Another kind starts from its own defaults. Values that do not fit any
   /// more refuse the change, unless they are dropped first. Gives how many were.
   pub fn set_parameter(
      &self,
      name: &str,
      kind: Option<&str>,
      settings: Settings,
      drops_values: bool,
   ) -> Outcome<usize> {
      let parameter = self.item(ItemKind::Parameter, name)?;
      let own = parameter.text("kind").unwrap_or("None").to_string();
      let kind = kind.filter(|kind| !kind.is_empty()).unwrap_or(&own);
      let given = settings.iter().filter(|(_, value)| value.is_some());
      check(kind, given.map(|(key, _)| key.as_str()))?;
      self.change(&format!("Parameter {name}"), |data| {
         let parameter = ItemKind::Parameter.item(data, name)?;

         if kind != own {
            if let Some(keys) = parameter.as_object_mut() {
               keys.retain(|key, _| DECLARATION_KEYS.contains(&key.as_str()) || key == KEPT_SETTING);
            }

            parameter.set("kind", kind);
         }

         for (key, value) in settings {
            match value {
               Some(value) => parameter.set(&key, value),
               None => {
                  parameter.remove(&key);
               }
            }
         }

         Ok(if drops_values { drop_values(data, name) } else { 0 })
      })
   }
}

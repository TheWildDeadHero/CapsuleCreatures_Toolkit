//! Changes of the entries' values.

use super::reading::ItemKind;
use super::value_text::format_value;
use super::{Bestiary, rename_key};
use crate::error::Outcome;
use crate::json::Json;

/// Drops an entry's values when none are left.
pub(super) fn tidy(data: &mut Json, entry: &str) {
   let values = data.object_or_new("values");

   if values
      .get(entry)
      .and_then(Json::as_object)
      .is_some_and(|given| given.is_empty())
   {
      values.remove(entry);
   }
}

/// Drops every entry's value of a parameter or function. Gives how many there were.
pub(super) fn drop_values(data: &mut Json, name: &str) -> usize {
   let mut count = 0;

   if let Some(values) = data.object_or_new("values").as_object_mut() {
      for given in values.values_mut() {
         count += usize::from(given.remove(name).is_some());
      }

      values.retain(|_, given| given.as_object().is_none_or(|given| !given.is_empty()));
   }

   count
}

/// Renames a parameter or function in every entry's values. Gives how many have it.
pub(super) fn rename_values(data: &mut Json, old: &str, new: &str) -> usize {
   let values = data.object_or_new("values").as_object_mut();
   let given = values.into_iter().flat_map(|values| values.values_mut());
   given.map(|given| usize::from(rename_key(given, old, new))).sum()
}

impl Bestiary {
   /// Sets an entry's value; without one the entry leaves it out and has the default.
   pub fn set_value(&self, entry: &str, parameter: &str, value: Option<&Json>) -> Outcome<()> {
      self.item(ItemKind::Entry, entry)?;
      self.item(ItemKind::Parameter, parameter)?;
      self.change(&format!("{entry} {parameter}"), |data| {
         let values = data.object_or_new("values");

         match value.filter(|value| !value.is_null()) {
            Some(value) => values.object_or_new(entry).set(parameter, value.clone()),
            None => {
               if let Some(given) = values.get_mut(entry) {
                  given.remove(parameter);
                  tidy(data, entry);
               }
            }
         }

         Ok(())
      })
   }

   /// An entry's value as tables show it: the one it gives, else the default in brackets.
   pub fn shown_value(&self, entry: &str, parameter: &str) -> Outcome<String> {
      let parameter_data = self.item(ItemKind::Parameter, parameter)?;
      Ok(shown(&parameter_data, self.value(entry, parameter).as_ref()))
   }

   /// An entry's values of some parameters, as tables show them.
   pub fn shown_values(&self, entry: &str, parameters: &[Json]) -> Vec<String> {
      let data = self.document().data();
      let given = data.get("values").and_then(|values| values.get(entry));
      let value = |own: &Json| {
         let value = given.and_then(|given| given.given(own.text("name")?));
         shown(own, value)
      };
      parameters.iter().map(value).collect()
   }
}

/// A value as tables show it: the given one, else the parameter's default in brackets.
pub(super) fn shown(parameter: &Json, given: Option<&Json>) -> String {
   match (given, parameter.given("default")) {
      (Some(_), _) => format_value(parameter, given),
      (None, Some(default)) => format!("({})", format_value(parameter, Some(default))),
      (None, None) => String::new(),
   }
}

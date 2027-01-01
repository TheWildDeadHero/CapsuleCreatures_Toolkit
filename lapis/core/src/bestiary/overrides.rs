//! An entry's own changes of its computed habitat.

use super::reading::ItemKind;
use super::values::tidy;
use super::{Bestiary, HABITAT_KIND};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain};

/// The areas an entry adds to its habitat.
pub(super) const ADD_KEY: &str = "add";

/// The areas it takes out.
pub(super) const REMOVE_KEY: &str = "remove";

/// Whether it hides the habitat.
const HIDDEN_KEY: &str = "hidden";

/// An entry's changes of its habitat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Override {
   /// Areas it adds: gifts, events, roaming.
   pub added: Vec<String>,
   /// Areas it takes out.
   pub removed: Vec<String>,
   /// Whether the game shows the habitat as unknown.
   pub is_hidden: bool,
}

/// What to change of an entry's changes of its habitat.
#[derive(Clone, Copy, Debug, Default)]
pub struct OverrideChange<'a> {
   /// Areas to add.
   pub add: &'a [String],
   /// Areas to take out.
   pub remove: &'a [String],
   /// Areas to leave as computed.
   pub clear: &'a [String],
   /// Whether to hide it.
   pub hide: Option<bool>,
}

/// Drops what says nothing: empty lists, hidden that is false, and the changes when nothing is left.
pub(super) fn tidy_override(data: &mut Json, entry: &str, habitat: &str) {
   let given = data.object_or_new("values").get_mut(entry);

   if let Some(given) = given
      && let Some(own) = given.get_mut(habitat)
   {
      for key in [ADD_KEY, REMOVE_KEY] {
         if own.get(key).is_some_and(|areas| !areas.is_true()) {
            own.remove(key);
         }
      }

      if own.get(HIDDEN_KEY).and_then(Json::as_bool) == Some(false) {
         own.remove(HIDDEN_KEY);
      }

      if !own.is_true() {
         given.remove(habitat);
      }
   }

   tidy(data, entry);
}

impl Bestiary {
   /// The habitat function's name; refused when there is none.
   pub(super) fn needed_habitat(&self) -> Outcome<String> {
      self.function_name(HABITAT_KIND).ok_or_else(|| {
         StudioError::new(
            "the bestiary declares no habitat function (`bestiary PROJECT function add habitat`)",
         )
      })
   }

   /// An entry's changes of its habitat.
   pub fn habitat_override(&self, entry: &str) -> Outcome<Override> {
      let own = self
         .value(entry, &self.needed_habitat()?)
         .unwrap_or_else(|| Json::object([]));
      let areas = |key: &str| own.entries(key).iter().map(plain).collect();
      Ok(Override {
         added: areas(ADD_KEY),
         removed: areas(REMOVE_KEY),
         is_hidden: own.get(HIDDEN_KEY).is_some_and(Json::is_true),
      })
   }

   /// Changes an entry's changes of its habitat. An area is added or taken out, not both.
   pub fn set_override(&self, entry: &str, change: OverrideChange<'_>) -> Outcome<Override> {
      let habitat = self.needed_habitat()?;
      self.item(ItemKind::Entry, entry)?;
      let mut own = self.habitat_override(entry)?;

      for area in change.add.iter().chain(change.remove).chain(change.clear) {
         self.item(ItemKind::Area, area)?;
      }

      for area in change.add {
         own.removed.retain(|known| known != area);

         if !own.added.contains(area) {
            own.added.push(area.clone());
         }
      }

      for area in change.remove {
         own.added.retain(|known| known != area);

         if !own.removed.contains(area) {
            own.removed.push(area.clone());
         }
      }

      for area in change.clear {
         own.added.retain(|known| known != area);
         own.removed.retain(|known| known != area);
      }

      own.is_hidden = change.hide.unwrap_or(own.is_hidden);
      let value = Json::object([
         (ADD_KEY, Json::array(own.added)),
         (REMOVE_KEY, Json::array(own.removed)),
         (HIDDEN_KEY, own.is_hidden.into()),
      ]);
      self.change(&format!("{entry} habitat"), |data| {
         data
            .object_or_new("values")
            .object_or_new(entry)
            .set(&habitat, value);
         tidy_override(data, entry, &habitat);
         Ok(())
      })?;
      self.habitat_override(entry)
   }
}

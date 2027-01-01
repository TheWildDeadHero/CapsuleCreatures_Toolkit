//! The list of the assets of a kind, with the buttons to make, rename and delete one.

use super::desk::{Desk, asset_list, buttons, keys_of, still_there};
use crate::assets::{AssetFiles, manifest};
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::form::{Element, Input, Kind};
use crate::studio::page::Answer;

const LIST: &str = "keys";
const NEW: &str = "new";
const RENAME: &str = "rename";
const DELETE: &str = "delete";

/// The list and what is chosen in it.
pub struct AssetKeys {
   /// The kind of the assets.
   kind: &'static str,
   /// What one is called in labels: "door".
   noun: &'static str,
   /// The key offered for a new one.
   first_key: &'static str,
   /// The key chosen.
   pub key: Option<String>,
}

impl AssetKeys {
   /// A list of the assets of a kind.
   pub fn new(kind: &'static str, noun: &'static str, first_key: &'static str) -> Self {
      Self {
         kind,
         noun,
         first_key,
         key: None,
      }
   }

   /// Chooses another asset when the chosen one is gone.
   pub fn refresh(&mut self, desk: &Desk) {
      let keys = keys_of(&desk.session, self.kind);
      self.key = still_there(self.key.as_deref(), &keys);
   }

   /// The chosen asset.
   pub fn asset(&self, desk: &Desk) -> Option<Json> {
      let data = desk.session.document.data();
      manifest::find(&data, self.key.as_deref()?).cloned()
   }

   /// The list under a heading, with its buttons.
   pub fn form(&self, desk: &Desk, heading: &str, new_tip: &str) -> Element {
      let keys = keys_of(&desk.session, self.kind);
      Element::group(
         Kind::Column,
         "keys_pane",
         vec![
            Element::heading("keys_heading", heading),
            asset_list(LIST, self.key.as_deref(), &keys, &desk.session),
            buttons(
               "keys_buttons",
               [
                  (NEW, "New...", new_tip),
                  (RENAME, "Rename...", ""),
                  (DELETE, "Delete", ""),
               ],
            ),
         ],
      )
   }

   /// Takes what the user did with the list or its buttons. Tells whether it was for them.
   pub fn input(&mut self, desk: &mut Desk, id: &str, input: &Input) -> bool {
      match (id, self.key.clone()) {
         (LIST, _) => self.key = input.text().map(str::to_string),
         (NEW, _) => desk.ask_key(NEW, &format!("New {}", self.noun), self.first_key),
         (RENAME, Some(key)) => desk.ask_key(RENAME, &format!("Rename {}", self.noun), &key),
         (DELETE, Some(key)) => {
            let label = format!("Delete {}", self.noun);

            if desk
               .edit(&label, |data, _| manifest::remove(data, &key))
               .is_some()
            {
               self.key = None;
            }
         }
         (RENAME | DELETE, None) => {}
         _ => return false,
      }

      true
   }

   /// Takes the answer to a question of the list; `make` adds a new asset. Tells whether it was one.
   pub fn answer(
      &mut self,
      desk: &mut Desk,
      id: &str,
      answer: &Answer,
      make: impl FnOnce(&mut Json, &AssetFiles, &str) -> Outcome<()>,
   ) -> bool {
      if !matches!(id, NEW | RENAME) {
         return false;
      }

      let Some(new) = answer.name("key") else {
         return true;
      };
      let is_done = match (id, self.key.clone()) {
         (NEW, _) => desk
            .edit(&format!("New {}", self.noun), |data, files| {
               make(data, files, new)
            })
            .is_some(),
         (_, Some(old)) => desk.rename(&format!("Rename {}", self.noun), &old, new),
         _ => false,
      };

      if is_done {
         self.key = Some(new.to_string());
      }

      true
   }
}

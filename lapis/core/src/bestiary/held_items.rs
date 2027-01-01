//! The items an entry's species may hold when nobody owns it.

use super::{Bestiary, ItemKind};
use crate::compilers::bestiary::held_items::chance_text;
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// The name of a held items function the page adds.
pub const DEFAULT_HELD_ITEMS: &str = "held_items";

/// An item an entry's species may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldItem {
   /// Its name.
   pub item: String,
   /// Its chance: "50%", "1/3".
   pub chance: String,
   /// Its share of the draw.
   pub share: i64,
   /// The outcomes of the draw.
   pub outcomes: i64,
}

impl Bestiary {
   /// An entry's place in the compiled bestiary.
   pub(super) fn entry_place(&self, key: &str) -> Outcome<usize> {
      match ItemKind::Entry.place(&self.document().data(), key) {
         Some(at) => Ok(at),
         None => refuse!("no entry {}", repr_text(key)),
      }
   }

   /// What an entry's species may hold; nothing when the bestiary does not compile or has no such function.
   pub fn held_items(&self, key: &str) -> Outcome<Option<Vec<HeldItem>>> {
      let Some(held) = self.compile().ok().and_then(|made| made.held_items.clone()) else {
         return Ok(None);
      };
      let own = held.entries[self.entry_place(key)?].iter();
      let shown = own.map(|own| HeldItem {
         item: held.items[own.item].clone(),
         chance: chance_text(own.chance),
         share: own.share,
         outcomes: held.outcomes,
      });
      Ok(Some(shown.collect()))
   }
}

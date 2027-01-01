//! The kinds of entries of a battle: the lists a game's content is made of.

use crate::error::{Outcome, StudioError};
use crate::json::repr_text;

/// A kind of entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
   /// Types.
   Types,
   /// Move categories.
   Categories,
   /// Moves.
   Moves,
   /// Species.
   Species,
   /// Parties.
   Parties,
   /// Presenters.
   Presenters,
   /// Passives.
   Passives,
   /// Items.
   Items,
   /// Statuses.
   Statuses,
   /// Weathers.
   Weathers,
   /// Traits.
   Traits,
   /// Formats.
   Formats,
}

impl Kind {
   /// Every kind, in the editors' order.
   pub const ALL: [Self; 12] = [
      Self::Types,
      Self::Categories,
      Self::Moves,
      Self::Species,
      Self::Parties,
      Self::Presenters,
      Self::Passives,
      Self::Items,
      Self::Statuses,
      Self::Weathers,
      Self::Traits,
      Self::Formats,
   ];

   /// Its list's key in the manifests.
   pub fn key(self) -> &'static str {
      match self {
         Self::Types => "types",
         Self::Categories => "categories",
         Self::Moves => "moves",
         Self::Species => "species",
         Self::Parties => "parties",
         Self::Presenters => "presenters",
         Self::Passives => "passives",
         Self::Items => "items",
         Self::Statuses => "statuses",
         Self::Weathers => "weathers",
         Self::Traits => "traits",
         Self::Formats => "formats",
      }
   }

   /// The word for one entry; also the concept its game word has among the terms.
   pub fn singular(self) -> &'static str {
      match self {
         Self::Types => "type",
         Self::Categories => "category",
         Self::Moves => "move",
         Self::Species => "species",
         Self::Parties => "party",
         Self::Presenters => "presenter",
         Self::Passives => "passive",
         Self::Items => "item",
         Self::Statuses => "status",
         Self::Weathers => "weather",
         Self::Traits => "trait",
         Self::Formats => "format",
      }
   }

   /// The kind with a key.
   pub fn from_key(key: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|kind| kind.key() == key)
   }

   /// The kind the user named by its key.
   pub fn named(key: &str) -> Outcome<Self> {
      Self::from_key(key).ok_or_else(|| {
         let known = Self::ALL.map(Self::key).join(", ");
         StudioError::new(format!("unknown kind {} (kinds: {known})", repr_text(key)))
      })
   }

   /// Whether effect logic names entries of the kind.
   pub fn is_in_logic(self) -> bool {
      !matches!(
         self,
         Self::Parties | Self::Presenters | Self::Traits | Self::Formats
      )
   }
}

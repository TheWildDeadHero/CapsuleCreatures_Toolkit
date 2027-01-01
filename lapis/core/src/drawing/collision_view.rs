//! The collision view: which cells stop a walker, and which do something to them.

use super::map_picture::Tint;
use crate::compilers::world::rules::Behavior;
use crate::worlds::AttributeField;

/// Movement mode 0, on foot, among the modes that may enter.
const ON_FOOT: i64 = 1;

/// What the collision view says about a cell, for a walker on foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionKind {
   /// Its collision blocks.
   Blocked,
   /// Its behavior lets nobody in on foot.
   NotWalkable,
   /// Its behavior moves the walker (a slide, a ledge, a push).
   Moves,
   /// Wild encounters happen on it.
   Encounter,
}

impl CollisionKind {
   /// What a compiled attribute cell is.
   pub fn of(behaviors: &[Behavior], cell: u32) -> Option<Self> {
      let cell = i64::from(cell);

      if AttributeField::Collision.get(cell) != 0 {
         return Some(Self::Blocked);
      }

      if let Some(behavior) = behaviors.get(AttributeField::Behavior.get(cell) as usize) {
         if behavior.passable & ON_FOOT == 0 {
            return Some(Self::NotWalkable);
         }

         if behavior.kind != 0 {
            return Some(Self::Moves);
         }
      }

      (AttributeField::Encounter.get(cell) != 0).then_some(Self::Encounter)
   }

   /// The tint it is shown with.
   pub const fn tint(self) -> Tint {
      let (rgb, alpha) = match self {
         Self::Blocked => ([248, 32, 32], 150),
         Self::NotWalkable => ([48, 80, 248], 150),
         Self::Moves => ([248, 224, 0], 150),
         Self::Encounter => ([32, 224, 64], 120),
      };
      Tint { rgb, alpha }
   }
}

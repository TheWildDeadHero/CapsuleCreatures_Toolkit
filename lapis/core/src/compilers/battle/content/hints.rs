//! What a move's effect logic does, as far as the engine shows and weighs it.

use crate::compilers::battle::common::Q8_ONE;
use crate::compilers::effects::POSITION;
use crate::json::Json;

/// The binary places of a share of hit points.
const SHARE_SHIFT: i64 = 8;

/// What the engine knows of a move's logic.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveHints {
   /// The number of `damage` statements.
   pub damage: usize,
   /// The number of `inflict` statements.
   pub statuses: usize,
   /// The hit points it always takes.
   pub fixed_amount: i64,
   /// How often it takes as many as the user's level.
   pub fixed_levels: i64,
   /// The share of the target's hit points it takes.
   pub fixed_fraction: i64,
}

/// Every statement of an owner's handlers, those inside others included.
pub fn statements(owner: &Json) -> Vec<&Json> {
   let mut found = Vec::new();

   for handler in owner.entries("handlers") {
      collect(handler.entries("body"), &mut found);
   }

   found
}

fn collect<'a>(body: &'a [Json], found: &mut Vec<&'a Json>) {
   for statement in body {
      found.push(statement);

      for key in ["then", "else", "body"] {
         collect(statement.entries(key), found);
      }
   }
}

/// Whether a node is a reference without an argument.
fn is_reference(node: &Json, name: &str) -> bool {
   let keys = node
      .as_object()
      .into_iter()
      .flatten()
      .filter(|(key, _)| *key != POSITION);
   node.text("ref") == Some(name) && keys.count() == 1
}

/// The two operands of a node.
fn operands<'a>(node: &'a Json, key: &str, name: &str) -> Option<(&'a Json, &'a Json)> {
   match node.list("args")?.as_slice() {
      [a, b] if node.text(key) == Some(name) => Some((a, b)),
      _ => None,
   }
}

/// The share of the target's hit points an amount is: `max(1, target.hp * SHARE >> 8)`.
fn share_of_hit_points(amount: &Json) -> Option<i64> {
   let (least, shifted) = operands(amount, "call", "max")?;
   let (product, shift) = operands(shifted, "op", ">>")?;
   let (whole, share) = operands(product, "op", "*")?;
   let is_share =
      *least == Json::Integer(1) && *shift == Json::Integer(SHARE_SHIFT) && is_reference(whole, "target.hp");
   share
      .as_integer()
      .filter(|share| is_share && (1..=Q8_ONE).contains(share))
}

impl MoveHints {
   /// Reads a move's logic.
   pub fn new(owner: &Json) -> Self {
      let mut hints = Self::default();

      for statement in statements(owner) {
         match statement.text("stmt") {
            Some("damage") => hints.damage += 1,
            Some("inflict") => hints.statuses += 1,
            Some("damage_hp") => hints.read_fixed(statement),
            _ => {}
         }
      }

      hints
   }

   fn read_fixed(&mut self, statement: &Json) {
      let is_typed = statement.get("typed").and_then(Json::as_bool).unwrap_or_default();

      if statement.text("who") != Some("target") || !is_typed {
         return;
      }

      let Some(amount) = statement.get("amount") else {
         return;
      };

      if let Some(number) = amount.as_integer() {
         self.fixed_amount = self.fixed_amount.saturating_add(number);
      } else if is_reference(amount, "user.level") {
         self.fixed_levels += 1;
      } else if self.fixed_fraction == 0 {
         self.fixed_fraction = share_of_hit_points(amount).unwrap_or_default();
      }
   }
}

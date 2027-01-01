//! The pockets of the bag.

use super::{PLACE, moved_place, place_in, set_or_remove, swap};
use crate::battle::kinds::Kind;
use crate::battle::project::BattleProject;
use crate::battle::renames::records_of;
use crate::compilers::battle::common::{Texts, default_page, is_lower_name};
use crate::compilers::battle::growth::as_whole;
use crate::compilers::battle::inventory::{DEFAULT_QUANTITY_MAX, SORT_RULES, compile_pockets};
use crate::compilers::battle::limits::platform_limits;
use crate::error::Outcome;
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;

/// The structure's key of the pockets.
pub const POCKETS_KEY: &str = "pockets";

/// An item's key of its pocket.
pub const ITEM_POCKET_KEY: &str = "pocket";

const LABEL_KEY: &str = "label";
const CAPACITY_KEY: &str = "capacity";
const QUANTITY_KEY: &str = "quantity_max";
const SORT_KEY: &str = "sort";

/// The fields of a pocket that can be set.
pub const POCKET_FIELDS: [&str; 4] = [LABEL_KEY, CAPACITY_KEY, QUANTITY_KEY, SORT_KEY];

/// Slots of a new pocket.
pub const NEW_CAPACITY: i64 = 20;

/// A pocket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PocketRow {
   /// Its name.
   pub name: String,
   /// What the game calls it.
   pub label: String,
   /// Its slots.
   pub capacity: i64,
   /// How many of one item a slot holds.
   pub quantity_max: i64,
   /// How its items are sorted.
   pub sort: String,
   /// Its first slot in the bag.
   pub first: i64,
   /// How many items belong in it.
   pub items: usize,
}

/// How much of the bag's room the pockets take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PocketBudget {
   /// The numbers with the platforms they hold for.
   pub text: String,
   /// Whether they take more than there is.
   pub is_over: bool,
}

/// The most pockets and slots on every one of some platforms.
pub fn pocket_limits(targets: &[String]) -> Outcome<(i64, i64)> {
   let mut most = (i64::MAX, i64::MAX);

   for target in targets {
      let limits = platform_limits(Some(target))?;
      most = (most.0.min(limits.pockets), most.1.min(limits.bag_slots));
   }

   Ok(most)
}

fn is_in(item: &Json, pocket: &str) -> bool {
   item.text(ITEM_POCKET_KEY) == Some(pocket)
}

impl BattleProject {
   /// The names of the pockets.
   pub fn pocket_names(&self) -> Vec<String> {
      let pockets = self.list(POCKETS_KEY);
      let names = pockets.iter().filter_map(|pocket| pocket.text("name"));
      names.map(str::to_string).collect()
   }

   /// The pockets, in the bag's order.
   pub fn pockets(&self) -> Vec<PocketRow> {
      let items = self.list(Kind::Items.key());
      let mut first = 0;
      let mut rows = Vec::new();

      for pocket in self.list(POCKETS_KEY).iter() {
         let Some(name) = pocket.text("name") else {
            continue;
         };
         let shown = |key: &str, missing: &str| pocket.get(key).map_or(missing.to_string(), json::plain);
         let capacity = pocket.integer(CAPACITY_KEY).unwrap_or(0);
         rows.push(PocketRow {
            name: name.to_string(),
            label: shown(LABEL_KEY, name),
            capacity,
            quantity_max: pocket.integer(QUANTITY_KEY).unwrap_or(DEFAULT_QUANTITY_MAX),
            sort: shown(SORT_KEY, SORT_RULES[0]),
            first,
            items: items.iter().filter(|item| is_in(item, name)).count(),
         });
         first += capacity;
      }

      rows
   }

   fn pocket_place(&self, name: &str) -> Outcome<usize> {
      Self::place_of(&self.pocket_names(), name, "pocket", "pockets")
   }

   /// The items that belong in a pocket.
   pub fn pocket_items(&self, name: &str) -> Outcome<Vec<String>> {
      self.pocket_place(name)?;
      let items = self.list(Kind::Items.key());
      let own = items.iter().filter(|item| is_in(item, name));
      Ok(own
         .map(|item| item.get("name").map_or("None".to_string(), json::plain))
         .collect())
   }

   /// Compiles the pockets for every platform of the game.
   pub fn check_pockets(&self) -> Outcome<()> {
      let mut limits = platform_limits(None)?;
      (limits.pockets, limits.bag_slots) = pocket_limits(&self.targets()?)?;
      let texts = Texts {
         page: default_page()?,
         terms: None,
         field: None,
      };
      compile_pockets(self.merged().get(POCKETS_KEY), &limits, PLACE, &texts)?;
      Ok(())
   }

   fn change_pockets<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      self.targets()?;
      self.guarded_section(|| self.check_pockets(), change)
   }

   fn checked_pocket_name(&self, name: &str, current: Option<&str>) -> Outcome<String> {
      let own = name.trim();

      if !is_lower_name(own) {
         refuse!(
            "a pocket's name is a lower-case identifier (got {})",
            repr_text(name)
         );
      }

      if Some(own) != current && self.pocket_names().iter().any(|known| known == own) {
         refuse!("there is already a pocket {}", repr_text(own));
      }

      Ok(own.to_string())
   }

   /// Adds a pocket, at a place or at the end. Gives the place.
   pub fn add_pocket(
      &self,
      name: &str,
      label: Option<&str>,
      capacity: i64,
      index: Option<i64>,
   ) -> Outcome<usize> {
      let name = self.checked_pocket_name(name, None)?;
      let most = pocket_limits(&self.targets()?)?.0;
      let count = self.pocket_names().len();

      if count as i64 >= most {
         refuse!("at most {most} pockets (the engine's limit on every target)");
      }

      let at = place_in(count, index);
      let mut pocket = Json::object([("name", name.as_str().into())]);

      if let Some(label) = label.filter(|label| *label != name) {
         pocket.set(LABEL_KEY, label);
      }

      pocket.set(CAPACITY_KEY, capacity);
      self.change_pockets(|| {
         self.amend(POCKETS_KEY, |data| {
            data.list_or_new(POCKETS_KEY).insert(at, pocket)
         });
         Ok(at)
      })
   }

   /// Removes a pocket no item belongs in.
   pub fn remove_pocket(&self, name: &str) -> Outcome<()> {
      let index = self.pocket_place(name)?;
      let items = self.pocket_items(name)?;

      if !items.is_empty() {
         refuse!(
            "pocket {} holds {}: move them to another pocket first",
            repr_text(name),
            items.join(", ")
         );
      }

      self.change_pockets(|| {
         self.amend(POCKETS_KEY, |data| data.list_or_new(POCKETS_KEY).remove(index));
         Ok(())
      })
   }

   /// Gives the items of a pocket another one, or none. Gives how many there were.
   fn pass_items(&self, from: &str, to: Option<&str>) -> usize {
      self.amend(Kind::Items.key(), |data| {
         let items = records_of(data, Kind::Items.key()).filter(|item| is_in(item, from));
         items
            .map(|item| set_or_remove(item, ITEM_POCKET_KEY, to.map(Json::from)))
            .count()
      })
   }

   /// Renames a pocket; its items follow. Gives how many did.
   pub fn rename_pocket(&self, old: &str, new: &str) -> Outcome<usize> {
      let index = self.pocket_place(old)?;
      let new = self.checked_pocket_name(new, Some(old))?;

      if new == old {
         return Ok(0);
      }

      self.change_pockets(|| {
         let count = self.pass_items(old, Some(&new));
         self.amend(POCKETS_KEY, |data| {
            data.list_or_new(POCKETS_KEY)[index].set("name", new)
         });
         Ok(count)
      })
   }

   /// Moves a pocket up or down. Tells whether there was room.
   pub fn move_pocket(&self, name: &str, distance: isize) -> Outcome<bool> {
      let from = self.pocket_place(name)?;
      let Some(to) = moved_place(from, distance, self.pocket_names().len()) else {
         return Ok(false);
      };
      self.change_pockets(|| {
         self.amend(POCKETS_KEY, |data| swap(data.list_or_new(POCKETS_KEY), from, to));
         Ok(true)
      })
   }

   /// Sets one of [`POCKET_FIELDS`]; the usual value is left out.
   pub fn set_pocket_field(&self, name: &str, field: &str, value: Json) -> Outcome<()> {
      let index = self.pocket_place(name)?;

      if !POCKET_FIELDS.contains(&field) {
         refuse!(
            "a pocket's field is one of {} (got {})",
            POCKET_FIELDS.join(", "),
            repr_text(field)
         );
      }

      let value = match field {
         CAPACITY_KEY | QUANTITY_KEY => match as_whole(&value) {
            Ok(value) => value.into(),
            Err(_) => refuse!("{field}: a whole number (got {})", repr(&value)),
         },
         SORT_KEY if value.as_text().is_none_or(|rule| !SORT_RULES.contains(&rule)) => {
            refuse!("sort: one of {} (got {})", SORT_RULES.join(", "), repr(&value))
         }
         _ => value,
      };
      let usual = match field {
         LABEL_KEY => Some(name.into()),
         QUANTITY_KEY => Some(DEFAULT_QUANTITY_MAX.into()),
         SORT_KEY => Some(SORT_RULES[0].into()),
         _ => None,
      };
      let value = Some(value).filter(|value| usual.as_ref() != Some(value));
      self.change_pockets(|| {
         self.amend(POCKETS_KEY, |data| {
            set_or_remove(&mut data.list_or_new(POCKETS_KEY)[index], field, value)
         });
         Ok(())
      })
   }

   /// Moves the items of a pocket to another one, or out of the bag. Gives how many there were.
   pub fn move_pocket_items(&self, from: &str, to: Option<&str>) -> Outcome<usize> {
      self.pocket_place(from)?;

      if let Some(to) = to {
         self.pocket_place(to)?;
      }

      self.change_pockets(|| Ok(self.pass_items(from, to)))
   }

   /// How much of the bag's room the pockets take on some platforms.
   pub fn pocket_budget(&self, targets: &[String]) -> Outcome<PocketBudget> {
      let rows = self.pockets();
      let slots: i64 = rows.iter().map(|row| row.capacity).sum();
      let (most, room) = pocket_limits(targets)?;
      Ok(PocketBudget {
         text: format!(
            "{}/{most} pockets, {slots}/{room} bag slots ({})",
            rows.len(),
            targets.join(", ")
         ),
         is_over: rows.len() as i64 > most || slots > room,
      })
   }

   /// The pockets as text, with the budget.
   pub fn pocket_lines(&self) -> Outcome<Vec<String>> {
      let line = |(index, row): (usize, &PocketRow)| {
         format!(
            "{index} {} ({}): {} slots from {}, up to {} each, sort {}, {} item(s)",
            row.name, row.label, row.capacity, row.first, row.quantity_max, row.sort, row.items
         )
      };
      let targets = self.targets()?;
      let mut lines: Vec<String> = self.pockets().iter().enumerate().map(line).collect();

      if self.value(POCKETS_KEY).is_none() {
         lines.push("(no pockets: the structure states no bag)".to_string());
      }

      lines.push(self.pocket_budget(&targets)?.text);
      Ok(lines)
   }
}

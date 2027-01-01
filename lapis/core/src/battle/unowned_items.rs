//! The items a species' creatures hold when they are met without an owner, and the draw that gives them.

use super::entries::no_entry;
use super::kinds::Kind;
use super::project::{BattleProject, STRUCTURE_FILE};
use crate::compilers::battle::common::{PERCENT, odds};
use crate::compilers::battle::manifest::DEFAULT_BATTLE_FILE;
use crate::compilers::battle::unowned_items::unowned_item_table;
pub use crate::compilers::battle::unowned_items::{
   EMPTY_PLACES, MAX_UNOWNED_ITEMS, ROLL_KEY, UNOWNED_ITEMS_KEY, UnownedItems,
};
use crate::error::Outcome;
use crate::json::{self, Json, JsonObject, repr, repr_text};
use crate::refuse;

/// The key of an entry's item.
const ITEM_KEY: &str = "item";

/// The key of an entry's chance.
const CHANCE_KEY: &str = "chance";

/// The key of the draw's outcomes.
const OUTCOMES_KEY: &str = "out_of";

/// The key of where the outcomes without an item stand.
const EMPTY_KEY: &str = "empty";

/// Hundredths of a percent in one, for chances with up to two decimals.
const HUNDREDTHS: i64 = 100;

/// How the unowned items are drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemDraw {
   /// The outcomes; nothing for the least common multiple of the chances.
   pub outcomes: Option<Json>,
   /// Where the outcomes without an item stand: one of [`EMPTY_PLACES`].
   pub empty: String,
}

/// An odds value as the shortest text: a percentage, else a fraction.
pub fn chance_text(value: &Json) -> String {
   match odds(value, CHANCE_KEY) {
      Ok(share) => share_text(share),
      Err(_) => json::plain(value),
   }
}

fn share_text((share, of): (i64, i64)) -> String {
   let common = greatest_divisor(share, of).max(1);
   let (share, of) = (share / common, of / common);

   if share * PERCENT % of == 0 {
      return format!("{}%", share * PERCENT / of);
   }

   if share * PERCENT * HUNDREDTHS % of == 0 {
      let hundredths = share * PERCENT * HUNDREDTHS / of;
      let text = format!("{}.{:02}", hundredths / HUNDREDTHS, hundredths % HUNDREDTHS);
      return format!("{}%", text.trim_end_matches('0'));
   }

   format!("{share}/{of}")
}

fn greatest_divisor(a: i64, b: i64) -> i64 {
   if b == 0 { a } else { greatest_divisor(b, a % b) }
}

fn is_of(row: &Json, item: &str) -> bool {
   row.text(ITEM_KEY) == Some(item)
}

fn store(species: &mut Json, rows: Vec<Json>) {
   if rows.is_empty() {
      species.remove(UNOWNED_ITEMS_KEY);
   } else {
      species.set(UNOWNED_ITEMS_KEY, rows);
   }
}

impl BattleProject {
   /// The entries of a species.
   pub fn unowned_items(&self, species: &str) -> Outcome<Vec<Json>> {
      let entry = self.entry(Kind::Species, species)?;
      let rows = entry.entries(UNOWNED_ITEMS_KEY).iter();
      Ok(rows.filter(|row| row.as_object().is_some()).cloned().collect())
   }

   /// The entries of a species as text.
   pub fn unowned_items_text(&self, species: &str) -> Outcome<String> {
      let null = Json::Null;
      let text = |row: &Json| {
         let item = json::plain(row.get(ITEM_KEY).unwrap_or(&null));
         format!("{item} {}", chance_text(row.get(CHANCE_KEY).unwrap_or(&null)))
      };
      let rows = self.unowned_items(species)?;
      Ok(rows.iter().map(text).collect::<Vec<_>>().join(", "))
   }

   /// How the items are drawn, as the structure writes it.
   pub fn item_draw(&self) -> ItemDraw {
      let given = self.value(ROLL_KEY);
      let given = given.as_deref();
      let empty = given.and_then(|draw| draw.get(EMPTY_KEY));
      ItemDraw {
         outcomes: given.and_then(|draw| draw.given(OUTCOMES_KEY)).cloned(),
         empty: empty.map_or(EMPTY_PLACES[0].to_string(), json::plain),
      }
   }

   /// The compiled draw; nothing when no species has items, or it does not compile.
   pub fn unowned_item_table(&self) -> Option<UnownedItems> {
      let (battle, structure) = (self.battle().data(), self.structure().data());
      unowned_item_table(
         &battle,
         structure.get(ROLL_KEY),
         DEFAULT_BATTLE_FILE,
         STRUCTURE_FILE,
      )
      .ok()?
   }

   /// The draw in short; empty without one.
   pub fn item_draw_text(&self) -> String {
      let Some(table) = self.unowned_item_table() else {
         return String::new();
      };
      let place = if table.is_empty_first { "first" } else { "last" };
      format!("a draw of {}, nothing {place}", table.outcomes)
   }

   /// The draw explained: its outcomes, then what each species' numbers give.
   pub fn item_draw_lines(&self) -> Vec<String> {
      let Some(table) = self.unowned_item_table() else {
         return vec![
            "No species lists unowned held items (Content > Species: Unowned items), so a battle draws nothing; the \
             layout waits for them."
               .to_string(),
         ];
      };
      let source = if self.item_draw().outcomes.is_some() {
         "given"
      } else {
         "the least common multiple of the chances"
      };
      let place = if table.is_empty_first { "before" } else { "after" };
      let mut lines = vec![format!(
         "At a battle's start, each unowned battler holding nothing draws once: 0 to {} ({} outcomes, {source}); the \
          share of no item lies {place} the items' shares.",
         table.outcomes - 1,
         table.outcomes
      )];

      for (species, rows) in &table.by_species {
         let item = |number: i64| {
            let index = usize::try_from(number - 1).unwrap_or_default();
            table.items.get(index).map_or("", String::as_str)
         };
         let empty = table.outcomes - rows.iter().map(|(_, share, _)| share).sum::<i64>();

         if let ([(number, ..)], 0) = (&rows[..], empty) {
            lines.push(format!(
               "{species}: holds {} without a draw (its whole share)",
               item(*number)
            ));
            continue;
         }

         let mut parts: Vec<(String, i64)> = rows
            .iter()
            .map(|(number, share, chance)| (format!("{} ({})", item(*number), share_text(*chance)), *share))
            .collect();
         let nothing = ("nothing".to_string(), empty);
         parts.insert(if table.is_empty_first { 0 } else { parts.len() }, nothing);
         let mut at = 0;
         let mut ranges = Vec::new();

         for (label, share) in parts.into_iter().filter(|(_, share)| *share != 0) {
            ranges.push(format!("{at}-{} {label}", at + share - 1));
            at += share;
         }

         lines.push(format!("{species}: {}", ranges.join(", ")));
      }

      lines
   }

   /// Makes a change; refused when a battle that compiled does not compile after it.
   pub(super) fn guarded<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      let was_fine = self.error_now().is_none();
      let result = change()?;

      match self.error_now().filter(|_| was_fine) {
         Some(problem) => refuse!("{problem}"),
         None => Ok(result),
      }
   }

   /// Gives an item of a species a chance, inside a step of the battle. Tells whether that changed anything.
   pub fn set_unowned_item(&self, species: &str, item: &str, chance: &Json) -> Outcome<bool> {
      if !self.has_entry(Kind::Items, item) {
         return Err(no_entry(Kind::Items, item));
      }

      if odds(chance, CHANCE_KEY)?.0 == 0 {
         refuse!("a chance above 0 (remove the item instead)");
      }

      let mut rows = self.unowned_items(species)?;

      let count = rows.len();

      match rows.iter_mut().find(|row| is_of(row, item)) {
         Some(row) if row.get(CHANCE_KEY) == Some(chance) => return Ok(false),
         Some(row) => row.set(CHANCE_KEY, chance.clone()),
         None if count >= MAX_UNOWNED_ITEMS => {
            refuse!("{species} lists {MAX_UNOWNED_ITEMS} items already (the most)")
         }
         None => rows.push(Json::object([
            (ITEM_KEY, item.into()),
            (CHANCE_KEY, chance.clone()),
         ])),
      }

      self.guarded(|| self.amend_entry(Kind::Species, species, |entry| store(entry, rows)))?;
      Ok(true)
   }

   /// Takes an item away from a species. Tells whether it had it.
   pub fn remove_unowned_item(&self, species: &str, item: &str) -> Outcome<bool> {
      let mut rows = self.unowned_items(species)?;
      let before = rows.len();
      rows.retain(|row| !is_of(row, item));

      if rows.len() == before {
         return Ok(false);
      }

      self.guarded(|| self.amend_entry(Kind::Species, species, |entry| store(entry, rows)))?;
      Ok(true)
   }

   /// Moves an item up or down a species' list. Tells whether there was room.
   pub fn move_unowned_item(&self, species: &str, item: &str, distance: isize) -> Outcome<bool> {
      let mut rows = self.unowned_items(species)?;
      let from = rows.iter().position(|row| is_of(row, item));
      let to = from
         .and_then(|from| from.checked_add_signed(distance))
         .filter(|to| *to < rows.len());
      let (Some(from), Some(to)) = (from, to) else {
         return Ok(false);
      };
      rows.swap(from, to);
      self.amend_entry(Kind::Species, species, |entry| store(entry, rows))?;
      Ok(true)
   }

   /// Sets how the items are drawn: the outcomes (nothing for the least common multiple) and where those without an
   /// item stand (nothing keeps it). Tells whether that changed anything.
   pub fn set_item_draw(&self, outcomes: Option<i64>, empty: Option<&str>) -> Outcome<bool> {
      let now = self.item_draw();
      let empty = empty.unwrap_or(&now.empty);

      if !EMPTY_PLACES.contains(&empty) {
         refuse!(
            "empty: one of {}, got {}",
            EMPTY_PLACES.join(", "),
            repr_text(empty)
         );
      }

      if now.outcomes == outcomes.map(Json::from) && now.empty == empty {
         return Ok(false);
      }

      let mut section = JsonObject::new();
      section.extend(outcomes.map(|outcomes| (OUTCOMES_KEY.to_string(), outcomes.into())));

      if empty != EMPTY_PLACES[0] {
         section.insert(EMPTY_KEY.to_string(), empty.into());
      }

      self.guarded(|| {
         self.amend(ROLL_KEY, |data| {
            if section.is_empty() {
               data.remove(ROLL_KEY);
            } else {
               data.set(ROLL_KEY, section);
            }
         });
         Ok(())
      })?;
      Ok(true)
   }

   /// The outcomes as the user wrote them, with the word for the usual ones.
   pub fn outcomes_text(&self, usual: &str) -> String {
      self
         .item_draw()
         .outcomes
         .map_or(usual.to_string(), |outcomes| repr(&outcomes))
   }
}

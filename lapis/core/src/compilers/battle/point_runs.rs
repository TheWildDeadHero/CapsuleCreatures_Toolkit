//! Runs the handlers of modifier points for one hit, as the engine does.

use super::common::{NONE8, NONE16, number};
use super::compiling::CompiledBattle;
use super::pipelines::POINT_BASE;
use super::stats::CATEGORY_DAMAGING;
use crate::compilers::effects::PureRead;
use crate::compilers::effects::references::{HAS_KINDS, REFS};
use crate::compilers::effects::{SUBJECT_MASK, SUBJECT_SIDE};
use crate::compilers::ruleset::clamp;
use crate::compilers::ruleset::contract::{MAX_TYPES_PER, MOVE_TYPE_POINT, POINT_VALUE_RANGE};
use crate::json::Json;

/// The number of the first status and item in lists where 0 is none.
pub const FIRST_LISTED: i64 = 1;

/// Where a record's handlers start, and how many it has.
const FIRST_KEYS: [&str; 2] = ["first_handler", "first"];
const COUNT_KEYS: [&str; 2] = ["handler_count", "count"];

/// The turn a run is in.
const TURN: i64 = 1;

/// A creature as the handlers of points read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BattlerView {
   /// Its stats.
   pub stats: Vec<i64>,
   /// Its most hit points.
   pub max_hp: i64,
   /// Its hit points.
   pub hp: i64,
   /// Its level.
   pub level: i64,
   /// The values of its stages.
   pub stages: Vec<i64>,
   /// Its types.
   pub types: Vec<i64>,
   /// Its passive, or [`NONE8`].
   pub passive: i64,
   /// Its status from [`FIRST_LISTED`]; 0 without one.
   pub status: i64,
   /// Its item from [`FIRST_LISTED`]; 0 without one.
   pub item: i64,
   /// The genes of its stats.
   pub genes: Vec<i64>,
   /// The volatile statuses on it, a bit each.
   pub volatiles: u64,
   /// The conditions of its side, a bit each.
   pub side_conditions: u64,
   /// How many battlers its side has out.
   pub side_active: i64,
}

/// A hit whose points run.
#[derive(Clone, Copy)]
pub struct Hit<'a> {
   /// The battle.
   pub battle: &'a CompiledBattle,
   /// Who hits.
   pub user: &'a BattlerView,
   /// Who is hit.
   pub target: &'a BattlerView,
   /// The move.
   pub move_index: usize,
   /// The weather, or [`NONE8`].
   pub weather: i64,
   /// Whether it is a critical hit.
   pub is_critical: bool,
   /// The type it has when that is not the move's own.
   pub move_type: Option<i64>,
}

/// The entry of a list at a number, when the number is one of the list.
fn entry_at(list: &[Json], index: i64) -> Option<&Json> {
   list.get(usize::try_from(index).ok()?)
}

/// The number a record has under one of two keys: owners in the content call their handlers otherwise than conditions.
fn handler_number(record: &Json, keys: [&str; 2]) -> usize {
   let number = keys.into_iter().find_map(|key| record.integer(key));
   number
      .and_then(|number| usize::try_from(number).ok())
      .unwrap_or_default()
}

/// The numbers of the bits that are set.
fn set_bits(bits: u64) -> impl Iterator<Item = usize> {
   (0..u64::BITS as usize).filter(move |index| bits >> index & 1 == 1)
}

impl Hit<'_> {
   fn move_record(&self) -> &Json {
      &self.battle.moves[self.move_index]
   }

   /// The type of the hit: the move's own, or what the handlers of the ruleset's point for it say.
   pub fn typed(&self) -> i64 {
      let own = number(self.move_record(), "type");

      if !self.battle.pipelines.ruleset.points.contains_key(MOVE_TYPE_POINT) {
         return own;
      }

      let typed = self.run(MOVE_TYPE_POINT, own);
      typed
         .filter(|typed| (0..self.battle.types.len() as i64).contains(typed))
         .unwrap_or(own)
   }

   /// The category of the hit: its type can decide it.
   fn category(&self) -> i64 {
      let record = self.move_record();
      let own = number(record, "category");
      let is_damaging = entry_at(&self.battle.categories, own)
         .is_some_and(|category| number(category, "flags") & CATEGORY_DAMAGING != 0);
      let typed = self.move_type.filter(|typed| *typed != number(record, "type"));
      let by_type = typed.filter(|_| is_damaging).and_then(|typed| {
         self
            .battle
            .hit_categories
            .as_ref()?
            .get(usize::try_from(typed).ok()?)
      });
      by_type.copied().unwrap_or(own)
   }

   /// The value of a point after its handlers; nothing when it has none.
   pub fn run(&self, point: &str, value: i64) -> Option<i64> {
      let point = self.battle.pipelines.ruleset.points.get(point)?;
      let hook = POINT_BASE + point.id as i64;
      let mut result = None;

      for source in &point.sources {
         let (holder, other, records) = self.source(source);

         for record in records {
            let handlers = self.battle.handlers.iter();
            let handlers = handlers
               .skip(handler_number(record, FIRST_KEYS))
               .take(handler_number(record, COUNT_KEYS));

            for handler in handlers.filter(|handler| handler.hook == hook) {
               let entry = &self.battle.point_handlers[handler.first];
               let read = |tests: bool, what: PureRead| {
                  if tests {
                     self.test(holder, other, what)
                  } else {
                     self.get(holder, other, what)
                  }
               };
               let seen = clamp(result.unwrap_or(value), POINT_VALUE_RANGE);
               result = Some(entry.handler.run(seen, &read));
            }
         }
      }

      result
   }

   /// A source's holder, the battler across from it, and the records with its handlers.
   fn source(&self, source: &str) -> (&BattlerView, &BattlerView, Vec<&Json>) {
      let battle = self.battle;
      let Some((side, kind)) = source.split_once('.') else {
         let record = match source {
            "move" => Some(self.move_record()),
            _ => entry_at(&battle.weathers, self.weather),
         };
         return (self.user, self.target, record.into_iter().collect());
      };
      let (holder, other) = if side == "user" {
         (self.user, self.target)
      } else {
         (self.target, self.user)
      };
      let of_bits = |bits: u64, list| {
         set_bits(bits)
            .filter_map(|index| <[Json]>::get(list, index))
            .collect()
      };
      let listed = |index: i64, list| {
         let index = Some(index).filter(|index| *index >= FIRST_LISTED);
         index
            .and_then(|index| entry_at(list, index))
            .into_iter()
            .collect()
      };
      let records = match kind {
         "volatile" => of_bits(holder.volatiles, &battle.volatiles),
         "side" => of_bits(holder.side_conditions, &battle.side_conditions),
         "passive" => entry_at(&battle.passives, holder.passive).into_iter().collect(),
         "item" => listed(holder.item, &battle.items),
         _ => listed(holder.status, &battle.statuses),
      };
      (holder, other, records)
   }

   /// The battler a subject means.
   fn battler<'v>(
      &'v self,
      holder: &'v BattlerView,
      other: &'v BattlerView,
      subject: i64,
   ) -> Option<&'v BattlerView> {
      let battlers = [holder, other, self.user, self.target];
      let index = usize::try_from(subject & SUBJECT_MASK).ok()?;
      battlers
         .get(index)
         .copied()
         .filter(|_| subject & SUBJECT_SIDE == 0)
   }

   /// The answer to a test such as `holder.has(NAME)`.
   fn test(&self, holder: &BattlerView, other: &BattlerView, what: PureRead) -> i64 {
      let kind = HAS_KINDS[what.index as usize];
      let has_bit = |bits: u64| what.argument < i64::from(u64::BITS) && bits >> what.argument & 1 == 1;

      if kind == "move_flag" {
         return i64::from(has_bit(number(self.move_record(), "flags") as u64));
      }

      // A side's condition is asked of a battler or of its side.
      let subject = if kind == "side_cond" {
         what.subject & !SUBJECT_SIDE
      } else {
         what.subject
      };
      let is_true = self
         .battler(holder, other, subject)
         .is_some_and(|battler| match kind {
            "status" => battler.status == what.argument + FIRST_LISTED,
            "volatile" => has_bit(battler.volatiles),
            "type" => battler.types.contains(&what.argument),
            "side_cond" => has_bit(battler.side_conditions),
            _ => false,
         });
      i64::from(is_true)
   }

   /// What a reference reads.
   fn get(&self, holder: &BattlerView, other: &BattlerView, what: PureRead) -> i64 {
      let reference = REFS[what.index as usize];
      let record = self.move_record();
      let argument = what.argument;

      match reference {
         "move_base" => {
            let resource = entry_at(&self.battle.resources, argument);
            let resource = resource.filter(|resource| resource.text("scope_name") == Some("move"));
            let slot = resource.map(|resource| number(resource, "slot"));
            let base = slot.and_then(|slot| entry_at(record.entries("base"), slot));
            return base.and_then(Json::as_integer).unwrap_or_default();
         }
         "move_cost" => {
            let mut costs = record.entries("cost").iter();
            let cost = costs.find(|cost| number(cost, "resource") == argument);
            return cost.map_or(0, |cost| number(cost, "amount"));
         }
         "move_type" => return self.move_type.unwrap_or(number(record, "type")),
         "move_category" => return self.category(),
         "move_power" => return number(record, "power"),
         "move_accuracy" => return number(record, "accuracy"),
         "move_priority" => return number(record, "priority"),
         "weather_id" => return self.weather,
         "weather_turns" => return 0,
         "turn" => return TURN,
         "crit" => return i64::from(self.is_critical),
         "move" => return self.move_index as i64,
         // Which battler it is says nothing outside of a battle.
         "battler" => return NONE8,
         _ => {}
      }

      let subject = if reference == "side_active" {
         what.subject & !SUBJECT_SIDE
      } else {
         what.subject
      };
      let Some(battler) = self.battler(holder, other, subject) else {
         return match reference {
            "status" | "passive" | "type" => NONE8,
            "item" | "species" | "last_move" => NONE16,
            _ => 0,
         };
      };
      let of = |values: &[i64], otherwise| {
         let index = usize::try_from(argument).ok();
         index
            .and_then(|index| values.get(index))
            .copied()
            .unwrap_or(otherwise)
      };
      let listed = |value: i64, none| if value == 0 { none } else { value - FIRST_LISTED };

      match reference {
         "status" => listed(battler.status, NONE8),
         "item" => listed(battler.item, NONE16),
         "stat" => of(&battler.stats, 0),
         "stage" => of(&battler.stages, 0),
         "gene" => of(&battler.genes, 0),
         "type" if argument < MAX_TYPES_PER => of(&battler.types, NONE8),
         "type" => NONE8,
         "alive" => i64::from(battler.hp > 0),
         "hp" => battler.hp,
         "max_hp" => battler.max_hp,
         "level" => battler.level,
         "passive" => battler.passive,
         "side_active" => battler.side_active,
         _ => 0,
      }
   }
}

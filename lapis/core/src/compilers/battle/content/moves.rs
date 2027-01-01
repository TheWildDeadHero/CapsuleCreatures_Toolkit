//! Moves, and what passives and items have in common.

use super::hints::MoveHints;
use crate::compilers::battle::common::{
   I16_MAX, Lookups, PERCENT, Texts, U8_MAX, U16_MAX, check_keys, integer, integer_or, is_filled, joined,
   name_of, part, plain, position,
};
use crate::compilers::battle::inventory::ITEM_KEYS;
use crate::compilers::battle::logic::LogicTable;
use crate::compilers::battle::pipelines::{HandlerRef, OwnerList, PointHandlers, PointTable};
use crate::compilers::battle::resources::{Formulas, base_fields, compile_cost, move_bases};
use crate::compilers::battle::stats::is_damaging;
use crate::compilers::manifests::items_of;
use crate::error::Outcome;
use crate::json::{Json, repr};
use crate::refuse;

/// Whom a move aims at.
pub const TARGETS: [&str; 8] = [
   "selected",
   "selected_foe",
   "self",
   "ally",
   "all_foes",
   "all_others",
   "random_foe",
   "field",
];

/// Highest and, negative, lowest priority.
pub const MAX_PRIORITY: i64 = 7;

/// The keys of a move.
const MOVE_KEYS: [&str; 9] = [
   "name", "type", "category", "power", "accuracy", "cost", "priority", "target", "flags",
];

/// The key of a move's chance of a critical hit.
const CRIT_KEY: &str = "crit_stage";

/// The keys of a passive.
const PASSIVE_KEYS: [&str; 3] = ["name", "announce", "handlers"];

/// What moves are compiled with.
pub struct MoveScope<'a> {
   /// The structure's categories.
   pub category_entries: &'a [Json],
   /// The compiled categories.
   pub categories: &'a [Json],
   /// The category every type decides.
   pub type_categories: Option<&'a [i64]>,
   /// The battle's names.
   pub lookups: &'a Lookups,
   /// Encodes the names.
   pub texts: &'a Texts,
   /// The moves' effect logic.
   pub logic: &'a LogicTable,
   /// The flags a move can have.
   pub move_flags: &'a [String],
   /// Highest crit stage.
   pub crit_max: i64,
   /// The compiled resources.
   pub resources: &'a [Json],
   /// The ruleset's formulas.
   pub formulas: Formulas<'a>,
}

/// Compiles the moves.
pub fn compile_moves(entries: &[Json], scope: &MoveScope<'_>, at: &str) -> Outcome<Vec<Json>> {
   let mut keys: Vec<&str> = MOVE_KEYS.to_vec();
   let bases = base_fields(scope.resources);
   keys.push(CRIT_KEY);
   keys.extend(&bases);
   let mut moves = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: moves[{index}] ({})", name_of(entry));

      if entry.has("pp") && !bases.contains(&"pp") {
         refuse!(
            "{place}.pp: a move's pp is the base of a move resource now: declare {{\"name\": \"pp\", \"scope\": \
             \"move\", \"base\": \"pp\", ...}} in the structure's resources (tools/battle_resources.py migrates a \
             battle)"
         );
      }

      check_keys(entry, &keys, &place)?;
      moves.push(compile_move(entry, scope, &place)?);
   }

   Ok(moves)
}

/// The category of a move.
fn category_of(entry: &Json, scope: &MoveScope<'_>, at: &str) -> Outcome<i64> {
   let type_at = format!("{at}.type");
   let at = format!("{at}.category");
   let names = &scope.lookups.categories;
   let Some(by_type) = scope.type_categories else {
      let first = part(&scope.category_entries[0], "name");
      return names.find(entry.get("category").unwrap_or(first), &at);
   };
   let own_type = scope.lookups.types.find(part(entry, "type"), &type_at)?;
   let decided = by_type[own_type as usize];
   let Some(given) = entry.get("category") else {
      return Ok(decided);
   };
   let category = names.find(given, &at)?;

   if is_damaging(scope.categories, category) && category != decided {
      refuse!(
         "{at}: the structure's category_by_type decides a damaging move's category ({} for {}); state none, or a \
          non-damaging one",
         name_of(&scope.category_entries[decided as usize]),
         plain(entry.get("type"))
      );
   }

   Ok(category)
}

/// The flags of a move, as bits.
fn flags_of(entry: &Json, move_flags: &[String], at: &str) -> Outcome<i64> {
   let mut flags = 0;
   let given = entry.get("flags");

   if given.is_some_and(|given| {
      given.is_true() && matches!(given, Json::Bool(_) | Json::Integer(_) | Json::Decimal(_))
   }) {
      refuse!("{at}: flags is a list of the manifest's move_flags");
   }

   for flag in items_of(given).iter() {
      match position(move_flags, Some(flag)) {
         Some(bit) => flags |= 1 << bit,
         None => refuse!(
            "{at}: unknown flag {} (the manifest's move_flags: {})",
            repr(flag),
            joined(move_flags, "none")
         ),
      }
   }

   Ok(flags)
}

fn compile_move(entry: &Json, scope: &MoveScope<'_>, at: &str) -> Outcome<Json> {
   let category = category_of(entry, scope, at)?;
   let hits = is_damaging(scope.categories, category);
   let target = match entry.get("target") {
      None => Some(0),
      given => position(&TARGETS, given),
   };
   let Some(target) = target else {
      refuse!("{at}: target must be one of {}", TARGETS.join(", "));
   };
   let flags = flags_of(entry, scope.move_flags, at)?;
   let power = integer_or(entry, "power", 0, (0, U16_MAX), &format!("{at}.power"))?;

   if !hits && power > 0 {
      refuse!("{at}: moves of a non-damaging category have no power");
   }

   let logic = scope.logic.find("move", name_of(entry));
   let hints = logic.map(MoveHints::new).unwrap_or_default();
   let has_hit = logic.is_some_and(|logic| {
      let mut handlers = logic.entries("handlers").iter();
      handlers.any(|handler| handler.text("phase") == Some("hit"))
   });

   if logic.is_none() && hits && power == 0 {
      refuse!(
         "{at}: a move of a damaging category without .ceffect logic hits with its power (give it power, or logic)"
      );
   }

   let does_damage = hints.damage > 0 || (hits && (logic.is_none() || (power > 0 && !has_hit)));

   if does_damage && (!hits || power == 0) {
      refuse!("{at}: a damage effect needs a move of a damaging category with power");
   }

   let name = scope.texts.text(part(entry, "name"), &format!("{at}.name"))?;
   let own_type = scope
      .lookups
      .types
      .find(part(entry, "type"), &format!("{at}.type"))?;
   let accuracy = match entry.get("accuracy") {
      None => PERCENT,
      Some(Json::Null) => 0,
      Some(accuracy) => integer(accuracy, 1, PERCENT, &format!("{at}.accuracy"))?,
   };
   let bases = move_bases(entry, scope.resources, at)?;
   let cost = compile_cost(entry, scope.resources, scope.formulas, at)?;
   let priority = integer_or(
      entry,
      "priority",
      0,
      (-MAX_PRIORITY, MAX_PRIORITY),
      &format!("{at}.priority"),
   )?;
   let crit_stage = integer_or(
      entry,
      CRIT_KEY,
      0,
      (0, scope.crit_max),
      &format!("{at}.{CRIT_KEY}"),
   )?;

   if hints.fixed_amount > I16_MAX || hints.fixed_levels > U8_MAX {
      refuse!("{at}: too much fixed damage");
   }

   Ok(Json::object([
      ("name", name),
      ("formula", does_damage.into()),
      ("type", own_type.into()),
      ("category", category.into()),
      ("power", power.into()),
      ("accuracy", accuracy.into()),
      ("base", Json::array(bases)),
      ("cost", Json::Array(cost)),
      ("priority", priority.into()),
      ("target", target.into()),
      ("flags", flags.into()),
      (CRIT_KEY, crit_stage.into()),
      ("statuses", (hints.statuses as i64).min(U8_MAX).into()),
      ("fixed_amount", hints.fixed_amount.into()),
      ("fixed_levels", hints.fixed_levels.into()),
      ("fixed_fraction", hints.fixed_fraction.into()),
   ]))
}

/// Compiles the passives or the items: each one's handlers of modifier points.
pub fn compile_holders(
   entries: &[Json],
   list: OwnerList,
   at: &str,
   texts: &Texts,
   handlers: &mut Vec<HandlerRef>,
   points: &mut PointHandlers<'_>,
   logic_points: &PointTable,
) -> Outcome<Vec<Json>> {
   let keys: &[&str] = if list == OwnerList::Items {
      &ITEM_KEYS
   } else {
      &PASSIVE_KEYS
   };
   let mut holders = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let name = name_of(entry);
      let at = format!("{at}[{index}] ({name})");
      check_keys(entry, keys, &at)?;
      let first = handlers.len();
      points.add_entry(list, entry, &at, handlers, logic_points)?;
      let announces = entry.get("announce").is_none_or(|given| is_filled(Some(given)));
      holders.push(Json::object([
         ("name", texts.text(&name.into(), &format!("{at}.name"))?),
         ("first", first.into()),
         ("count", (handlers.len() - first).into()),
         ("announce", announces.into()),
         ("source", name.into()),
      ]));
   }

   Ok(holders)
}

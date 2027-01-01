//! The bag's pockets, what items are for, and the shops.

use std::collections::HashMap;

use super::common::{
   NONE8, Texts, U16_MAX, check_keys, integer, integer_or, is_lower_name, is_true, joined, name_of, names_of,
   number, part, position,
};
use super::limits::PlatformLimits;
use crate::compilers::effects::{Bank, hooks::HOOKS};
use crate::compilers::manifests::asset_key;
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// The orders a pocket is kept in.
pub const SORT_RULES: [&str; 3] = ["added", "index", "name"];

/// Most of an item in a slot when the pocket does not say.
pub const DEFAULT_QUANTITY_MAX: i64 = 99;

/// Most of an item in a slot.
pub const MAX_QUANTITY: i64 = U16_MAX;

/// How many slots an item can take.
pub const POCKET_STACKS: [&str; 2] = ["one", "many"];

/// Flag of a pocket whose items can take several slots.
const MANY_STACKS: i64 = 1;

/// Flag of a pocket that keeps empty slots.
const KEEPS_EMPTY: i64 = 2;

/// Flag of a pocket that takes any item.
const STORE: i64 = 4;

/// Where an item is used.
pub const ITEM_USES: [&str; 4] = ["none", "field", "battle", "both"];

/// What an item is used on.
pub const ITEM_TARGETS: [&str; 4] = ["none", "member", "move_slot", BATTLER_TARGET];

/// The target only battles have.
const BATTLER_TARGET: &str = "battler";

/// Highest price.
pub const MAX_PRICE: i64 = 999_999;

/// The rules of an item that are true or false, with the flag of each.
pub const ITEM_FLAGS: [(&str, i64); 4] = [("consumed", 1), ("holdable", 2), ("key", 4), ("allow_eggs", 8)];

/// The keys of an item the inventory reads.
pub const ITEM_FIELDS: [&str; 8] = [
   "pocket",
   "price",
   "use",
   "consumed",
   "holdable",
   "key",
   "target",
   "allow_eggs",
];

/// Most shops.
pub const MAX_SHOPS: usize = 255;

/// Most items of a shop.
pub const MAX_SHOP_ITEMS: usize = 255;

/// The pocket of an item that has none.
pub const NO_POCKET: i64 = NONE8;

/// What an item's save key is made of, besides its name.
const ITEM_NAME_SPACE: &str = "item";

/// The save key that means no item.
const NO_SAVE_KEY: i64 = 0;

/// The keys of a pocket.
const POCKET_KEYS: [&str; 8] = [
   "name",
   "label",
   "capacity",
   "quantity_max",
   "sort",
   "stacks",
   "close_up",
   "store",
];

/// The keys of an item.
pub const ITEM_KEYS: [&str; 11] = [
   "name",
   "announce",
   "handlers",
   "pocket",
   "price",
   "use",
   "consumed",
   "holdable",
   "key",
   "target",
   "allow_eggs",
];

/// One of some words, the first when the key is missing.
fn word(entry: &Json, key: &str, words: &[&str], at: &str) -> Outcome<usize> {
   let found = match entry.get(key) {
      None => Some(0),
      given => position(words, given),
   };
   match found {
      Some(index) => Ok(index),
      None => refuse!(
         "{at}.{key}: one of {}, got {}",
         words.join(", "),
         repr(part(entry, key))
      ),
   }
}

/// Compiles the pockets.
pub fn compile_pockets(
   source: Option<&Json>,
   limits: &PlatformLimits,
   at: &str,
   texts: &Texts,
) -> Outcome<Vec<Json>> {
   let at = format!("{at}: pockets");
   let entries: &[Json] = match source {
      None | Some(Json::Null) => &[],
      Some(Json::Array(entries)) if entries.len() as i64 <= limits.pockets => entries,
      Some(_) => refuse!(
         "{at}: a list of at most {} pockets (this platform's max_pockets)",
         limits.pockets
      ),
   };
   let mut pockets: Vec<Json> = Vec::new();
   let mut first = 0;

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}[{index}]");
      let pocket = compile_pocket(entry, &pockets, first, limits, &place, texts)?;
      first += number(&pocket, "capacity");
      pockets.push(pocket);
   }

   if first > limits.bag_slots {
      refuse!(
         "{at}: {first} slots in all, this platform's bag holds {} (max_bag_slots)",
         limits.bag_slots
      );
   }

   Ok(pockets)
}

fn compile_pocket(
   entry: &Json,
   before: &[Json],
   first: i64,
   limits: &PlatformLimits,
   at: &str,
   texts: &Texts,
) -> Outcome<Json> {
   check_keys(entry, &POCKET_KEYS, at)?;
   let name = part(entry, "name");

   if !name.as_text().is_some_and(is_lower_name) {
      refuse!("{at}.name: a lower-case identifier, got {}", repr(name));
   }

   if before.iter().any(|own| part(own, "name") == name) {
      refuse!("{at}.name: {} declared twice", repr(name));
   }

   let label = entry.get("label").unwrap_or(name);
   let capacity = integer(
      part(entry, "capacity"),
      1,
      limits.bag_slots,
      &format!("{at}.capacity"),
   )?;
   let quantity_max = integer_or(
      entry,
      "quantity_max",
      DEFAULT_QUANTITY_MAX,
      (1, MAX_QUANTITY),
      &format!("{at}.quantity_max"),
   )?;
   let sort = word(entry, "sort", &SORT_RULES, at)?;
   let stacks = word(entry, "stacks", &POCKET_STACKS, at)?;
   let rule = |key: &str, missing: bool| match entry.get(key) {
      None => Ok(missing),
      Some(Json::Bool(given)) => Ok(*given),
      Some(given) => refuse!("{at}.{key}: true or false, got {}", repr(given)),
   };
   let closes_up = rule("close_up", true)?;
   let is_store = rule("store", false)?;
   let flags = [
      (stacks == 1, MANY_STACKS),
      (!closes_up, KEEPS_EMPTY),
      (is_store, STORE),
   ];
   Ok(Json::object([
      ("name", name.clone()),
      ("label", texts.text(label, &format!("{at}.label"))?),
      ("label_text", label.clone()),
      ("capacity", capacity.into()),
      ("quantity_max", quantity_max.into()),
      ("sort", SORT_RULES[sort].into()),
      ("sort_id", sort.into()),
      ("first", first.into()),
      ("stacks", POCKET_STACKS[stacks].into()),
      ("close_up", closes_up.into()),
      ("store", is_store.into()),
      ("flags", sum_of(flags).into()),
   ]))
}

/// The flags whose conditions hold.
fn sum_of(flags: impl IntoIterator<Item = (bool, i64)>) -> i64 {
   let held = flags.into_iter().filter(|(holds, _)| *holds);
   held.map(|(_, flag)| flag).sum()
}

/// What an item is for.
pub fn item_fields(entry: &Json, pockets: &[Json], at: &str) -> Outcome<Json> {
   let names = names_of(pockets);
   let pocket_name = entry.given("pocket");
   let pocket = position(&names, pocket_name);

   if let Some(name) = pocket_name {
      match pocket {
         Some(pocket) if is_true(&pockets[pocket], "store") => refuse!(
            "{at}.pocket: {} is a store (any item goes into it; it is no item's pocket)",
            repr(name)
         ),
         Some(_) => {}
         None => refuse!(
            "{at}.pocket: unknown pocket {} (pockets: {})",
            repr(name),
            joined(names, "none")
         ),
      }
   }

   let usage = word(entry, "use", &ITEM_USES, at)?;
   let target = word(entry, "target", &ITEM_TARGETS, at)?;

   if ITEM_TARGETS[target] == BATTLER_TARGET && ITEM_USES[usage] != "battle" {
      refuse!(
         "{at}.target: {} is a battle's target; the item's use must be \"battle\"",
         repr_text(BATTLER_TARGET)
      );
   }

   let rule = |key: &str| match entry.given(key) {
      None => Ok(None),
      Some(Json::Bool(given)) => Ok(Some(*given)),
      Some(given) => refuse!("{at}.{key}: true or false, got {}", repr(given)),
   };
   let is_key = rule("key")?.unwrap_or_default();
   let is_consumed = rule("consumed")?.unwrap_or(!is_key);
   let is_holdable = rule("holdable")?.unwrap_or(!is_key);
   let allows_eggs = rule("allow_eggs")?.unwrap_or_default();

   if is_key && is_consumed {
      refuse!("{at}: a key item is never consumed (consumed must be false)");
   }

   let price = integer_or(entry, "price", 0, (0, MAX_PRICE), &format!("{at}.price"))?;
   let rules = [is_consumed, is_holdable, is_key, allows_eggs];
   let flags = rules.into_iter().zip(ITEM_FLAGS.map(|(_, flag)| flag));
   Ok(Json::object([
      ("pocket", pocket.map_or(NO_POCKET, |pocket| pocket as i64).into()),
      ("pocket_name", pocket_name.cloned().unwrap_or_default()),
      ("price", price.into()),
      ("use", ITEM_USES[usage].into()),
      ("use_id", usage.into()),
      ("target", ITEM_TARGETS[target].into()),
      ("target_id", target.into()),
      ("consumed", is_consumed.into()),
      ("holdable", is_holdable.into()),
      ("key", is_key.into()),
      ("allow_eggs", allows_eggs.into()),
      ("flags", sum_of(flags).into()),
      ("save_key", asset_key(ITEM_NAME_SPACE, name_of(entry), at)?.into()),
   ]))
}

/// The hooks an item's effect logic handles.
pub fn item_hooks(item: &Json, bank: &Bank) -> Vec<&'static str> {
   let owner = item
      .integer("owner")
      .and_then(|owner| bank.owners.get(owner as usize));
   let hooks = HOOKS.iter().enumerate();
   hooks
      .filter(|(index, _)| owner.is_some_and(|owner| owner.hooks >> index & 1 == 1))
      .map(|(_, hook)| hook.name)
      .collect()
}

/// Checks that an item's logic handles its uses, and only them.
pub fn check_item_logic(fields: &Json, hooks: &[&str], at: &str) -> Outcome<()> {
   let given = fields.text("use").unwrap_or_default();

   for (usage, hook) in [("field", "use_field"), ("battle", "use_battle")] {
      let is_used = given == usage || given == "both";
      let is_handled = hooks.contains(&hook);

      if is_used && !is_handled {
         refuse!(
            "{at}: use {} needs an `on {hook}` handler in its effect logic",
            repr_text(given)
         );
      }

      if !is_used && is_handled {
         refuse!(
            "{at}: its effect logic has `on {hook}` but its use is {} (the handler would never run)",
            repr_text(given)
         );
      }
   }

   Ok(())
}

/// Compiles the shops.
pub fn compile_shops(
   source: Option<&Json>,
   item_names: &[&str],
   fields: &[Json],
   at: &str,
   texts: &Texts,
) -> Outcome<Vec<Json>> {
   let at = format!("{at}: shops");
   let entries: &[Json] = match source {
      None | Some(Json::Null) => &[],
      Some(Json::Array(entries)) if entries.len() <= MAX_SHOPS => entries,
      Some(_) => refuse!("{at}: a list of at most {MAX_SHOPS} shops"),
   };
   let numbers: HashMap<&str, usize> = item_names.iter().copied().zip(1..).collect();
   let mut shops: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}[{index}]");
      check_keys(entry, &["name", "items"], &at)?;
      let Some(name) = entry.text("name").filter(|name| !stripped(name).is_empty()) else {
         refuse!("{at}.name: needs a name");
      };

      if shops.iter().any(|own| name_of(own) == name) {
         refuse!("{at}.name: {} declared twice", repr_text(name));
      }

      let items: &[Json] = match entry.get("items") {
         None => &[],
         Some(Json::Array(items)) if items.len() <= MAX_SHOP_ITEMS => items,
         Some(_) => refuse!("{at}.items: a list of at most {MAX_SHOP_ITEMS} item names"),
      };
      let mut ids: Vec<usize> = Vec::new();

      for (index, item) in items.iter().enumerate() {
         let at = format!("{at}.items[{index}]");
         let shown = repr(item);
         let Some(&id) = item.as_text().and_then(|item| numbers.get(item)) else {
            refuse!("{at}: unknown item {shown}");
         };

         if ids.contains(&id) {
            refuse!("{at}: {shown} listed twice");
         }

         if number(&fields[id], "price") == 0 {
            refuse!("{at}: {shown} has no price");
         }

         if number(&fields[id], "pocket") == NO_POCKET {
            refuse!("{at}: {shown} has no pocket (it cannot go into the bag)");
         }

         ids.push(id);
      }

      shops.push(Json::object([
         ("name", name.into()),
         ("label", texts.text(&name.into(), &format!("{at}.name"))?),
         ("items", Json::array(ids)),
      ]));
   }

   Ok(shops)
}

/// Compiles the pockets, what the items are for, and the shops. The first item is none.
#[allow(clippy::too_many_arguments)]
pub fn compile_inventory(
   battle: &Json,
   entries: &[Json],
   items: &[Json],
   bank: &Bank,
   limits: &PlatformLimits,
   structure_at: &str,
   at: &str,
   texts: &Texts,
) -> Outcome<Json> {
   let pockets = compile_pockets(battle.get("pockets"), limits, structure_at, texts)?;
   let mut fields = vec![Json::Null];

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: items[{index}] ({})", name_of(entry));
      let own = item_fields(entry, &pockets, &place)?;
      check_item_logic(&own, &item_hooks(&items[index + 1], bank), &place)?;
      fields.push(own);
   }

   let mut keys: HashMap<i64, &str> = HashMap::new();

   for (entry, own) in entries.iter().zip(&fields[1..]) {
      let key = number(own, "save_key");
      let name = name_of(entry);

      if key == NO_SAVE_KEY {
         refuse!(
            "{at}: item {} has save key 0 (the engine's no item); rename it",
            repr_text(name)
         );
      }

      let other = *keys.entry(key).or_insert(name);

      if other != name {
         refuse!(
            "{at}: items {} and {} have one save key (0x{key:08X}); rename one",
            repr_text(other),
            repr_text(name)
         );
      }
   }

   let shops = compile_shops(battle.get("shops"), &names_of(entries), &fields, at, texts)?;
   let slots: i64 = pockets.iter().map(|pocket| number(pocket, "capacity")).sum();
   Ok(Json::object([
      ("pockets", Json::Array(pockets)),
      ("items", Json::Array(fields)),
      ("shops", Json::Array(shops)),
      ("slot_count", slots.into()),
   ]))
}

/// Checks that the items party members hold can be held.
pub fn check_held_items(parties: &[Json], entries: &[Json], fields: &[Json], at: &str) -> Outcome<()> {
   let names: HashMap<&str, usize> = entries.iter().map(name_of).zip(1..).collect();

   for (index, party) in parties.iter().enumerate() {
      for (slot, member) in party.entries("members").iter().enumerate() {
         let item = member.text("item");
         let own = item.and_then(|item| names.get(item)).map(|id| &fields[*id]);

         if own.is_some_and(|own| !is_true(own, "holdable")) {
            refuse!(
               "{at}: parties[{index}].members[{slot}].item: {} is not holdable",
               repr_text(item.unwrap_or_default())
            );
         }
      }
   }

   Ok(())
}

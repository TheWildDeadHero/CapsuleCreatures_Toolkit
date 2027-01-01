//! The parties a game's battles are fought against.

use crate::compilers::manifests::items_of;
use indexmap::IndexMap;

use crate::compilers::battle::ai::party_profile;
use crate::compilers::battle::common::{
   Lookups, NONE8, NONE16, Texts, U16_MAX, check_keys, flag_or, integer, integer_or, is_filled, names_of,
   number, part, plain,
};
use crate::compilers::battle::layout::{Layout, MAX_MOVE_SLOTS};
use crate::error::Outcome;
use crate::json::{Json, repr};
use crate::refuse;

/// Most items a party uses in a battle.
pub const MAX_PARTY_ITEMS: usize = 4;

/// Most presenters of a party.
pub const MAX_PRESENTERS: usize = 2;

/// The rank of a party that gives none.
pub const DEFAULT_RANK: i64 = 1;

/// The flag of a party nobody can run from.
pub const PARTY_NO_ESCAPE: i64 = 2;

/// The keys of a party.
const PARTY_KEYS: [&str; 8] = [
   "name",
   "members",
   "presenters",
   "reward",
   "ai",
   "rank",
   "escape",
   "items",
];

/// The keys of a member.
const MEMBER_KEYS: [&str; 7] = ["species", "level", "moves", "item", "passive", "genes", "trait"];

/// What parties are compiled with.
pub struct PartyScope<'a> {
   /// The number of every species by name.
   pub species: &'a IndexMap<&'a str, i64>,
   /// The battle's names.
   pub lookups: &'a Lookups,
   /// The compiled rules.
   pub rules: &'a Json,
   /// Encodes the names.
   pub texts: &'a Texts,
   /// The record's layout.
   pub layout: &'a Layout,
   /// The passive slots.
   pub passive_slots: &'a [Json],
   /// The compiled profiles.
   pub profiles: &'a Json,
}

/// The number of a passive slot, given as its name or number.
pub fn passive_slot_of(value: &Json, slots: &[Json], at: &str) -> Outcome<i64> {
   let names = names_of(slots);
   let Some(name) = value.as_text() else {
      return integer(value, 0, names.len() as i64 - 1, at);
   };

   match names.iter().position(|own| *own == name) {
      Some(number) => Ok(number as i64),
      None => refuse!(
         "{at}: one of the passive slots {}, got {}",
         names.join(", "),
         repr(value)
      ),
   }
}

/// A list of at most some entries; an empty one when the key is missing.
fn entries_up_to<'a>(entry: &'a Json, key: &str, most: usize) -> Option<&'a [Json]> {
   match entry.get(key) {
      None => Some(&[]),
      Some(given) => given
         .as_array()
         .map(Vec::as_slice)
         .filter(|given| given.len() <= most),
   }
}

fn compile_member(entry: &Json, scope: &PartyScope<'_>, at: &str) -> Outcome<Json> {
   check_keys(entry, &MEMBER_KEYS, at)?;
   let slots = scope.layout.move_slots;
   let Some(moves) = entries_up_to(entry, "moves", slots as usize) else {
      refuse!("{at}.moves: up to {slots} (the layout's move_slots)");
   };
   let place = format!("{at}.moves");
   let mut moves = moves
      .iter()
      .map(|name| scope.lookups.moves.find(name, &place))
      .collect::<Outcome<Vec<i64>>>()?;
   moves.resize(MAX_MOVE_SLOTS as usize, NONE16);
   let given = part(entry, "species");
   let Some(species) = given.as_text().and_then(|name| scope.species.get(name)) else {
      refuse!("{at}: unknown species {}", repr(given));
   };
   let item = match entry.get("item").filter(|item| is_filled(Some(item))) {
      Some(name) => scope.lookups.items.find(name, &format!("{at}.item"))?,
      None => NONE16,
   };
   let level_max = number(scope.rules, "level_max");
   let level = integer(part(entry, "level"), 1, level_max, &format!("{at}.level"))?;
   let first = 0.into();
   let passive = entry.get("passive").unwrap_or(&first);
   let passive = passive_slot_of(passive, scope.passive_slots, &format!("{at}.passive"))?;
   let genes_max = scope.layout.highest_value("stat_genes");
   let genes = integer_or(entry, "genes", 0, (0, genes_max), &format!("{at}.genes"))?;
   let own_trait = match entry.get("trait").filter(|given| is_filled(Some(given))) {
      Some(name) => scope.lookups.traits.find(name, &format!("{at}.trait"))?,
      None => 0,
   };
   Ok(Json::object([
      ("species", (*species).into()),
      ("item", item.into()),
      ("moves", Json::array(moves)),
      ("level", level.into()),
      ("passive", passive.into()),
      ("genes", genes.into()),
      ("trait", own_trait.into()),
   ]))
}

fn compile_party(entry: &Json, scope: &PartyScope<'_>, at: &str) -> Outcome<Json> {
   check_keys(entry, &PARTY_KEYS, at)?;
   let mut members = Vec::new();

   for (index, member) in items_of(entry.get("members")).iter().enumerate() {
      members.push(compile_member(member, scope, &format!("{at}.members[{index}]"))?);
   }

   let party_size = scope.layout.party_size;

   if members.len() as i64 > party_size {
      refuse!("{at}.members: at most {party_size} creatures (the layout's party_size)");
   }

   let profile = party_profile(entry.get("ai"), scope.profiles, at)?;
   let Some(shown) = entries_up_to(entry, "presenters", MAX_PRESENTERS) else {
      refuse!("{at}.presenters: at most {MAX_PRESENTERS} presenter names");
   };

   if matches!(shown, [first, second] if first == second) {
      refuse!("{at}.presenters: a presenter is listed twice");
   }

   let place = format!("{at}.presenters");
   let mut presenters = shown
      .iter()
      .map(|name| scope.lookups.presenters.find(name, &place))
      .collect::<Outcome<Vec<i64>>>()?;
   presenters.resize(MAX_PRESENTERS, NONE8);
   let escapes = flag_or(entry, "escape", true, at)?;
   let Some(used) = entries_up_to(entry, "items", MAX_PARTY_ITEMS) else {
      refuse!("{at}.items: at most {MAX_PARTY_ITEMS} item names");
   };
   let place = format!("{at}.items");
   let mut items = used
      .iter()
      .map(|name| scope.lookups.items.find(name, &place))
      .collect::<Outcome<Vec<i64>>>()?;
   items.resize(MAX_PARTY_ITEMS, 0);
   let name = scope.texts.text(part(entry, "name"), &format!("{at}.name"))?;
   let reward = integer_or(entry, "reward", 0, (0, U16_MAX), &format!("{at}.reward"))?;
   let ranks = (0, number(scope.rules, "rank_max"));
   let rank = integer_or(entry, "rank", DEFAULT_RANK, ranks, &format!("{at}.rank"))?;
   Ok(Json::object([
      ("name", name),
      ("members", Json::Array(members)),
      ("presenters", Json::array(presenters)),
      ("reward", reward.into()),
      ("ai", scope.profiles.entries("names")[profile].clone()),
      ("ai_profile", profile.into()),
      ("rank", rank.into()),
      ("flags", if escapes { 0 } else { PARTY_NO_ESCAPE }.into()),
      ("items", Json::array(items)),
      ("item_names", Json::array(used.iter().cloned())),
   ]))
}

/// Compiles the parties.
pub fn compile_parties(entries: &[Json], scope: &PartyScope<'_>, at: &str) -> Outcome<Vec<Json>> {
   let mut parties = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: parties[{index}] ({})", plain(entry.get("name")));
      parties.push(compile_party(entry, scope, &place)?);
   }

   Ok(parties)
}

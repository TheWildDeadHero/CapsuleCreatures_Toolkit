//! What another game needs to read this game's records.

use super::common::{check_keys, name_of};
use super::layout::{
   Hash, Layout, LayoutLimits, ROLE_ABSENT, ROLES, check_key_collisions, compile_layout, per_stat_roles,
   stat_key,
};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// Schema of a layout that stands alone, for tests of transfers.
pub const FIXTURE_SCHEMA: &str = "capsule.transfer_fixture/1";

/// The version of a transferred record.
pub const TRANSFER_VERSION: i64 = 2;

/// The version of a transferred record that is not converted.
pub const TRANSFER_RAW_VERSION: i64 = 0x82;

/// A layout with the keys by which its stats and roles are found.
#[derive(Clone, Debug, PartialEq)]
pub struct Transfer {
   /// The layout.
   pub layout: Layout,
   /// The names of the stats.
   pub stat_names: Vec<String>,
   /// Their transfer names.
   pub stat_transfers: Vec<String>,
   /// Their keys.
   pub stat_keys: Vec<i64>,
   /// The stats by rising key.
   pub stat_order: Vec<usize>,
   /// The keys of the custom roles.
   pub custom_keys: Vec<i64>,
   /// The custom roles by rising key.
   pub custom_order: Vec<usize>,
   /// What a stat another game does not have gets, per stat for each per-stat role.
   pub stat_defaults: Vec<Vec<i64>>,
   /// The hash of all this.
   pub hash: i64,
}

fn order_of(keys: &[i64]) -> Vec<usize> {
   let mut order: Vec<usize> = (0..keys.len()).collect();
   order.sort_by_key(|&index| keys[index]);
   order
}

/// Makes the keys of a layout; each stat is its name and transfer name.
pub fn compile_transfer(layout: &Layout, stats: &[(String, String)], at: &str) -> Outcome<Transfer> {
   if stats.len() as i64 != layout.stat_count {
      refuse!(
         "{at}: {} stats, the layout was compiled for {}",
         stats.len(),
         layout.stat_count
      );
   }

   let transfers: Vec<&str> = stats.iter().map(|(_, transfer)| transfer.as_str()).collect();
   check_key_collisions(
      &transfers,
      stat_key,
      "stat transfer keys",
      &format!("{at}: stats"),
   )?;
   let names: Vec<&str> = stats.iter().map(|(name, _)| name.as_str()).collect();
   let mut unknown: Vec<&str> = layout
      .transfer_defaults
      .keys()
      .map(String::as_str)
      .filter(|name| !names.contains(name))
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "{at}: monster_layout.transfer_defaults names no stat: {} (stats: {})",
         unknown.join(", "),
         names.join(", ")
      );
   }

   let stat_keys: Vec<i64> = transfers.iter().map(|transfer| stat_key(transfer)).collect();
   let custom_keys: Vec<i64> = layout.custom.iter().map(|role| role.transfer_key).collect();
   let mut hash = Hash::default();

   for key in [layout.hash].iter().chain(&stat_keys) {
      hash.fold(*key);
   }

   let defaults = names.iter().map(|name| {
      let own = layout.transfer_defaults.get(*name);
      let value = |role: &str| own.and_then(|own| own.get(role)).copied().unwrap_or_default();
      per_stat_roles().map(value).collect()
   });
   Ok(Transfer {
      stat_defaults: defaults.collect(),
      stat_order: order_of(&stat_keys),
      custom_order: order_of(&custom_keys),
      stat_names: names.iter().map(|name| name.to_string()).collect(),
      stat_transfers: transfers.iter().map(|name| name.to_string()).collect(),
      stat_keys,
      custom_keys,
      layout: layout.clone(),
      hash: hash.value(),
   })
}

/// The names and transfer names of compiled stats.
pub fn stat_transfers(stats: &[Json]) -> Vec<(String, String)> {
   let transfer = |stat: &Json| stat.text("transfer").unwrap_or_default().to_string();
   stats
      .iter()
      .map(|stat| (name_of(stat).to_string(), transfer(stat)))
      .collect()
}

/// Reads a layout that stands alone.
pub fn load_fixture(data: &Json, at: &str, limits: &LayoutLimits) -> Outcome<Transfer> {
   check_keys(data, &["schema", "stats", "monster_layout"], at)?;

   if data.text("schema") != Some(FIXTURE_SCHEMA) {
      refuse!("{at}: schema must be {}", repr_text(FIXTURE_SCHEMA));
   }

   let entries = data.entries("stats");

   if entries.is_empty() {
      refuse!("{at}: stats must list at least one stat");
   }

   let mut stats = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      check_keys(entry, &["name", "transfer"], &format!("{at}: stats[{index}]"))?;
      let name = name_of(entry).to_string();
      let transfer = entry.text("transfer").map_or(name.clone(), str::to_string);
      stats.push((name, transfer));
   }

   let limits = LayoutLimits {
      stat_count: stats.len() as i64,
      ..*limits
   };
   let layout = compile_layout(
      data.get("monster_layout"),
      &format!("{at}: monster_layout"),
      &limits,
   )?;
   compile_transfer(&layout, &stats, at)
}

impl Transfer {
   /// The roles of a transferred record: the engine's, then the custom ones by key.
   pub fn role_names(&self) -> Vec<&str> {
      let layout = &self.layout;
      let engine = ROLES
         .iter()
         .zip(&layout.offsets)
         .filter(|(_, offset)| **offset != ROLE_ABSENT)
         .map(|(role, _)| role.name);
      let custom = self
         .custom_order
         .iter()
         .map(|&index| layout.custom[index].name.as_str());
      engine.chain(custom).collect()
   }
}

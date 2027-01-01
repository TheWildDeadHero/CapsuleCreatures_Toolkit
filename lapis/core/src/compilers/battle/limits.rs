//! What the engine holds on each platform.

use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// The platforms games are built for. Those without limits of their own have the last one's.
pub const PLATFORMS: [&str; 5] = ["desktop", "headless", "gba", "dreamcast", "default"];

/// The platform data is checked for when none is named: the strictest.
pub const DEFAULT_PLATFORM: &str = "gba";

/// The limits of a platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformLimits {
   /// Stats of a creature.
   pub stats: i64,
   /// Bytes of a creature's record.
   pub record_bytes: i64,
   /// Creatures of a party.
   pub party_size: i64,
   /// Resources of a battler, hit points included.
   pub battler_resources: i64,
   /// Resources of a move.
   pub move_resources: i64,
   /// Passive slots of a species.
   pub passive_slots: i64,
   /// Pockets of the bag.
   pub pockets: i64,
   /// Slots of the bag.
   pub bag_slots: i64,
   /// Bytes of a save.
   pub save_bytes: i64,
   /// Storage boxes.
   pub boxes: i64,
   /// Slots of every box together.
   pub box_slots: i64,
   /// Bytes of the records in the boxes.
   pub storage_bytes: i64,
   /// Records one combination takes.
   pub combine_inputs: i64,
   /// Slots of a nursery.
   pub nursery_slots: i64,
   /// Nurseries.
   pub nurseries: i64,
   /// Contact lists.
   pub call_lists: i64,
   /// Ways to call.
   pub call_methods: i64,
   /// Contacts of every list together.
   pub contacts: i64,
}

/// The Game Boy Advance's limits.
const GBA: PlatformLimits = PlatformLimits {
   stats: 10,
   record_bytes: 100,
   party_size: 6,
   battler_resources: 4,
   move_resources: 2,
   passive_slots: 4,
   pockets: 8,
   bag_slots: 256,
   save_bytes: 65_536,
   boxes: 16,
   box_slots: 512,
   storage_bytes: 36_864,
   combine_inputs: 4,
   nursery_slots: 4,
   nurseries: 4,
   call_lists: 4,
   call_methods: 16,
   contacts: 128,
};

/// Every other platform's limits.
const OTHERS: PlatformLimits = PlatformLimits {
   stats: 32,
   record_bytes: 256,
   party_size: 8,
   battler_resources: 8,
   move_resources: 4,
   passive_slots: 8,
   pockets: 16,
   bag_slots: 1024,
   save_bytes: 262_144,
   boxes: 32,
   box_slots: 2048,
   storage_bytes: 131_072,
   combine_inputs: 8,
   nursery_slots: 8,
   nurseries: 8,
   call_lists: 8,
   call_methods: 32,
   contacts: 512,
};

/// The limits of a platform; the default one's when none is named.
pub fn platform_limits(platform: Option<&str>) -> Outcome<PlatformLimits> {
   let name = platform.unwrap_or(DEFAULT_PLATFORM);

   if !PLATFORMS.contains(&name) {
      refuse!(
         "unknown platform {} (platforms: {})",
         repr_text(name),
         PLATFORMS.join(", ")
      );
   }

   Ok(if name == DEFAULT_PLATFORM { GBA } else { OTHERS })
}

//! What the engine holds on each platform: what its target packages say.

use std::sync::LazyLock;

use crate::error::Outcome;
use crate::json::repr_text;
use crate::packages;
use crate::refuse;

/// The platforms data can be checked for.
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

/// The limits of a platform without a target package: the engine's own test builds are no targets.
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

/// The limits of each of [`PLATFORMS`].
static KNOWN: LazyLock<[PlatformLimits; PLATFORMS.len()]> = LazyLock::new(|| PLATFORMS.map(packaged));

/// The limits of a platform, by its packages.
fn packaged(platform: &str) -> PlatformLimits {
   let limit = |key: &str, other: i64| packages::limit(platform, key).unwrap_or(other);
   PlatformLimits {
      stats: limit("max_stats", OTHERS.stats),
      record_bytes: limit("max_record_bytes", OTHERS.record_bytes),
      party_size: limit("max_party_size", OTHERS.party_size),
      battler_resources: limit("max_battler_resources", OTHERS.battler_resources),
      move_resources: limit("max_move_resources", OTHERS.move_resources),
      passive_slots: limit("max_passive_slots", OTHERS.passive_slots),
      pockets: limit("max_pockets", OTHERS.pockets),
      bag_slots: limit("max_bag_slots", OTHERS.bag_slots),
      save_bytes: limit("max_save_bytes", OTHERS.save_bytes),
      boxes: limit("max_boxes", OTHERS.boxes),
      box_slots: limit("max_box_slots", OTHERS.box_slots),
      storage_bytes: limit("max_storage_bytes", OTHERS.storage_bytes),
      combine_inputs: limit("max_combine_inputs", OTHERS.combine_inputs),
      nursery_slots: limit("max_nursery_slots", OTHERS.nursery_slots),
      nurseries: limit("max_nurseries", OTHERS.nurseries),
      call_lists: limit("max_call_lists", OTHERS.call_lists),
      call_methods: limit("max_call_methods", OTHERS.call_methods),
      contacts: limit("max_contacts", OTHERS.contacts),
   }
}

/// The limits of a platform; the default one's when none is named.
pub fn platform_limits(platform: Option<&str>) -> Outcome<PlatformLimits> {
   let name = platform.unwrap_or(DEFAULT_PLATFORM);

   match PLATFORMS.iter().position(|known| *known == name) {
      Some(place) => Ok(KNOWN[place]),
      None => refuse!(
         "unknown platform {} (platforms: {})",
         repr_text(name),
         PLATFORMS.join(", ")
      ),
   }
}

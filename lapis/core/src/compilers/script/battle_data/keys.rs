//! The keys the battle's manifests and their records may have.

use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Schema of the content manifest.
pub const BATTLE_SCHEMA: &str = "capsule.battle/1";

/// Schema of the structure manifest.
pub const STRUCTURE_SCHEMA: &str = "capsule.structure/1";

/// The key of the content manifest that names the structure manifest.
pub const STRUCTURE_KEY: &str = "structure";

/// The keys of the content manifest.
pub const BATTLE_KEYS: [&str; 18] = [
   "schema",
   "id",
   "ruleset",
   STRUCTURE_KEY,
   "types",
   "moves",
   "passives",
   "items",
   "traits",
   "species",
   "presenters",
   "parties",
   "messages",
   "effects",
   "texts",
   "cues",
   "shops",
   "ai_profiles",
];

/// The keys of the structure manifest besides its schema.
pub const STRUCTURE_KEYS: [&str; 44] = [
   "monster_layout",
   "stats",
   "stages",
   "rules",
   "chart",
   "categories",
   "statuses",
   "volatiles",
   "weathers",
   "side_conditions",
   "field_conditions",
   "move_flags",
   "tags",
   "growth",
   "formats",
   "turn",
   "learn",
   "exp_policy",
   "generation",
   "terms",
   "resources",
   "category_by_type",
   "passive_slots",
   "species_fields",
   "hit_category_by_type",
   "pockets",
   "delayed_hits",
   "recruit",
   "storage",
   "transformation",
   "training",
   "weather_suppress_tag",
   "lead",
   "field_effects",
   "field_actions",
   "step_effects",
   "combine_methods",
   "eggs",
   "nursery",
   "nurseries",
   "calls",
   "transfer_eggs",
   "unowned_item_roll",
   "battle_context",
];

/// The keys of a combination method.
pub const COMBINE_METHOD: [&str; 19] = [
   "name",
   "label",
   "kind",
   "inputs",
   "odds",
   "fee",
   "tables",
   "results",
   "level",
   "moves",
   "afterwards",
   "held_items",
   "delivery",
   "allow_eggs",
   "from_boxes",
   "messages",
   "cycle_steps",
   "result_chooser",
   "lists",
];

/// The keys of a call method.
pub const CALL_METHOD: [&str; 11] = [
   "name",
   "label",
   "list",
   "direction",
   "check",
   "requires",
   "odds",
   "fee",
   "arrives",
   "rest",
   "changes",
];

/// Refuses anything but an object with known keys.
pub fn check(value: Option<&Json>, allowed: &[&str], at: &str) -> Outcome<()> {
   let Some(entries) = value.and_then(Json::as_object) else {
      refuse!("{at}: must be an object");
   };
   let mut unknown: Vec<&str> = entries
      .keys()
      .map(String::as_str)
      .filter(|key| !allowed.contains(key))
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!("{at}: unknown key(s) {}", unknown.join(", "));
   }

   Ok(())
}

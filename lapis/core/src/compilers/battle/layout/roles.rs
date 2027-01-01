//! The engine's record roles and the limits of a layout.

/// Stats of the layout the roles' own counts describe.
pub const DEFAULT_STAT_COUNT: i64 = 6;

/// Move slots of a layout that names none.
pub const DEFAULT_MOVE_SLOTS: i64 = 4;

/// Most move slots.
pub const MAX_MOVE_SLOTS: i64 = 8;

/// Party size of a layout that names none.
pub const DEFAULT_PARTY_SIZE: i64 = 6;

/// Roles a battle needs.
pub const REQUIRED_ROLES: [&str; 5] = ["species_key", "level", "experience", "moves", "primary_status"];

/// Most bytes of a record on the smallest platform.
pub const MAX_RECORD_BYTES: i64 = 100;

/// Largest party on the smallest platform.
pub const MAX_PARTY_SIZE: i64 = 6;

/// Most custom roles, stored and unstored.
pub const MAX_CUSTOM_ROLES: usize = 32;

/// Id of the first custom role.
pub const CUSTOM_ROLE_BASE: i64 = 0x80;

/// Most elements of a custom role.
pub const MAX_CUSTOM_COUNT: i64 = 255;

/// Widest element of a role.
pub const MAX_ROLE_BITS: i64 = 32;

/// Offset of a role the layout leaves out.
pub const ROLE_ABSENT: i64 = 0xFFFF;

/// Widest status id.
pub const MAX_STATUS_BITS: i64 = 6;

/// Status id bits a layout's hash takes as given.
pub const DEFAULT_STATUS_BITS: i64 = 4;

/// How many elements a role has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountRule {
   /// Its own count.
   One,
   /// One per stat.
   Stat,
   /// One per move slot.
   Move,
   /// What the layout chooses.
   Chosen,
   /// The role is a custom one now.
   Retired,
}

/// A role of the engine.
#[derive(Clone, Copy, Debug)]
pub struct Role {
   /// Its name.
   pub name: &'static str,
   /// Bits of an element.
   pub width: i64,
   /// Its elements.
   pub count: i64,
   /// What decides their number.
   pub rule: CountRule,
}

const fn role(name: &'static str, width: i64, count: i64, rule: CountRule) -> Role {
   Role {
      name,
      width,
      count,
      rule,
   }
}

/// Every role; its position is its id.
pub const ROLES: [Role; 24] = [
   role("species_key", 32, 1, CountRule::One),
   role("seed", 32, 1, CountRule::One),
   role("owner_id", 16, 1, CountRule::One),
   role("owner_secret", 16, 1, CountRule::Retired),
   role("experience", 24, 1, CountRule::One),
   role("level", 8, 1, CountRule::One),
   role("moves", 16, DEFAULT_MOVE_SLOTS, CountRule::Move),
   role("pp", 7, DEFAULT_MOVE_SLOTS, CountRule::Move),
   role("pp_ups", 2, DEFAULT_MOVE_SLOTS, CountRule::Move),
   role("stat_genes", 5, DEFAULT_STAT_COUNT, CountRule::Stat),
   role("stat_training", 8, DEFAULT_STAT_COUNT, CountRule::Stat),
   role("stat_awaken", 8, DEFAULT_STAT_COUNT, CountRule::Stat),
   role("trait", 5, 1, CountRule::One),
   role("passive_selector", 4, 1, CountRule::One),
   role("held_item", 16, 1, CountRule::One),
   role("current_hp", 16, 1, CountRule::One),
   role("primary_status", 8, 1, CountRule::One),
   role("friendship", 8, 1, CountRule::Retired),
   role("form", 8, 1, CountRule::Retired),
   role("nicknamed", 1, 1, CountRule::Retired),
   role("nickname", 8, 12, CountRule::Chosen),
   role("owner_name", 8, 12, CountRule::Retired),
   role("capture_device", 32, 1, CountRule::Retired),
   role("text_language", 8, 1, CountRule::One),
];

/// The widest element a layout can choose for a role; the others' widths are fixed.
const MOST_BITS: [(&str, i64); 15] = [
   ("seed", 32),
   ("owner_id", 32),
   ("experience", 32),
   ("level", 8),
   ("moves", 16),
   ("pp", 8),
   ("pp_ups", 8),
   ("stat_genes", 8),
   ("stat_training", 8),
   ("stat_awaken", 8),
   ("trait", 8),
   ("passive_selector", 8),
   ("held_item", 16),
   ("current_hp", 16),
   ("text_language", 8),
];

/// The most elements a layout can choose for a role; the others' counts are fixed.
const MOST_ELEMENTS: [(&str, i64); 1] = [("nickname", 12)];

/// The id of a role of the engine.
pub fn role_id(name: &str) -> Option<usize> {
   ROLES.iter().position(|role| role.name == name)
}

/// A role of the engine by name.
pub fn engine_role(name: &str) -> Option<&'static Role> {
   ROLES.iter().find(|role| role.name == name)
}

/// Whether a role was the engine's and is a custom one now.
pub fn is_retired(name: &str) -> bool {
   engine_role(name).is_some_and(|role| role.rule == CountRule::Retired)
}

/// Whether a role has one element per stat.
pub fn is_per_stat(name: &str) -> bool {
   engine_role(name).is_some_and(|role| role.rule == CountRule::Stat)
}

/// The roles with one element per stat.
pub fn per_stat_roles() -> impl Iterator<Item = &'static str> {
   ROLES
      .iter()
      .filter(|role| role.rule == CountRule::Stat)
      .map(|role| role.name)
}

/// The widest element a layout can choose, when it can choose.
pub fn chosen_width_limit(name: &str) -> Option<i64> {
   MOST_BITS
      .iter()
      .find(|(own, _)| *own == name)
      .map(|(_, most)| *most)
}

/// The most elements a layout can choose, when it can choose.
pub fn chosen_count_limit(name: &str) -> Option<i64> {
   MOST_ELEMENTS
      .iter()
      .find(|(own, _)| *own == name)
      .map(|(_, most)| *most)
}

/// The widest element of an engine role.
pub fn widest(role: &Role) -> i64 {
   chosen_width_limit(role.name).unwrap_or(role.width)
}

/// The most elements of an engine role.
pub fn most_elements(role: &Role) -> i64 {
   chosen_count_limit(role.name).unwrap_or(role.count)
}

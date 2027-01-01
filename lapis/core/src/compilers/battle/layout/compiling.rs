//! Compiles a layout: packs its roles into bits and hashes it.

use indexmap::IndexMap;

use super::keys::{Hash, check_key_collisions, name_hash, role_key};
use super::roles::*;
use super::{CustomRole, Layout, highest};
use crate::compilers::battle::common::{check_keys, integer, is_lower_name, joined};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Hash tag of a per-stat role's stat count.
const STAT_COUNT_TAG: i64 = 0x100;

/// Hash tag of a role's chosen width.
const WIDTH_TAG: i64 = 0x200;

/// Hash tag of a role's count where it is not the usual one.
const COUNT_TAG: i64 = 0x300;

/// Hash tag that begins a custom role.
const CUSTOM_TAG: i64 = 0x400;

/// Hash tag of an unusual party size.
const PARTY_SIZE_TAG: i64 = 0x500;

/// Hash tag of an unusual width of status ids.
const STATUS_BITS_TAG: i64 = 0x600;

/// Hash tag before each role of the party's part.
const PARTY_ROLE_TAG: i64 = 0x700;

/// Automatic status ids take the role's width divided by this.
const STATUS_SHARE: i64 = 2;

/// Bits of a byte.
const BYTE_BITS: i64 = 8;

/// Bits of a word; records are stored in whole ones.
const WORD_BITS: i64 = 32;

/// Bytes of a word.
const WORD_BYTES: i64 = 4;

/// The word that lets the engine choose the width of status ids.
pub const AUTOMATIC: &str = "auto";

/// Keys a battle's layout must state.
const REQUIRED_KEYS: [&str; 2] = ["party_size", "move_slots"];

/// The keys of a layout.
const LAYOUT_KEYS: [&str; 5] = [
   "party_size",
   "move_slots",
   "roles",
   "transfer_defaults",
   "status_bits",
];

/// The keys of an engine role's entry.
const ROLE_KEYS: [&str; 4] = ["role", "width", "count", "party"];

/// The keys of a custom role's entry.
const CUSTOM_KEYS: [&str; 6] = ["custom", "width", "count", "default", "stored", "party"];

/// What a layout is compiled for.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
   /// Most bytes of a record.
   pub record_bytes: i64,
   /// Largest party.
   pub party_size: i64,
   /// The stats of the battle.
   pub stat_count: i64,
   /// The statuses of the battle.
   pub status_count: i64,
   /// Whether battles use the records, so some roles have to be there.
   pub is_battle: bool,
}

impl Default for Limits {
   fn default() -> Self {
      Self {
         record_bytes: MAX_RECORD_BYTES,
         party_size: MAX_PARTY_SIZE,
         stat_count: DEFAULT_STAT_COUNT,
         status_count: 0,
         is_battle: true,
      }
   }
}

/// Checks that a battle states its party size and move slots.
pub fn require_counts(layout: Option<&Json>, at: &str) -> Outcome<()> {
   let Some(given) = layout.and_then(Json::as_object) else {
      refuse!(
         "{at}: an object {{\"party_size\": n, \"move_slots\": n, \"roles\": [...]}} (a battle states its party size \
          and move slots)"
      );
   };
   let missing: Vec<&str> = REQUIRED_KEYS
      .into_iter()
      .filter(|key| !given.contains_key(*key))
      .collect();

   if !missing.is_empty() {
      refuse!("{at}: needs {} (no default)", missing.join(", "));
   }

   Ok(())
}

/// The bits of status ids: half the role, or what the layout chooses.
pub fn status_id_bits(choice: Option<&Json>, count: i64, at: &str) -> Outcome<i64> {
   let width = engine_role("primary_status").map_or(0, |role| role.width);
   let need = i64::from(i64::BITS - count.leading_zeros()).max(1);

   if need > MAX_STATUS_BITS {
      refuse!("{at}: {count} statuses need {need} status bits; at most {MAX_STATUS_BITS}");
   }

   let Some(choice) = choice.filter(|choice| choice.as_text() != Some(AUTOMATIC)) else {
      return Ok((width / STATUS_SHARE).min(MAX_STATUS_BITS).max(need));
   };
   let bits = integer(choice, 1, width.min(MAX_STATUS_BITS), at)?;

   if bits < need {
      refuse!(
         "{at}: {bits} bits hold ids up to {}, the data has {count} statuses",
         highest(bits)
      );
   }

   Ok(bits)
}

/// Whether only party members have a role.
fn is_party_entry(entry: &Json, at: &str) -> Outcome<bool> {
   let Some(party) = entry.get("party") else {
      return Ok(false);
   };
   let Some(party) = party.as_bool() else {
      refuse!("{at}.party: true (only party members hold it) or false");
   };

   if party && entry.get("stored").and_then(Json::as_bool) == Some(false) {
      refuse!("{at}: an unstored role takes no record bits, so it has no part");
   }

   Ok(party)
}

/// A custom role's entry, and whether the record stores it.
fn custom_entry(entry: &Json, at: &str) -> Outcome<(CustomRole, bool)> {
   check_keys(entry, &CUSTOM_KEYS, at)?;
   let given = entry.get("custom").unwrap_or(&Json::Null);
   let Some(name) = given.as_text().filter(|name| is_lower_name(name)) else {
      refuse!(
         "{at}: custom must be a lower-case identifier, got {}",
         repr(given)
      );
   };

   if engine_role(name).is_some() && !is_retired(name) {
      refuse!("{at}: {} is an engine role (list it by name)", repr_text(name));
   }

   let Some(width) = entry.get("width") else {
      refuse!("{at}: a custom role needs a width (1-{MAX_ROLE_BITS} bits)");
   };
   let number = |key: &str, missing: i64, range: (i64, i64)| {
      let value = entry.get(key).cloned().unwrap_or(missing.into());
      integer(&value, range.0, range.1, &format!("{at}.{key}"))
   };
   let width = integer(width, 1, MAX_ROLE_BITS, &format!("{at}.width"))?;
   let count = number("count", 1, (1, MAX_CUSTOM_COUNT))?;
   let default = number("default", 0, (0, highest(width)))?;
   let Some(is_stored) = entry.get("stored").map_or(Some(true), Json::as_bool) else {
      refuse!("{at}.stored: true (the record holds it) or false (computed on read)");
   };
   let role = CustomRole {
      name: name.to_string(),
      id: 0,
      offset: None,
      width,
      count,
      default,
      transfer_key: role_key(name),
   };
   Ok((role, is_stored))
}

/// What an entry of the layout names.
enum Entry {
   /// A role of the engine.
   Engine(usize),
   /// A role of the game's own, and whether the record stores it.
   Custom(CustomRole, bool),
}

fn read_entry(entry: &Json, at: &str) -> Outcome<Entry> {
   if entry.has("custom") {
      let (role, is_stored) = custom_entry(entry, at)?;
      return Ok(Entry::Custom(role, is_stored));
   }

   let mut given = entry;

   if entry.as_object().is_some() {
      check_keys(entry, &ROLE_KEYS, at)?;
      given = entry.get("role").unwrap_or(&Json::Null);

      if given.as_text().is_some_and(is_retired) {
         let name = repr(given);
         refuse!("{at}: {name} is a custom role now: {{\"custom\": {name}, \"width\": ...}}");
      }
   }

   match given.as_text().and_then(role_id) {
      Some(id) if ROLES[id].rule == CountRule::Retired => {
         let role = CustomRole {
            name: ROLES[id].name.to_string(),
            id: 0,
            offset: None,
            width: ROLES[id].width,
            count: ROLES[id].count,
            default: 0,
            transfer_key: role_key(ROLES[id].name),
         };
         Ok(Entry::Custom(role, true))
      }
      Some(id) => Ok(Entry::Engine(id)),
      None => {
         let known = ROLES.iter().filter(|role| role.rule != CountRule::Retired);
         refuse!(
            "{at}: unknown role {} (engine roles: {}; or {{\"custom\": name, \"width\": bits}})",
            repr(given),
            joined(known.map(|role| role.name), "")
         )
      }
   }
}

/// Packs roles one after another.
struct Packer {
   layout: Layout,
   hash: Hash,
}

impl Packer {
   fn new(limits: &Limits, move_slots: i64, party_size: i64, status_bits: i64) -> Self {
      let counts = ROLES.iter().map(|role| match role.rule {
         CountRule::Stat => limits.stat_count,
         CountRule::Move => move_slots,
         _ => role.count,
      });
      let layout = Layout {
         offsets: vec![ROLE_ABSENT; ROLES.len()],
         widths: ROLES.iter().map(|role| role.width).collect(),
         counts: counts.collect(),
         custom: Vec::new(),
         unstored: Vec::new(),
         ids: IndexMap::new(),
         bytes: 0,
         box_bytes: 0,
         hash: 0,
         record_hash: 0,
         bits: 0,
         roles: Vec::new(),
         party_roles: Vec::new(),
         stat_count: limits.stat_count,
         move_slots,
         party_size,
         status_bits,
         transfer_defaults: IndexMap::new(),
      };
      Self {
         layout,
         hash: Hash::default(),
      }
   }

   fn check_new(&self, name: &str, is_custom: bool, at: &str) -> Outcome<()> {
      let layout = &self.layout;

      if layout.roles.iter().any(|own| own == name) || layout.is_unstored(name) {
         refuse!("{at}: role {} listed twice", repr_text(name));
      }

      if is_custom && layout.custom.len() + layout.unstored.len() >= MAX_CUSTOM_ROLES {
         refuse!("{at}: at most {MAX_CUSTOM_ROLES} custom roles (stored and unstored)");
      }

      Ok(())
   }

   fn note(&mut self, name: &str, is_party: bool) {
      self.layout.roles.push(name.to_string());

      if is_party {
         self.layout.party_roles.push(name.to_string());
         self.hash.fold(PARTY_ROLE_TAG);
      }
   }

   /// Takes bits; a role of a byte or more begins on a byte.
   fn take(&mut self, size: i64) -> i64 {
      if size >= BYTE_BITS {
         self.layout.bits = whole_units(self.layout.bits, BYTE_BITS) * BYTE_BITS;
      }

      let offset = self.layout.bits;
      self.layout.bits += size;
      offset
   }

   fn custom(&mut self, mut role: CustomRole, is_stored: bool, is_party: bool, at: &str) -> Outcome<()> {
      self.check_new(&role.name, true, at)?;

      if !is_stored {
         self.layout.unstored.push(role);
         return Ok(());
      }

      self.note(&role.name, is_party);
      let old =
         role_id(&role.name).filter(|&id| (role.width, role.count) == (ROLES[id].width, ROLES[id].count));

      match old {
         Some(id) => self.hash.fold(id as i64),
         None => {
            for value in [CUSTOM_TAG, name_hash(&role.name), role.width, role.count] {
               self.hash.fold(value);
            }
         }
      }

      role.id = CUSTOM_ROLE_BASE + self.layout.custom.len() as i64;
      role.offset = Some(self.take(role.width * role.count));
      self.layout.custom.push(role);
      Ok(())
   }

   fn engine(&mut self, id: usize, entry: &Json, is_party: bool, at: &str) -> Outcome<()> {
      let role = &ROLES[id];
      let shown = repr_text(role.name);
      self.check_new(role.name, false, at)?;
      self.note(role.name, is_party);
      let chosen = entry.get("width");

      if let Some(width) = chosen {
         let Some(most) = chosen_width_limit(role.name) else {
            refuse!("{at}: the width of role {shown} is fixed ({} bits)", role.width);
         };
         self.layout.widths[id] = integer(width, 1, most, &format!("{at}.width"))?;
      }

      if let Some(count) = entry.get("count") {
         let Some(most) = chosen_count_limit(role.name) else {
            let fixed = match role.rule {
               CountRule::Move => "move_slots",
               CountRule::Stat => "stats",
               _ => "1",
            };
            refuse!("{at}: the count of role {shown} is fixed by the layout ({fixed})");
         };
         self.layout.counts[id] = integer(count, 1, most, &format!("{at}.count"))?;
      }

      let (width, count) = (self.layout.widths[id], self.layout.counts[id]);
      self.layout.offsets[id] = self.take(width * count);
      self.hash.fold(id as i64);

      if role.rule == CountRule::Stat && self.layout.stat_count != DEFAULT_STAT_COUNT {
         self.hash.fold(STAT_COUNT_TAG | self.layout.stat_count);
      }

      if width != role.width {
         self.hash.fold(WIDTH_TAG | width);
      }

      if matches!(role.rule, CountRule::Move | CountRule::Chosen) && count != role.count {
         self.hash.fold(COUNT_TAG | count);
      }

      Ok(())
   }

   /// Ends the part every record has; what follows begins on a word.
   fn begin_party_part(&mut self) {
      self.layout.box_bytes = whole_units(self.layout.bits, WORD_BITS) * WORD_BYTES;
      self.layout.bits = self.layout.box_bytes * BYTE_BITS;
   }

   fn finish_hash(&mut self) {
      let mut record = self.hash;

      if self.layout.party_size != DEFAULT_PARTY_SIZE {
         self.hash.fold(PARTY_SIZE_TAG | self.layout.party_size);
      }

      if self.layout.status_bits != DEFAULT_STATUS_BITS {
         self.hash.fold(STATUS_BITS_TAG | self.layout.status_bits);
         record.fold(STATUS_BITS_TAG | self.layout.status_bits);
      }

      self.layout.hash = self.hash.value();
      self.layout.record_hash = record.value();
   }

   fn finish_ids(&mut self) {
      let first = CUSTOM_ROLE_BASE + self.layout.custom.len() as i64;

      for (index, role) in self.layout.unstored.iter_mut().enumerate() {
         role.id = first + index as i64;
      }

      let layout = &self.layout;
      let id = |name: &String| {
         let custom = layout.custom.iter().find(|role| role.name == *name);
         custom.map(|role| role.id).or(role_id(name).map(|id| id as i64))
      };
      let stored = layout
         .roles
         .iter()
         .filter_map(|name| Some((name.clone(), id(name)?)));
      let unstored = layout.unstored.iter().map(|role| (role.name.clone(), role.id));
      let ids: IndexMap<String, i64> = stored.chain(unstored).collect();
      self.layout.ids = ids;
   }
}

/// How many units some bits need.
fn whole_units(bits: i64, unit: i64) -> i64 {
   (bits + unit - 1) / unit
}

/// Compiles a layout.
pub fn compile_layout(source: Option<&Json>, at: &str, limits: &Limits) -> Outcome<Layout> {
   let nothing = Json::Object(Default::default());
   let source = source.unwrap_or(&Json::Null);
   let is_object = source.as_object().is_some();
   let settings = if is_object { source } else { &nothing };

   if is_object {
      check_keys(source, &LAYOUT_KEYS, at)?;
   }

   let number = |key: &str, missing: i64, most: i64| {
      let value = settings.get(key).cloned().unwrap_or(missing.into());
      integer(&value, 1, most, &format!("{at}.{key}"))
   };
   let move_slots = number("move_slots", DEFAULT_MOVE_SLOTS, MAX_MOVE_SLOTS)?;
   let party_size = if is_object {
      number("party_size", DEFAULT_PARTY_SIZE, limits.party_size)?
   } else {
      DEFAULT_PARTY_SIZE
   };
   let roles = if is_object {
      source.get("roles")
   } else {
      Some(source)
   };
   let place = if is_object {
      format!("{at}.roles")
   } else {
      at.to_string()
   };
   let status_bits = status_id_bits(
      settings.get("status_bits"),
      limits.status_count,
      &format!("{place}: status_bits"),
   )?;

   if party_size > limits.party_size {
      refuse!(
         "{place}: a party of {party_size}, the engine holds at most {}",
         limits.party_size
      );
   }

   let Some(entries) = roles.and_then(Json::as_array).filter(|list| !list.is_empty()) else {
      refuse!("{place}: a list of role entries");
   };
   let mut packer = Packer::new(limits, move_slots, party_size, status_bits);
   pack(&mut packer, entries, &place)?;
   check_size(&packer.layout, limits, &place)?;
   let custom: Vec<&str> = packer
      .layout
      .custom
      .iter()
      .map(|role| role.name.as_str())
      .collect();
   check_key_collisions(&custom, role_key, "custom roles", &place)?;
   let defaults = settings.get("transfer_defaults").unwrap_or(&nothing);
   packer.layout.transfer_defaults =
      transfer_defaults(defaults, &packer.layout, &format!("{at}.transfer_defaults"))?;
   packer.finish_ids();
   Ok(packer.layout)
}

/// Packs every role: those every record has, then the party's.
fn pack(packer: &mut Packer, entries: &[Json], at: &str) -> Outcome<()> {
   let mut in_boxes = Vec::new();
   let mut in_parties = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}[{index}]");

      if is_party_entry(entry, &place)? {
         in_parties.push((entry, place));
      } else {
         in_boxes.push((entry, place));
      }
   }

   let has_party_part = !in_parties.is_empty();

   for (is_party, group) in [(false, in_boxes), (true, in_parties)] {
      if is_party && has_party_part {
         packer.begin_party_part();
      }

      for (entry, place) in group {
         match read_entry(entry, &place)? {
            Entry::Custom(role, is_stored) => packer.custom(role, is_stored, is_party, &place)?,
            Entry::Engine(id) => packer.engine(id, entry, is_party, &place)?,
         }
      }
   }

   packer.finish_hash();
   packer.layout.bytes = whole_units(packer.layout.bits, WORD_BITS) * WORD_BYTES;

   if !has_party_part {
      packer.layout.box_bytes = packer.layout.bytes;
   }

   Ok(())
}

fn check_size(layout: &Layout, limits: &Limits, at: &str) -> Outcome<()> {
   let missing: Vec<&str> = REQUIRED_ROLES
      .into_iter()
      .filter(|name| !layout.roles.iter().any(|own| own == name))
      .collect();

   if limits.is_battle && !missing.is_empty() {
      refuse!("{at}: battles need the role(s) {}", missing.join(", "));
   }

   if layout.bytes > limits.record_bytes {
      refuse!(
         "{at}: the record needs {} bytes, the engine stores at most {}",
         layout.bytes,
         limits.record_bytes
      );
   }

   Ok(())
}

/// What the per-stat roles of a stat another game does not have get.
fn transfer_defaults(
   source: &Json,
   layout: &Layout,
   at: &str,
) -> Outcome<IndexMap<String, IndexMap<String, i64>>> {
   let Some(stats) = source.as_object() else {
      refuse!("{at}: an object {{stat name: value or {{per-stat role: value}}}}");
   };
   let held: Vec<&str> = per_stat_roles()
      .filter(|name| layout.role(name).is_some())
      .collect();
   let mut defaults = IndexMap::new();

   for (stat, given) in stats {
      let place = format!("{at}.{stat}");
      let own: Vec<(&str, &Json)> = match given.as_object() {
         Some(roles) => roles.iter().map(|(role, value)| (role.as_str(), value)).collect(),
         None => held.iter().map(|role| (*role, given)).collect(),
      };

      if let Some((role, _)) = own.iter().find(|(role, _)| !held.contains(role)) {
         let known = joined(&held, "none");
         return Err(StudioError::new(format!(
            "{place}: {} is no per-stat role of the layout ({known})",
            repr_text(role)
         )));
      }

      let mut values = IndexMap::new();

      for (role, value) in own {
         let most = layout.highest_value(role);
         values.insert(
            role.to_string(),
            integer(value, 0, most, &format!("{place}.{role}"))?,
         );
      }

      defaults.insert(stat.clone(), values);
   }

   Ok(defaults)
}

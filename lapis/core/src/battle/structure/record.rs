//! The record of a creature: the roles its layout stores, one after the other. The engine's roles have fixed ids; a
//! game's own get theirs by their place among each other, the ones computed on read after the stored ones. The size
//! and the hash come from the compiled layout: with another hash, games saved before no longer load.

use crate::battle::project::BattleProject;
use crate::battle::renames::REFERENCES_SHOWN;
use crate::battle::rules::{LAYOUT_KEY, compile_unbounded, role_name};
use crate::compilers::battle::layout::{
   CUSTOM_ROLE_BASE, CountRule, MAX_CUSTOM_COUNT, MAX_MOVE_SLOTS, MAX_ROLE_BITS, REQUIRED_ROLES, ROLES,
   chosen_count_limit, chosen_width_limit, engine_role, is_retired, most_elements, role_id, role_key,
   stat_key, widest,
};
use crate::compilers::battle::limits::platform_limits;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, plain, repr};
use crate::refuse;

/// The layout's key of the creatures a party holds.
pub const PARTY_SIZE_KEY: &str = "party_size";

/// The layout's key of the moves a creature knows.
pub const MOVE_SLOTS_KEY: &str = "move_slots";

/// The layout's key of its roles.
pub(super) const ROLES_KEY: &str = "roles";

/// The key that names an engine role.
pub(super) const ROLE_KEY: &str = "role";

/// The key that names a role of the game's own.
pub(super) const CUSTOM_KEY: &str = "custom";

/// The key of an element's bits.
pub const WIDTH_KEY: &str = "width";

/// The key of a role's elements.
pub const COUNT_KEY: &str = "count";

/// The key of what a new record has.
pub const DEFAULT_KEY: &str = "default";

/// The key of whether the record holds a role.
pub(super) const STORED_KEY: &str = "stored";

/// What can be set of a role.
pub const ROLE_FIELDS: [&str; 3] = [WIDTH_KEY, COUNT_KEY, DEFAULT_KEY];

/// How a role that other games find by its id is shown.
const TRANSFER_BY_ID: &str = "by ID";

/// How a role that other games do not get is shown.
const TRANSFER_UNSTORED: &str = "(computed on read: not transferred)";

/// What the keys of roles are made of.
const ROLE_KEY_PREFIX: &str = "role:";

/// What a role of a layout is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleKind {
   /// One of the engine's.
   Engine,
   /// The game's own.
   Custom,
   /// The engine knows none of that name.
   Unknown,
}

impl RoleKind {
   /// Its word.
   pub fn word(self) -> &'static str {
      match self {
         Self::Engine => "engine",
         Self::Custom => "custom",
         Self::Unknown => "unknown",
      }
   }
}

/// What decides how many elements a role has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleCount {
   /// The engine's rule.
   Engine(CountRule),
   /// The layout: the role is the game's own.
   Custom,
}

impl RoleCount {
   /// Its word.
   pub fn word(self) -> &'static str {
      match self {
         Self::Custom => "custom",
         Self::Engine(CountRule::One) => "one",
         Self::Engine(CountRule::Stat) => "stat",
         Self::Engine(CountRule::Move) => "move",
         Self::Engine(CountRule::Chosen) => "chosen",
         Self::Engine(CountRule::Retired) => "retired",
      }
   }
}

/// A role of the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleRow {
   /// Its name.
   pub name: String,
   /// What it is.
   pub kind: RoleKind,
   /// Its id.
   pub id: Option<i64>,
   /// Bits of an element, as written.
   pub width: Json,
   /// The most bits, when they can be chosen.
   pub most_width: Option<i64>,
   /// Its elements, as written.
   pub count: Json,
   /// The most elements, when they can be chosen.
   pub most_count: Option<i64>,
   /// What decides its elements.
   pub rule: Option<RoleCount>,
   /// What a new record has.
   pub default: Json,
   /// Whether the record holds it; else it is computed on read.
   pub is_stored: bool,
   /// Its bits in the record, when its width and count are numbers.
   pub bits: Option<i64>,
   /// Whether battles need it.
   pub is_required: bool,
   /// What other games find it by: each key with its number, when it has one.
   pub transfer: Vec<(String, Option<i64>)>,
}

impl RoleRow {
   /// What other games find the role by.
   pub fn transfer_text(&self, with_numbers: bool) -> String {
      if !self.is_stored {
         return TRANSFER_UNSTORED.to_string();
      }

      let shown = |(key, number): &(String, Option<i64>)| match number {
         Some(number) if with_numbers && self.kind == RoleKind::Custom => {
            format!("{key} {}", hash_text(Some(*number)))
         }
         _ => key.clone(),
      };
      let keys: Vec<String> = self.transfer.iter().map(shown).collect();

      if keys.is_empty() {
         "-".to_string()
      } else {
         keys.join(", ")
      }
   }

   /// The id as shown.
   pub fn id_text(&self) -> String {
      self.id.map_or("?".to_string(), |id| format!("0x{id:02X}"))
   }

   /// The role in a line.
   fn line(&self, index: usize) -> String {
      let shape = match self.bits {
         Some(_) => format!("{} bit(s) x {}", plain(&self.width), plain(&self.count)),
         None => "bad shape".to_string(),
      };
      let mut line = format!(
         "{index} {} [{} {}] {shape}",
         self.name,
         self.kind.word(),
         self.id_text()
      );

      if let Some(rule) = self.rule {
         line += &format!(" ({})", rule.word());
      }

      if let Some(bits) = self.bits {
         line += &format!(" = {bits} bits");
      }

      if self.kind == RoleKind::Custom {
         line += &format!(" default {}", plain(&self.default));
      }

      if !self.is_stored {
         line += " unstored (computed on read)";
      }

      if self.is_required {
         line += " required";
      }

      format!("{line} transfer {}", self.transfer_text(true))
   }
}

/// A record as the engine lays it out, against what each platform holds.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutReport {
   /// Its bytes, its used bits and its hash, or why it does not compile.
   pub size: Result<RecordSize, String>,
   /// The roles computed on read.
   pub unstored: Vec<String>,
   /// Creatures of a party.
   pub party_size: i64,
   /// Moves of a creature.
   pub move_slots: i64,
   /// The most bytes of each platform.
   pub most_bytes: Vec<(String, i64)>,
   /// What the platforms do not take.
   pub problems: Vec<String>,
   /// The hash of the saved layout.
   pub saved_hash: Option<i64>,
}

/// The size of a compiled record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordSize {
   /// Its bytes.
   pub bytes: i64,
   /// Its used bits.
   pub bits: i64,
   /// Its hash.
   pub hash: i64,
}

impl LayoutReport {
   /// Whether games saved with the saved layout no longer load.
   pub fn is_hash_changed(&self) -> bool {
      match (&self.size, self.saved_hash) {
         (Ok(size), Some(saved)) => size.hash != saved,
         _ => false,
      }
   }

   /// How much of each platform's most bytes the record takes.
   pub fn budgets(&self) -> Vec<(String, i64, i64)> {
      let Ok(size) = self.size else {
         return Vec::new();
      };
      let most = self.most_bytes.iter();
      most
         .map(|(target, most)| (target.clone(), size.bytes, *most))
         .collect()
   }
}

/// A layout's hash as shown.
pub fn hash_text(hash: Option<i64>) -> String {
   hash.map_or("?".to_string(), |hash| format!("0x{hash:08X}"))
}

/// A number within bounds.
pub(super) fn whole_in(value: &Json, lowest: i64, highest: i64, what: &str) -> Outcome<i64> {
   match value
      .as_integer()
      .filter(|value| (lowest..=highest).contains(value))
   {
      Some(value) => Ok(value),
      None => refuse!(
         "{what}: a whole number from {lowest} to {highest} (got {})",
         repr(value)
      ),
   }
}

/// Whether an entry of a layout is a role of the game's own.
pub(super) fn is_custom(entry: &Json) -> bool {
   entry.has(CUSTOM_KEY) || entry.as_text().is_some_and(is_retired)
}

/// Whether the record holds the role of an entry.
pub(super) fn is_stored(entry: &Json) -> bool {
   !(entry.has(CUSTOM_KEY) && entry.get(STORED_KEY) == Some(&Json::Bool(false)))
}

/// The engine's roles a layout can list.
pub fn engine_roles() -> Vec<&'static str> {
   ROLES
      .iter()
      .filter(|role| role.rule != CountRule::Retired)
      .map(|role| role.name)
      .collect()
}

/// The most creatures a party holds on every platform of some.
pub fn most_party_size(targets: &[String]) -> Outcome<i64> {
   let most = targets
      .iter()
      .map(|target| Ok(platform_limits(Some(target))?.party_size))
      .collect::<Outcome<Vec<i64>>>()?;
   Ok(most.into_iter().min().unwrap_or(1))
}

/// Writes a layout as an object that states its party size and move slots, in their order.
pub(super) fn object_form(data: &mut Json, party_size: i64, move_slots: i64) -> &mut Json {
   let given = data.get(LAYOUT_KEY);
   let is_stated = |key: &str| given.and_then(|layout| layout.integer(key)).is_some();

   if given.and_then(Json::as_object).is_none() {
      let roles = given.filter(|roles| roles.as_array().is_some());
      let layout = Json::object([
         (PARTY_SIZE_KEY, party_size.into()),
         (MOVE_SLOTS_KEY, move_slots.into()),
         (
            ROLES_KEY,
            roles.cloned().unwrap_or_else(|| Json::Array(Vec::new())),
         ),
      ]);
      data.set(LAYOUT_KEY, layout);
   } else if !is_stated(PARTY_SIZE_KEY) || !is_stated(MOVE_SLOTS_KEY) {
      let layout = data.object_or_new(LAYOUT_KEY);
      layout.set(PARTY_SIZE_KEY, party_size);
      layout.set(MOVE_SLOTS_KEY, move_slots);
      put_in_order(layout);
   }

   data.object_or_new(LAYOUT_KEY)
}

/// Puts the keys of a layout in their order.
fn put_in_order(layout: &mut Json) {
   let mut ordered = Json::object([]);

   for key in [PARTY_SIZE_KEY, MOVE_SLOTS_KEY, ROLES_KEY] {
      if let Some(value) = layout.get(key) {
         ordered.set(key, value.clone());
      }
   }

   for (key, value) in layout.as_object().into_iter().flatten() {
      if !ordered.has(key) {
         ordered.set(key, value.clone());
      }
   }

   *layout = ordered;
}

impl BattleProject {
   /// Whether the layout states one of its counts, as the engine wants it.
   pub fn is_layout_count_stated(&self, key: &str) -> bool {
      let layout = self.layout_value();
      layout.is_some_and(|layout| layout.integer(key).is_some())
   }

   /// The roles computed on read.
   pub fn unstored_roles(&self) -> Vec<String> {
      let entries = self.role_entries();
      let unstored = entries.iter().filter(|entry| !is_stored(entry));
      unstored
         .filter_map(|entry| role_name(entry).map(str::to_string))
         .collect()
   }

   /// The engine's roles the layout does not hold.
   pub fn free_engine_roles(&self) -> Vec<&'static str> {
      let held = self.role_names();
      let mut roles = engine_roles();
      roles.retain(|role| !held.iter().any(|own| own == role));
      roles
   }

   /// The roles of the layout, in record order.
   pub fn role_rows(&self) -> Vec<RoleRow> {
      let entries = self.role_entries();
      let is_stored_custom = |entry: &&Json| is_custom(entry) && is_stored(entry);
      let mut next_stored = CUSTOM_ROLE_BASE;
      let mut next_unstored = CUSTOM_ROLE_BASE + entries.iter().filter(is_stored_custom).count() as i64;
      let stats: Vec<String> = self.stat_rows().into_iter().map(|stat| stat.transfer).collect();
      let (stat_count, move_slots) = (self.stat_keys().len() as i64, self.move_slots());
      let mut rows = Vec::new();

      for entry in &entries {
         let name = role_name(entry);
         let own = |key: &str, usual: i64| entry.get(key).cloned().unwrap_or(Json::Integer(usual));
         let engine = name.and_then(engine_role);
         let is_stored = is_stored(entry);
         let mut row = RoleRow {
            name: name.unwrap_or("None").to_string(),
            kind: RoleKind::Unknown,
            id: None,
            width: Json::Null,
            most_width: None,
            count: Json::Null,
            most_count: None,
            rule: None,
            default: Json::Null,
            is_stored,
            bits: None,
            is_required: name.is_some_and(|name| REQUIRED_ROLES.contains(&name)),
            transfer: Vec::new(),
         };

         if is_custom(entry) {
            let next = if is_stored {
               &mut next_stored
            } else {
               &mut next_unstored
            };
            row.kind = RoleKind::Custom;
            row.id = Some(*next);
            *next += 1;
            (row.width, row.count, row.default) = match engine.filter(|_| entry.as_text().is_some()) {
               Some(old) => (old.width.into(), old.count.into(), 0.into()),
               None => (
                  entry.get(WIDTH_KEY).cloned().unwrap_or_default(),
                  own(COUNT_KEY, 1),
                  own(DEFAULT_KEY, 0),
               ),
            };
            row.most_width = Some(MAX_ROLE_BITS);
            row.most_count = Some(MAX_CUSTOM_COUNT);
            row.rule = Some(RoleCount::Custom);
         } else if let Some(role) = engine {
            row.kind = RoleKind::Engine;
            row.id = role_id(role.name).map(|id| id as i64);
            row.width = own(WIDTH_KEY, role.width);
            row.count = match role.rule {
               CountRule::Stat => stat_count.into(),
               CountRule::Move => move_slots.into(),
               _ => own(COUNT_KEY, role.count),
            };
            row.most_width = chosen_width_limit(role.name).map(|_| widest(role));
            row.most_count = chosen_count_limit(role.name).map(|_| most_elements(role));
            row.rule = Some(RoleCount::Engine(role.rule));
         }

         row.bits = row
            .width
            .as_integer()
            .zip(row.count.as_integer())
            .map(|(width, count)| if is_stored { width.saturating_mul(count) } else { 0 });
         row.transfer = match row.rule {
            _ if !is_stored => Vec::new(),
            None => Vec::new(),
            Some(RoleCount::Custom | RoleCount::Engine(CountRule::Retired)) => {
               vec![(
                  format!("{ROLE_KEY_PREFIX}{}", row.name),
                  Some(role_key(&row.name)),
               )]
            }
            Some(RoleCount::Engine(CountRule::Stat)) => stats
               .iter()
               .map(|stat| (stat.clone(), Some(stat_key(stat))))
               .collect(),
            Some(RoleCount::Engine(_)) => vec![(TRANSFER_BY_ID.to_string(), None)],
         };
         rows.push(row);
      }

      rows
   }

   /// The roles in lines.
   pub fn role_lines(&self) -> Vec<String> {
      let rows = self.role_rows();
      rows
         .iter()
         .enumerate()
         .map(|(index, row)| row.line(index))
         .collect()
   }

   /// The hash of the layout as it is saved.
   pub fn saved_layout_hash(&self) -> Option<i64> {
      let data = json::load(self.structure().path()).ok()?;
      let stats = data
         .entries("stats")
         .iter()
         .filter(|stat| stat.as_object().is_some());
      let layout = compile_unbounded(data.get(LAYOUT_KEY), stats.count()).ok()?;
      Some(layout.hash)
   }

   /// The record as the engine lays it out, against what some platforms hold.
   pub fn layout_report(&self, targets: &[String]) -> Outcome<LayoutReport> {
      let size = self.compile_record().map(|layout| RecordSize {
         bytes: layout.bytes,
         bits: layout.bits,
         hash: layout.hash,
      });
      let mut report = LayoutReport {
         size: size.map_err(|problem| problem.message().to_string()),
         unstored: self.unstored_roles(),
         party_size: self.party_size(),
         move_slots: self.move_slots(),
         most_bytes: Vec::new(),
         problems: Vec::new(),
         saved_hash: self.saved_layout_hash(),
      };

      for target in targets {
         let limits = platform_limits(Some(target))?;
         report.most_bytes.push((target.clone(), limits.record_bytes));

         if let Ok(size) = &report.size
            && size.bytes > limits.record_bytes
         {
            report.problems.push(format!(
               "{target}: the record needs {} bytes, the engine stores at most {}",
               size.bytes, limits.record_bytes
            ));
         }

         if report.party_size > limits.party_size {
            report.problems.push(format!(
               "{target}: a party of {}, the engine holds at most {}",
               report.party_size, limits.party_size
            ));
         }
      }

      Ok(report)
   }

   /// The record's size, its counts and each platform's budget in lines.
   pub fn layout_lines(&self, targets: &[String]) -> Outcome<Vec<String>> {
      let report = self.layout_report(targets)?;
      let mut lines = vec![match &report.size {
         Ok(size) => format!(
            "record: {} bytes ({} bits used), hash {}",
            size.bytes,
            size.bits,
            hash_text(Some(size.hash))
         ),
         Err(problem) => format!("layout does not compile: {problem}"),
      }];

      if !report.unstored.is_empty() {
         lines.push(format!(
            "unstored (computed on read: no bits, not in the hash): {}",
            report.unstored.join(", ")
         ));
      }

      let missing = |key: &str, text: &str| {
         let is_stated = self.is_layout_count_stated(key);
         if is_stated {
            String::new()
         } else {
            format!(" ({text} not stated: the engine refuses that)")
         }
      };
      lines.push(format!(
         "party size {}, move slots {}{}{}",
         report.party_size,
         report.move_slots,
         missing(PARTY_SIZE_KEY, "the party size is"),
         missing(MOVE_SLOTS_KEY, "the move slots are")
      ));
      let budgets = report.budgets().into_iter();
      lines.extend(budgets.map(|(target, used, most)| format!("{used}/{most} B {target}")));
      lines.extend(report.problems.iter().cloned());

      if report.is_hash_changed() {
         lines.push(format!(
            "warning: the layout hash differs from the saved file's ({}): old saves won't load",
            hash_text(report.saved_hash)
         ));
      }

      Ok(lines)
   }

   /// Makes a change of the layout; refused when the layout compiled before and does not after it.
   pub(super) fn guarded_layout<T>(&self, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
      let was_fine = self.compile_record().is_ok();
      let result = change()?;

      match self.compile_record() {
         Err(problem) if was_fine => Err(problem),
         _ => Ok(result),
      }
   }

   /// Changes the layout, written as an object.
   pub(super) fn amend_layout<T>(&self, change: impl FnOnce(&mut Json) -> T) -> T {
      let (party_size, move_slots) = (self.party_size(), self.move_slots());
      self.amend(LAYOUT_KEY, |data| {
         change(object_form(data, party_size, move_slots))
      })
   }

   /// Sets a count of the layout.
   fn set_layout_count(&self, key: &str, value: i64) -> Outcome<()> {
      self.guarded_layout(|| {
         self.amend_layout(|layout| {
            layout.set(key, value);
            put_in_order(layout);
         });
         Ok(())
      })
   }

   /// The members of each party.
   fn party_members(&self) -> Vec<(String, Vec<Json>)> {
      let parties = self.list("parties");
      let parties = parties.iter().filter(|party| party.as_object().is_some());
      parties
         .map(|party| {
            let name = party.get("name").map_or("None".to_string(), plain);
            (name, party.entries("members").to_vec())
         })
         .collect()
   }

   /// Sets how many moves a creature knows, inside a step of the battle; refused while a member has more. Tells
   /// whether that changes it.
   pub fn set_move_slots(&self, value: i64) -> Outcome<bool> {
      whole_in(&value.into(), 1, MAX_MOVE_SLOTS, MOVE_SLOTS_KEY)?;

      if value == self.move_slots() && self.is_layout_count_stated(MOVE_SLOTS_KEY) {
         return Ok(false);
      }

      let has_more = |member: &Json| member.entries("moves").len() as i64 > value;
      let mut over = Vec::new();

      for (party, members) in self.party_members() {
         let more = members.iter().enumerate().filter(|(_, member)| has_more(member));
         over.extend(more.map(|(index, _)| format!("{party} member {}", index + 1)));
      }

      if !over.is_empty() {
         over.truncate(REFERENCES_SHOWN);
         refuse!("{} name(s) more than {value} moves", over.join(", "));
      }

      self.set_layout_count(MOVE_SLOTS_KEY, value)?;
      Ok(true)
   }

   /// Sets how many creatures a party holds, inside a step of the battle; refused while a party or a format has more.
   /// Tells whether that changes it.
   pub fn set_party_size(&self, value: i64, targets: &[String]) -> Outcome<bool> {
      let what = format!("{PARTY_SIZE_KEY} (on {})", targets.join(", "));
      whole_in(&value.into(), 1, most_party_size(targets)?, &what)?;

      if value == self.party_size() && self.is_layout_count_stated(PARTY_SIZE_KEY) {
         return Ok(false);
      }

      let mut over: Vec<String> = self
         .party_members()
         .into_iter()
         .filter(|(_, members)| members.len() as i64 > value)
         .map(|(party, _)| party)
         .collect();
      let formats = self.list("formats");
      let larger = formats
         .iter()
         .filter(|format| format.integer("party_max").is_some_and(|most| most > value));
      over.extend(larger.map(|format| {
         let name = format.get("name").map_or("None".to_string(), plain);
         format!("format {name} (party_max)")
      }));
      drop(formats);

      if !over.is_empty() {
         over.truncate(REFERENCES_SHOWN);
         refuse!("{}: larger than a party of {value}", over.join(", "));
      }

      self.set_layout_count(PARTY_SIZE_KEY, value)?;
      Ok(true)
   }

   /// The place of a role in the layout.
   pub(super) fn role_place(&self, name: &str) -> Outcome<usize> {
      let entries = self.role_entries();

      match entries.iter().position(|entry| role_name(entry) == Some(name)) {
         Some(place) => Ok(place),
         None => Err(StudioError::new(format!(
            "the record holds no role {} (roles: {})",
            json::repr_text(name),
            super::listed(&self.role_names())
         ))),
      }
   }
}

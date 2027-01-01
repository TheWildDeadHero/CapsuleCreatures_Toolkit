//! The roles of a structure's creature record: which it holds, their numbers and their sizes. The battle compiler
//! packs the record and checks the rest.

use super::super::super::field_placeholders::{RecordRole, RecordRoles};
use super::super::super::manifests::{integer, integer_or, shown};
use super::{is_lower_name, keys};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// Stats of a battle that lists none.
const DEFAULT_STATS: usize = 6;

/// Moves of a creature when the layout names none.
const DEFAULT_MOVES: i64 = 4;

/// Most moves of a creature.
const MAX_MOVES: i64 = 8;

/// Members of a party when the layout names none.
const DEFAULT_PARTY: i64 = 6;

/// Most members of a party on any platform.
const MAX_PARTY: i64 = 8;

/// Most bytes of a record on any platform.
const MAX_RECORD_BYTES: usize = 256;

/// Most roles of the game's own.
const MAX_CUSTOM: usize = 32;

/// The number of the game's first own role.
const FIRST_CUSTOM: u32 = 0x80;

/// Most elements of a role of the game's own.
const MAX_CUSTOM_COUNT: i64 = 255;

/// Most bits of an element.
const MAX_WIDTH: i64 = 32;

/// Bits of a byte.
const BYTE: usize = 8;

/// Bits of a word; a record takes whole words.
const WORD: usize = 32;

/// How many elements a role has.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Count {
   One,
   /// One for each stat.
   Stats,
   /// One for each move.
   Moves,
   /// As many as the layout says, at most the number given here.
   Chosen,
   /// The role is one of the game's own now, of this shape.
   Retired,
}

/// The engine's roles, a role's number its place here: the name, an element's bits, the elements and how they are
/// counted, and the most bits a layout may give an element where it may choose.
const ROLES: [(&str, i64, usize, Count, Option<i64>); 24] = [
   ("species_key", 32, 1, Count::One, None),
   ("seed", 32, 1, Count::One, Some(32)),
   ("owner_id", 16, 1, Count::One, Some(32)),
   ("owner_secret", 16, 1, Count::Retired, None),
   ("experience", 24, 1, Count::One, Some(32)),
   ("level", 8, 1, Count::One, Some(8)),
   ("moves", 16, 4, Count::Moves, Some(16)),
   ("pp", 7, 4, Count::Moves, Some(8)),
   ("pp_ups", 2, 4, Count::Moves, Some(8)),
   ("stat_genes", 5, 6, Count::Stats, Some(8)),
   ("stat_training", 8, 6, Count::Stats, Some(8)),
   ("stat_awaken", 8, 6, Count::Stats, Some(8)),
   ("trait", 5, 1, Count::One, Some(8)),
   ("passive_selector", 4, 1, Count::One, Some(8)),
   ("held_item", 16, 1, Count::One, Some(16)),
   ("current_hp", 16, 1, Count::One, Some(16)),
   ("primary_status", 8, 1, Count::One, None),
   ("friendship", 8, 1, Count::Retired, None),
   ("form", 8, 1, Count::Retired, None),
   ("nicknamed", 1, 1, Count::Retired, None),
   ("nickname", 8, 12, Count::Chosen, None),
   ("owner_name", 8, 12, Count::Retired, None),
   ("capture_device", 32, 1, Count::Retired, None),
   ("text_language", 8, 1, Count::One, Some(8)),
];

/// The roles every battle needs.
const REQUIRED: [&str; 5] = ["species_key", "level", "experience", "moves", "primary_status"];

const LAYOUT_KEYS: [&str; 5] = [
   "party_size",
   "move_slots",
   "roles",
   "transfer_defaults",
   "status_bits",
];

const ROLE_KEYS: [&str; 4] = ["role", "width", "count", "party"];

const CUSTOM_KEYS: [&str; 6] = ["custom", "width", "count", "default", "stored", "party"];

/// The roles of the record a battle's structure describes.
pub fn record_roles(battle: &Json, at: &str) -> Outcome<RecordRoles> {
   let layout = battle.get("monster_layout");
   let stats = battle.list("stats").map_or(DEFAULT_STATS, Vec::len);
   let mut moves = DEFAULT_MOVES;
   let mut party_size = DEFAULT_PARTY;
   let mut entries = layout;
   let mut at = at.to_string();

   if let Some(layout) = layout.filter(|layout| layout.as_object().is_some()) {
      keys::check(Some(layout), &LAYOUT_KEYS, &at)?;
      moves = integer_or(
         layout,
         "move_slots",
         DEFAULT_MOVES,
         (1, MAX_MOVES),
         &format!("{at}.move_slots"),
      )?;
      party_size = integer_or(
         layout,
         "party_size",
         DEFAULT_PARTY,
         (1, MAX_PARTY),
         &format!("{at}.party_size"),
      )?;
      entries = layout.get("roles");
      at += ".roles";
   }

   let Some(entries) = entries
      .and_then(Json::as_array)
      .filter(|entries| !entries.is_empty())
   else {
      refuse!("{at}: a list of role entries");
   };
   let mut reader = Reader {
      stats,
      moves: moves as usize,
      custom: 0,
      bits: 0,
      names: Vec::new(),
      found: RecordRoles {
         roles: Default::default(),
         party_size,
      },
   };
   let mut parts = [Vec::new(), Vec::new()];

   for (i, entry) in entries.iter().enumerate() {
      let at = format!("{at}[{i}]");
      let is_party = is_party(entry, &at)?;
      parts[usize::from(is_party)].push((entry, at));
   }

   for (part, entries) in parts.iter().enumerate() {
      // The party's part of the record starts at a word.
      if part == 1 && !entries.is_empty() {
         reader.bits = reader.bits.next_multiple_of(WORD);
      }

      for (entry, at) in entries {
         reader.add(entry, at)?;
      }
   }

   let missing: Vec<&str> = REQUIRED
      .into_iter()
      .filter(|name| !reader.found.roles.contains_key(*name))
      .collect();

   if !missing.is_empty() {
      refuse!("{at}: battles need the role(s) {}", missing.join(", "));
   }

   let bytes = reader.bits.div_ceil(WORD) * (WORD / BYTE);

   if bytes > MAX_RECORD_BYTES {
      refuse!("{at}: the record needs {bytes} bytes, the engine stores at most {MAX_RECORD_BYTES}");
   }

   Ok(reader.found)
}

/// Whether only party members hold a role.
fn is_party(entry: &Json, at: &str) -> Outcome<bool> {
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

struct Reader {
   stats: usize,
   moves: usize,
   /// The game's own roles so far, the ones no record holds included.
   custom: usize,
   bits: usize,
   /// Every name so far.
   names: Vec<String>,
   found: RecordRoles,
}

impl Reader {
   fn add(&mut self, entry: &Json, at: &str) -> Outcome<()> {
      if entry.has("custom") {
         return self.add_custom(entry, at);
      }

      let name = if entry.as_object().is_some() {
         keys::check(Some(entry), &ROLE_KEYS, at)?;
         entry.get("role")
      } else {
         Some(entry)
      };
      let text = name.and_then(Json::as_text).unwrap_or_default();
      let known = ROLES.iter().position(|(known, ..)| *known == text);
      let Some(id) = known else {
         let own: Vec<&str> = ROLES
            .iter()
            .filter(|role| role.3 != Count::Retired)
            .map(|role| role.0)
            .collect();
         refuse!(
            "{at}: unknown role {} (engine roles: {}; or {{\"custom\": name, \"width\": bits}})",
            shown(name),
            own.join(", ")
         );
      };
      let (_, width, count, rule, widest) = ROLES[id];

      if rule == Count::Retired {
         if entry.as_object().is_some() {
            let shown = repr_text(text);
            refuse!("{at}: {shown} is a custom role now: {{\"custom\": {shown}, \"width\": ...}}");
         }

         self.check_name(text, at)?;
         return self.insert_custom(text, width as u32, count, true, at);
      }

      self.check_name(text, at)?;
      let mut width = width;
      let mut count = match rule {
         Count::Stats => self.stats,
         Count::Moves => self.moves,
         _ => count,
      };

      if entry.has("width") {
         let Some(widest) = widest else {
            refuse!(
               "{at}: the width of role {} is fixed ({width} bits)",
               repr_text(text)
            );
         };
         width = integer(entry.get("width"), 1, widest, &format!("{at}.width"))?;
      }

      if entry.has("count") {
         if rule != Count::Chosen {
            let by = match rule {
               Count::Moves => "move_slots",
               Count::Stats => "stats",
               _ => "1",
            };
            refuse!(
               "{at}: the count of role {} is fixed by the layout ({by})",
               repr_text(text)
            );
         }

         count = integer(entry.get("count"), 1, count as i64, &format!("{at}.count"))? as usize;
      }

      let role = RecordRole {
         id: id as u32,
         width: width as u32,
         count,
      };
      self.insert(text, role);
      Ok(())
   }

   fn check_name(&self, name: &str, at: &str) -> Outcome<()> {
      if self.names.iter().any(|known| known == name) {
         refuse!("{at}: role {} listed twice", repr_text(name));
      }

      Ok(())
   }

   fn insert(&mut self, name: &str, role: RecordRole) {
      let size = role.width as usize * role.count;

      // Roles of a byte or more start at a byte.
      if size >= BYTE {
         self.bits = self.bits.next_multiple_of(BYTE);
      }

      self.bits += size;
      self.names.push(name.to_string());
      self.found.roles.insert(name.to_string(), role);
   }

   fn insert_custom(
      &mut self,
      name: &str,
      width: u32,
      count: usize,
      is_stored: bool,
      at: &str,
   ) -> Outcome<()> {
      if self.custom >= MAX_CUSTOM {
         refuse!("{at}: at most {MAX_CUSTOM} custom roles (stored and unstored)");
      }

      self.custom += 1;

      if !is_stored {
         self.names.push(name.to_string());
         return Ok(());
      }

      let stored = self
         .found
         .roles
         .values()
         .filter(|role| role.id >= FIRST_CUSTOM)
         .count();
      let id = FIRST_CUSTOM + stored as u32;
      self.insert(name, RecordRole { id, width, count });
      Ok(())
   }

   fn add_custom(&mut self, entry: &Json, at: &str) -> Outcome<()> {
      keys::check(Some(entry), &CUSTOM_KEYS, at)?;
      let given = entry.get("custom");
      let Some(name) = given.and_then(Json::as_text).filter(|name| is_lower_name(name)) else {
         refuse!(
            "{at}: custom must be a lower-case identifier, got {}",
            shown(given)
         );
      };
      let is_engine = ROLES
         .iter()
         .any(|(known, _, _, rule, _)| *known == name && *rule != Count::Retired);

      if is_engine {
         refuse!("{at}: {} is an engine role (list it by name)", repr_text(name));
      }

      if !entry.has("width") {
         refuse!("{at}: a custom role needs a width (1-{MAX_WIDTH} bits)");
      }

      let width = integer(entry.get("width"), 1, MAX_WIDTH, &format!("{at}.width"))?;
      let count = integer_or(entry, "count", 1, (1, MAX_CUSTOM_COUNT), &format!("{at}.count"))?;
      let highest = (1i64 << width) - 1;
      integer_or(entry, "default", 0, (0, highest), &format!("{at}.default"))?;
      let Some(is_stored) = entry.get("stored").map_or(Some(true), Json::as_bool) else {
         refuse!("{at}.stored: true (the record holds it) or false (computed on read)");
      };
      self.check_name(name, at)?;
      self.insert_custom(name, width as u32, count as usize, is_stored, at)
   }
}

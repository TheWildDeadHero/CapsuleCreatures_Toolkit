//! Records that travel between games: a record as bytes, its form another game reads, and what that game makes of it.

use super::CompiledBattle;
use super::layout::{
   CountRule, MAX_ROLE_BITS, ROLE_ABSENT, ROLES, highest, is_per_stat, per_stat_roles, role_key,
};
use super::nursery::{EGG_TRANSFER_NAME, HATCHES_ON_TRANSFER};
use super::transfer::{TRANSFER_RAW_VERSION, TRANSFER_VERSION, Transfer};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// A value did not fit and became the highest that does.
pub const NARROWED: i64 = 0x01;

/// The record held something the receiver has no place for.
pub const DROPPED: i64 = 0x02;

/// The receiver has something the record did not hold.
pub const DEFAULTED: i64 = 0x04;

/// The record was not converted.
pub const RAW: i64 = 0x08;

/// The record is an egg and the receiver has no role for eggs.
pub const EGG: i64 = 0x10;

/// What the flags of an import are called.
const FLAG_NAMES: [(i64, &str); 5] = [
   (NARROWED, "narrowed"),
   (DROPPED, "dropped"),
   (DEFAULTED, "defaulted"),
   (RAW, "raw"),
   (EGG, "egg"),
];

/// The roles whose empty element has every bit set.
const FILLED_ROLES: [&str; 2] = ["moves", "nickname"];

/// Bits of a byte.
const BYTE_BITS: usize = 8;

/// Bytes of a key.
const KEY_BYTES: usize = 4;

/// Bytes of a role's width and count.
const SHAPE_BYTES: usize = 2;

/// Bytes before the mask of the engine's roles: the version and their number.
const HEADER_BYTES: usize = 2;

/// Bytes of the mask of the engine's roles.
const MASK_BYTES: usize = ROLES.len().div_ceil(BYTE_BITS);

/// Bytes before a record that is not converted: the version and the hash.
const RAW_HEADER_BYTES: usize = 1 + KEY_BYTES;

/// The input ends too early.
const TRUNCATED: &str = "Truncated";

/// The input holds roles no record has.
const BAD_SHAPE: &str = "BadShape";

/// A role a layout stores.
#[derive(Clone, Copy, Debug)]
struct Held<'a> {
   name: &'a str,
   /// Its place among the custom roles, or its id among the engine's.
   id: RoleId,
   offset: usize,
   width: i64,
   count: usize,
   default: i64,
}

/// What a role is found by: an engine role by its id, a custom one by its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoleId {
   Engine(usize),
   Custom(i64),
}

impl Held<'_> {
   fn is_per_stat(&self) -> bool {
      matches!(self.id, RoleId::Engine(_)) && is_per_stat(self.name)
   }

   fn is_filled(&self) -> bool {
      matches!(self.id, RoleId::Engine(_)) && FILLED_ROLES.contains(&self.name)
   }

   /// Whether it always has one element, so that its value is a number.
   fn is_single(&self) -> bool {
      match self.id {
         RoleId::Engine(id) => ROLES[id].rule == CountRule::One,
         RoleId::Custom(_) => self.count == 1,
      }
   }

   fn bits(&self) -> usize {
      self.width as usize * self.count
   }

   fn read(&self, record: &[u8], element: usize) -> i64 {
      read_bits(record, self.offset + element * self.width as usize, self.width)
   }

   fn write(&self, record: &mut [u8], element: usize, value: i64) {
      write_bits(
         record,
         self.offset + element * self.width as usize,
         self.width,
         value,
      );
   }
}

/// A role of a transferred record.
#[derive(Clone, Copy, Debug)]
struct Incoming {
   id: RoleId,
   width: i64,
   count: usize,
   bit: usize,
}

/// A transferred record's roles and the keys of its stats.
struct Parsed {
   roles: Vec<Incoming>,
   stats: Vec<i64>,
}

/// A record another game sent, as the receiver keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
   /// The record: a value for each of its roles.
   pub record: Json,
   /// What happened to it: [`NARROWED`] and the like.
   pub flags: i64,
   /// The receiver's roles the record held whole.
   pub received: Vec<String>,
}

/// The names of an import's flags.
pub fn flag_names(flags: i64) -> Vec<&'static str> {
   let set = FLAG_NAMES.into_iter().filter(|(bit, _)| flags & bit != 0);
   set.map(|(_, name)| name).collect()
}

/// Reads bits, the lowest first.
fn read_bits(data: &[u8], first: usize, width: i64) -> i64 {
   (0..width as usize).fold(0, |value, bit| {
      let at = first + bit;
      value | i64::from(data[at / BYTE_BITS] >> (at % BYTE_BITS) & 1) << bit
   })
}

/// Writes bits, the lowest first.
fn write_bits(data: &mut [u8], first: usize, width: i64, value: i64) {
   for bit in 0..width as usize {
      let at = first + bit;
      let mask = 1 << (at % BYTE_BITS);

      if value >> bit & 1 != 0 {
         data[at / BYTE_BITS] |= mask;
      } else {
         data[at / BYTE_BITS] &= !mask;
      }
   }
}

fn key_bytes(key: i64) -> [u8; KEY_BYTES] {
   (key as u32).to_le_bytes()
}

/// The input's first bytes; refused when it is shorter.
fn first_bytes(data: &[u8], count: usize) -> Outcome<&[u8]> {
   match data.get(..count) {
      Some(bytes) => Ok(bytes),
      None => refuse!("{TRUNCATED}"),
   }
}

fn read_keys(data: &[u8], at: &mut usize) -> Outcome<Vec<i64>> {
   let count = usize::from(first_bytes(data, *at + 1)?[*at]);
   let start = *at + 1;
   *at = start + count * KEY_BYTES;
   let bytes = &first_bytes(data, *at)?[start..];
   let keys: Vec<i64> = bytes
      .as_chunks::<KEY_BYTES>()
      .0
      .iter()
      .map(|key| read_bits(key, 0, (KEY_BYTES * BYTE_BITS) as i64))
      .collect();

   if !keys.is_sorted_by(|first, second| first < second) {
      refuse!("{BAD_SHAPE}");
   }

   Ok(keys)
}

/// Reads what a transferred record holds.
fn parse(data: &[u8]) -> Outcome<Parsed> {
   let engine_roles = usize::from(first_bytes(data, HEADER_BYTES)?[1]);
   let mut at = HEADER_BYTES + engine_roles.div_ceil(BYTE_BITS);
   let mask = &first_bytes(data, at)?[HEADER_BYTES..];
   let is_set = |bit: usize| mask[bit / BYTE_BITS] >> (bit % BYTE_BITS) & 1 != 0;

   if (engine_roles..mask.len() * BYTE_BITS).any(is_set) {
      refuse!("{BAD_SHAPE}");
   }

   let custom = read_keys(data, &mut at)?;
   let stats = read_keys(data, &mut at)?;
   let engine = (0..engine_roles).filter(|&bit| is_set(bit)).map(RoleId::Engine);
   let ids: Vec<RoleId> = engine.chain(custom.into_iter().map(RoleId::Custom)).collect();
   let values = at + SHAPE_BYTES * ids.len();
   let shapes = first_bytes(data, values)?[at..].as_chunks::<SHAPE_BYTES>().0;
   let mut bit = values * BYTE_BITS;
   let mut roles = Vec::new();

   for (id, shape) in ids.into_iter().zip(shapes) {
      let (width, count) = (i64::from(shape[0]), usize::from(shape[1]));
      let has_stats =
         matches!(id, RoleId::Engine(id) if ROLES.get(id).is_some_and(|role| is_per_stat(role.name)));

      if !(1..=MAX_ROLE_BITS).contains(&width) || count == 0 || (has_stats && count != stats.len()) {
         refuse!("{BAD_SHAPE}");
      }

      roles.push(Incoming {
         id,
         width,
         count,
         bit,
      });
      bit += width as usize * count;
   }

   first_bytes(data, bit.div_ceil(BYTE_BITS))?;
   Ok(Parsed { roles, stats })
}

impl Transfer {
   /// The roles the layout stores: the engine's by id, then the custom ones.
   fn held(&self) -> Vec<Held<'_>> {
      let layout = &self.layout;
      let engine = ROLES
         .iter()
         .enumerate()
         .filter(|(id, _)| layout.offsets[*id] != ROLE_ABSENT);
      let engine = engine.map(|(id, role)| Held {
         name: role.name,
         id: RoleId::Engine(id),
         offset: layout.offsets[id] as usize,
         width: layout.widths[id],
         count: layout.counts[id] as usize,
         default: 0,
      });
      let custom = layout.custom.iter().map(|role| Held {
         name: &role.name,
         id: RoleId::Custom(role.transfer_key),
         offset: role.offset.unwrap_or_default() as usize,
         width: role.width,
         count: role.count as usize,
         default: role.default,
      });
      engine.chain(custom).collect()
   }

   /// The stored roles in the order they travel in: the custom ones by key.
   fn travelling(&self) -> Vec<Held<'_>> {
      let mut held = self.held();
      held.sort_by_key(|role| match role.id {
         RoleId::Engine(id) => (0, id as i64),
         RoleId::Custom(key) => (1, key),
      });
      held
   }

   /// The bytes of a record. Roles it leaves out are as in a new one.
   pub fn pack(&self, values: &Json) -> Outcome<Vec<u8>> {
      let held = self.held();
      let mut record = vec![0; self.layout.bytes as usize];

      for role in &held {
         (0..role.count).for_each(|element| role.write(&mut record, element, role.default));
      }

      for (name, value) in values.as_object().into_iter().flatten() {
         let Some(role) = held.iter().find(|role| role.name == name) else {
            refuse!("the layout holds no role {}", repr_text(name));
         };
         let elements: Vec<(usize, &Json)> = match value {
            Json::Object(by_stat) if role.is_per_stat() => {
               let place = |stat: &str| self.stat_names.iter().position(|own| own == stat);
               let mut unknown: Vec<&str> = by_stat
                  .keys()
                  .map(String::as_str)
                  .filter(|stat| place(stat).is_none())
                  .collect();

               if !unknown.is_empty() {
                  unknown.sort_unstable();
                  refuse!("{name}: no stat {}", unknown.join(", "));
               }

               by_stat
                  .iter()
                  .filter_map(|(stat, value)| Some((place(stat)?, value)))
                  .collect()
            }
            _ if role.is_per_stat() => refuse!("{name}: a per-stat role takes {{stat name: value}}"),
            Json::Array(elements) if elements.len() > role.count => {
               refuse!("{name}: at most {} elements", role.count)
            }
            Json::Array(elements) => elements.iter().enumerate().collect(),
            value => vec![(0, value)],
         };

         for (element, value) in elements {
            let fitting = value
               .as_integer()
               .filter(|value| (0..=highest(role.width)).contains(value));
            let Some(fitting) = fitting else {
               refuse!(
                  "{name}[{element}]: {} does not fit {} bits",
                  repr(value),
                  role.width
               );
            };
            role.write(&mut record, element, fitting);
         }
      }

      Ok(record)
   }

   /// The values of every role of a record.
   pub fn unpack(&self, record: &[u8]) -> Json {
      let value = |role: &Held<'_>| {
         let mut values = (0..role.count).map(|element| Json::Integer(role.read(record, element)));

         if role.is_per_stat() {
            let names = self.stat_names.iter().cloned();
            return Json::Object(names.zip(values).collect());
         }

         if role.is_single() {
            return values.next().unwrap_or_default();
         }

         Json::array(values)
      };
      let held = self.held();
      Json::Object(
         held
            .iter()
            .map(|role| (role.name.to_string(), value(role)))
            .collect(),
      )
   }

   /// A record in the form other games read.
   pub fn export_record(&self, values: &Json) -> Outcome<Vec<u8>> {
      let record = self.pack(values)?;
      let held = self.travelling();
      let mut mask = [0; MASK_BYTES];

      for role in &held {
         if let RoleId::Engine(id) = role.id {
            mask[id / BYTE_BITS] |= 1 << (id % BYTE_BITS);
         }
      }

      let mut out = vec![TRANSFER_VERSION as u8, ROLES.len() as u8];
      out.extend(mask);

      for (keys, order) in [
         (&self.custom_keys, &self.custom_order),
         (&self.stat_keys, &self.stat_order),
      ] {
         out.push(keys.len() as u8);
         out.extend(order.iter().flat_map(|&place| key_bytes(keys[place])));
      }

      out.extend(held.iter().flat_map(|role| [role.width as u8, role.count as u8]));
      let bits: usize = held.iter().map(Held::bits).sum();
      let mut values = vec![0; bits.div_ceil(BYTE_BITS)];
      let mut bit = 0;

      for role in &held {
         let elements = if role.is_per_stat() {
            self.stat_order.clone()
         } else {
            (0..role.count).collect()
         };

         for own in elements.into_iter().take(role.count) {
            write_bits(&mut values, bit, role.width, role.read(&record, own));
            bit += role.width as usize;
         }
      }

      out.extend(values);
      Ok(out)
   }

   /// What an element has that a record does not give.
   fn default_of(&self, role: &Held<'_>, element: usize) -> i64 {
      if role.is_filled() {
         return highest(role.width);
      }

      if !role.is_per_stat() {
         return role.default;
      }

      let place = per_stat_roles().position(|name| name == role.name);
      let defaults = self.stat_defaults.get(element);
      let value = place.and_then(|place| defaults?.get(place)).copied();
      value.unwrap_or_default()
   }

   /// A transferred record as this layout keeps it. Bytes after the record are ignored.
   pub fn import_record(&self, data: &[u8]) -> Outcome<Imported> {
      let size = self.layout.bytes as usize;
      let version = i64::from(first_bytes(data, 1)?[0]);

      if version == TRANSFER_RAW_VERSION {
         if first_bytes(data, RAW_HEADER_BYTES)?[1..] != key_bytes(self.hash) {
            refuse!("OtherLayout");
         }

         let record = &first_bytes(data, RAW_HEADER_BYTES + size)?[RAW_HEADER_BYTES..];
         return Ok(Imported {
            record: self.unpack(record),
            flags: RAW,
            received: self.held().iter().map(|role| role.name.to_string()).collect(),
         });
      }

      if version != TRANSFER_VERSION {
         refuse!("BadVersion");
      }

      let parsed = parse(data)?;
      let held = self.held();
      let mut record = vec![0; size];
      let mut flags = 0;
      let mut narrowed = Vec::new();

      for role in &held {
         (0..role.count).for_each(|element| role.write(&mut record, element, self.default_of(role, element)));
      }

      for incoming in &parsed.roles {
         let Some(role) = held.iter().find(|role| role.id == incoming.id) else {
            let is_egg = incoming.id == RoleId::Custom(role_key(EGG_TRANSFER_NAME))
               && read_bits(data, incoming.bit, incoming.width) != 0;
            flags |= DROPPED | if is_egg { EGG } else { 0 };
            continue;
         };

         for element in 0..incoming.count {
            let given = read_bits(
               data,
               incoming.bit + element * incoming.width as usize,
               incoming.width,
            );
            let most = highest(role.width);
            let is_empty = role.is_filled() && given == highest(incoming.width);
            let value = if is_empty { most } else { given.min(most) };
            let own = if role.is_per_stat() {
               let key = parsed.stats.get(element);
               let Some(own) = self.stat_keys.iter().position(|own| Some(own) == key) else {
                  flags |= DROPPED;
                  continue;
               };
               own
            } else if element >= role.count {
               if value != self.default_of(role, element) {
                  flags |= DROPPED;
               }

               continue;
            } else {
               element
            };

            if !is_empty && given > most {
               flags |= NARROWED;
               narrowed.push(role.id);
            }

            role.write(&mut record, own, value);
         }
      }

      let mut received = Vec::new();

      for role in &held {
         let incoming = parsed.roles.iter().find(|incoming| incoming.id == role.id);
         let is_whole = incoming.is_some_and(|incoming| {
            if role.is_per_stat() {
               self.stat_keys.iter().all(|key| parsed.stats.contains(key))
            } else {
               role.count <= incoming.count
            }
         });

         if !is_whole {
            flags |= DEFAULTED;
         } else if !narrowed.contains(&role.id) {
            received.push(role.name.to_string());
         }
      }

      Ok(Imported {
         record: self.unpack(&record),
         flags,
         received,
      })
   }
}

impl CompiledBattle {
   /// A transferred record as this battle keeps it: roles that are computed from others and that the record did not
   /// hold are computed again.
   pub fn import_rederived(&self, table: &Transfer, data: &[u8]) -> Outcome<Imported> {
      let mut imported = table.import_record(data)?;
      let of_eggs = self.combine.eggs.integer("flags");
      let hatches = of_eggs.unwrap_or(self.combine.transfer_flags) & HATCHES_ON_TRANSFER != 0;

      if imported.flags & EGG != 0 && !hatches {
         refuse!("EggRefused");
      }

      let kept: Vec<&str> = imported.received.iter().map(String::as_str).collect();
      imported.record = self.rederive(&imported.record, &kept)?;
      Ok(imported)
   }
}

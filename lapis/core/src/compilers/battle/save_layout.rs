//! What a game's save holds of its battle data: how large each section is, and a save as bytes.

use std::collections::BTreeMap;

use super::CompiledBattle;
use super::common::number;
use super::limits::platform_limits;
use super::storage::used_bytes;
use crate::compilers::script::save_shape::{Shape, VARIABLES, kind_of, range_of};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Bytes before a save's table.
pub const HEADER_BYTES: usize = 32;

/// Bytes of a section in the table.
pub const SECTION_ENTRY_BYTES: usize = 12;

/// The sections, in order.
pub const SECTIONS: [&str; 12] = [
   "bag",
   "party",
   "boxes",
   "script",
   "nursery",
   GAME_SECTION,
   "clock",
   "plots",
   "stats",
   "dex",
   "bestiary",
   CONTACTS_SECTION,
];

/// The version of each section.
const SECTION_VERSIONS: [u8; SECTIONS.len()] = [2, 1, 1, 1, 1, 1, 2, 1, 1, 1, 1, 1];

/// The version of the nursery's section when the structure has several nurseries.
const SEVERAL_NURSERIES_VERSION: u8 = 2;

/// The section for the game's own data.
pub const GAME_SECTION: &str = "game";

/// Bytes before the game's own data: its version and its size.
pub const GAME_HEAD_BYTES: usize = 6;

/// The section for contacts.
const CONTACTS_SECTION: &str = "contacts";

/// Bytes before the bag's pockets.
const BAG_HEAD_BYTES: i64 = 1;

/// Bytes before a pocket's slots.
const BAG_POCKET_BYTES: i64 = 2;

/// Bytes of a slot of the bag.
const BAG_ENTRY_BYTES: i64 = 6;

/// Bytes before the party's records.
const PARTY_HEAD_BYTES: i64 = 7;

/// Bytes before the boxes' used slots.
const BOXES_HEAD_BYTES: i64 = 10;

/// Bytes before the scripts' parts.
const SCRIPT_HEAD_BYTES: i64 = 1;

/// Bytes before a part of the scripts.
const PART_HEAD_BYTES: i64 = 7;

/// Bytes before the only nursery's slots.
const NURSERY_HEAD_BYTES: i64 = 9;

/// Bytes before several nurseries.
const NURSERIES_HEAD_BYTES: i64 = 7;

/// Bytes about each of several nurseries.
const NURSERY_ENTRY_BYTES: i64 = 7;

/// Bytes of a nursery's slot besides its record.
const NURSERY_SLOT_BYTES: i64 = 5;

/// Bytes before the contacts' lists.
const CONTACTS_HEAD_BYTES: i64 = 7;

/// Bytes about a contact list.
const CONTACT_LIST_BYTES: i64 = 5;

/// Bytes of a contact besides its record.
const CONTACT_BYTES: i64 = 12;

/// Copies of a save a medium keeps, and has to: a write that is cut short loses one.
pub const COPIES: i64 = 2;

/// The start of a save.
pub const MAGIC: u32 = 0x5653_4343;

/// The version of the save's format.
const VERSION: u16 = 3;

/// Where the header has its checksum.
const CHECKSUM_AT: usize = 16;

/// Bytes of the checksum.
const CHECKSUM_BYTES: usize = 4;

/// Unused bytes at the header's end.
const HEADER_REST_BYTES: usize = 12;

/// The start and the factor of checksums.
const HASH_BASIS: u32 = 0x811C_9DC5;
const HASH_PRIME: u32 = 0x0100_0193;

/// Bits of a byte.
const BYTE_BITS: usize = 8;

/// The storage media of consoles with several, or with one in units: name, platform, bytes, bytes of a unit.
const MEDIA: [(&str, &str, i64, i64); 2] = [("gba", "gba", 0x1_0000, 0x1000), ("gba_sram", "gba", 0x8000, 1)];

/// Where a game is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Medium {
   /// The platform whose limits the battle keeps to.
   pub platform: String,
   /// Its bytes.
   pub bytes: i64,
   /// The bytes it is written by.
   pub unit: i64,
}

/// The medium of a platform.
pub fn medium(name: &str) -> Outcome<Medium> {
   let known = MEDIA.iter().find(|(own, ..)| *own == name);
   let (platform, bytes, unit) = match known {
      Some((_, platform, bytes, unit)) => (*platform, *bytes, *unit),
      None => (name, platform_limits(Some(name))?.save_bytes, 1),
   };
   Ok(Medium {
      platform: platform.to_string(),
      bytes,
      unit,
   })
}

/// The sizes of a battle's sections, those without data too.
pub fn section_sizes(battle: &CompiledBattle, parts: &[Shape]) -> Vec<(&'static str, i64)> {
   let (bag, layout) = (&battle.inventory, &battle.layout);
   let pockets = bag.entries("pockets").len() as i64;
   let mut sizes = vec![
      (
         "bag",
         BAG_HEAD_BYTES + pockets * BAG_POCKET_BYTES + number(bag, "slot_count") * BAG_ENTRY_BYTES,
      ),
      ("party", PARTY_HEAD_BYTES + layout.party_size * layout.bytes),
      ("boxes", boxes_size(battle)),
      ("script", script_size(parts)),
      ("nursery", nursery_size(battle)),
   ];

   if !battle.calls.is_null() {
      let lists = battle.calls.entries("lists").len() as i64;
      let contacts = number(&battle.calls, "contacts") * (CONTACT_BYTES + layout.bytes);
      sizes.push((
         CONTACTS_SECTION,
         CONTACTS_HEAD_BYTES + lists * CONTACT_LIST_BYTES + contacts,
      ));
   }

   sizes
}

fn boxes_size(battle: &CompiledBattle) -> i64 {
   match number(&battle.storage, "slots") {
      0 => 0,
      slots => BOXES_HEAD_BYTES + used_bytes(slots) + slots * battle.layout.box_bytes,
   }
}

/// The bytes of a part of the scripts.
fn part_size(part: &Shape) -> i64 {
   part.bytes.as_integer().unwrap_or_default()
}

fn script_size(parts: &[Shape]) -> i64 {
   let sizes = parts.iter().map(part_size).filter(|size| *size != 0);
   let bytes: i64 = sizes.map(|size| PART_HEAD_BYTES + size).sum();
   if bytes == 0 { 0 } else { SCRIPT_HEAD_BYTES + bytes }
}

fn nursery_size(battle: &CompiledBattle) -> i64 {
   let nurseries = &battle.combine.nurseries;
   let record = battle.layout.bytes;
   let head = match nurseries.len() as i64 {
      0 => return 0,
      1 => NURSERY_HEAD_BYTES,
      several => NURSERIES_HEAD_BYTES + several * NURSERY_ENTRY_BYTES,
   };
   let held = nurseries
      .iter()
      .map(|own| number(own, "slots") * (NURSERY_SLOT_BYTES + record) + record);
   head + held.sum::<i64>()
}

impl CompiledBattle {
   /// The name of an item by its number; empty for none.
   fn item_name(&self, number: usize) -> &str {
      let index = number.checked_sub(1);
      index
         .and_then(|index| self.names.entries("items").get(index)?.as_text())
         .unwrap_or_default()
   }

   /// The number of an item; 0 stands for none.
   pub fn item_number(&self, name: &str) -> Option<usize> {
      let index = self
         .names
         .entries("items")
         .iter()
         .position(|own| own.as_text() == Some(name))?;
      Some(index + 1)
   }
}

/// The bytes of a save with sections of some sizes.
pub fn image_size(sizes: &[(&'static str, i64)]) -> i64 {
   let used = sizes.iter().filter(|(_, size)| *size != 0);
   HEADER_BYTES as i64
      + used
         .map(|(_, size)| SECTION_ENTRY_BYTES as i64 + size)
         .sum::<i64>()
}

/// The checksum of some bytes after others.
pub fn checksum(data: &[u8], before: u32) -> u32 {
   data.iter().fold(before, |hash, byte| {
      (hash ^ u32::from(*byte)).wrapping_mul(HASH_PRIME)
   })
}

/// A creature in a slot of a nursery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldRecord {
   /// Its level when it came.
   pub level: u8,
   /// The experience it gained there.
   pub gained: u32,
   /// Its record.
   pub record: Vec<u8>,
}

/// What a nursery holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldNursery {
   /// The creatures by slot.
   pub slots: BTreeMap<usize, HeldRecord>,
   /// The record waiting to be fetched.
   pub result: Option<Vec<u8>>,
}

/// What a save has besides empty parts.
#[derive(Clone, Debug, Default)]
pub struct SavedData {
   /// Each pocket's items: the item's number and how many.
   pub bag: BTreeMap<usize, Vec<(usize, u16)>>,
   /// The records in the boxes by slot.
   pub boxes: BTreeMap<usize, Vec<u8>>,
   /// The box that is open.
   pub current_box: u8,
   /// Values of script variables.
   pub variables: Vec<(String, i64)>,
   /// What nurseries hold, by number.
   pub nurseries: BTreeMap<usize, HeldNursery>,
}

/// A part's data with its size as bytes.
fn sized(record: &[u8], size: i64) -> Vec<u8> {
   let mut record = record.to_vec();
   record.resize(size as usize, 0);
   record
}

/// The start of a section with records.
fn record_head(battle: &CompiledBattle, bytes: i64) -> Vec<u8> {
   let mut head = (battle.layout.record_hash as u32).to_le_bytes().to_vec();
   head.extend((bytes as u16).to_le_bytes());
   head
}

fn bag_section(battle: &CompiledBattle, bag: &BTreeMap<usize, Vec<(usize, u16)>>) -> Vec<u8> {
   let pockets = battle.inventory.entries("pockets");
   let items = battle.inventory.entries("items");
   let key = |item: usize| items.get(item).map_or(0, |own| number(own, "save_key")) as u32;
   let mut section = vec![pockets.len() as u8];

   for (index, pocket) in pockets.iter().enumerate() {
      let mut slots = bag.get(&index).cloned().unwrap_or_default();

      if pocket.get("close_up") != Some(&Json::Bool(false)) {
         match pocket.text("sort") {
            Some("index") => slots.sort_by_key(|(item, _)| *item),
            Some("name") => slots.sort_by_key(|(item, _)| (battle.item_name(*item), *item)),
            _ => {}
         }
      }

      while slots.last().is_some_and(|(item, _)| *item == 0) {
         slots.pop();
      }

      section.extend((slots.len() as u16).to_le_bytes());

      for (item, count) in slots {
         section.extend(key(item).to_le_bytes());
         section.extend(count.to_le_bytes());
      }
   }

   section
}

/// The party's section without members.
fn party_section(battle: &CompiledBattle) -> Vec<u8> {
   let mut section = record_head(battle, battle.layout.bytes);
   section.push(0);
   section
}

fn boxes_section(battle: &CompiledBattle, data: &SavedData) -> Outcome<Vec<u8>> {
   let slots = number(&battle.storage, "slots");

   if slots == 0 {
      return Ok(Vec::new());
   }

   let size = battle.layout.box_bytes;
   let mut used = vec![0; used_bytes(slots) as usize];
   let mut records = Vec::new();

   for (slot, record) in &data.boxes {
      if *slot as i64 >= slots {
         refuse!("storage slot {slot}: the boxes have {slots} slots");
      }

      used[slot / BYTE_BITS] |= 1 << (slot % BYTE_BITS);
      records.extend(sized(record, size));
   }

   let mut section = record_head(battle, size);
   section.push(number(&battle.storage, "box_count") as u8);
   section.extend((number(&battle.storage, "box_size") as u16).to_le_bytes());
   section.push(data.current_box);
   section.extend(used);
   section.extend(records);
   Ok(section)
}

fn nursery_section(battle: &CompiledBattle, held: &BTreeMap<usize, HeldNursery>) -> Outcome<Vec<u8>> {
   let nurseries = &battle.combine.nurseries;

   if nurseries.is_empty() {
      return Ok(Vec::new());
   }

   if let Some(missing) = held.keys().find(|index| **index >= nurseries.len()) {
      refuse!("nursery {missing}: the structure has {}", nurseries.len());
   }

   let size = battle.layout.bytes;
   let has_several = nurseries.len() > 1;
   let empty = HeldNursery::default();
   let (mut heads, mut records) = (Vec::new(), Vec::new());

   for (index, nursery) in nurseries.iter().enumerate() {
      let own = held.get(&index).unwrap_or(&empty);
      let slots = number(nursery, "slots");
      let mut used = 0u8;

      for (slot, creature) in &own.slots {
         if *slot as i64 >= slots {
            refuse!("nursery slot {slot}: the nursery has {slots} slots");
         }

         used |= 1 << slot;
         records.push(creature.level);
         records.extend(creature.gained.to_le_bytes());
         records.extend(sized(&creature.record, size));
      }

      if let Some(result) = &own.result {
         records.extend(sized(result, size));
      }

      if has_several {
         heads.extend((number(nursery, "key") as u32).to_le_bytes());
      }

      heads.extend([slots as u8, used, u8::from(own.result.is_some())]);
   }

   let mut section = record_head(battle, size);
   section.extend(has_several.then_some(nurseries.len() as u8));
   section.extend(heads);
   section.extend(records);
   Ok(section)
}

/// The contacts' section with empty lists.
fn contacts_section(battle: &CompiledBattle) -> Vec<u8> {
   if battle.calls.is_null() {
      return Vec::new();
   }

   let lists = battle.calls.entries("lists");
   let mut section = record_head(battle, battle.layout.bytes);
   section.push(lists.len() as u8);

   for list in lists {
      section.extend((number(list, "key") as u32).to_le_bytes());
      section.push(0);
   }

   section
}

/// The scripts' parts as bytes, with some variables set.
fn script_data(parts: &[Shape], variables: &[(String, i64)]) -> Outcome<Vec<Vec<u8>>> {
   let mut data: Vec<Vec<u8>> = parts
      .iter()
      .map(|part| vec![0; part_size(part) as usize])
      .collect();
   let mut left: Vec<&(String, i64)> = variables.iter().collect();

   for (part, bytes) in parts
      .iter()
      .zip(&mut data)
      .filter(|(part, _)| kind_of(&part.bank) == VARIABLES)
   {
      for entry in &part.entries {
         let fields = entry.as_array().map_or(&[][..], Vec::as_slice);
         let name = fields.first().and_then(Json::as_text);
         let Some(at) = left.iter().position(|(own, _)| Some(own.as_str()) == name) else {
            continue;
         };
         let field = |index: usize| fields.get(index).and_then(Json::as_integer);
         let (offset, width) = (
            field(1).unwrap_or_default() as usize,
            field(2).unwrap_or_default(),
         );
         let usual = range_of(width);
         let (lowest, highest) = (field(4).unwrap_or(usual.0), field(5).unwrap_or(usual.1));
         let value = left.remove(at).1.min(highest).max(lowest);
         let place = offset..offset + width as usize;

         if let Some(place) = bytes.get_mut(place) {
            place.copy_from_slice(&value.to_le_bytes()[..width as usize]);
         }
      }
   }

   if !left.is_empty() {
      let mut names: Vec<&str> = left.iter().map(|(name, _)| name.as_str()).collect();
      names.sort_unstable();
      refuse!("no script variable {}", names.join(", "));
   }

   Ok(data)
}

fn script_section(parts: &[Shape], variables: &[(String, i64)]) -> Outcome<Vec<u8>> {
   let data = script_data(parts, variables)?;
   let used = parts
      .iter()
      .zip(&data)
      .enumerate()
      .filter(|(_, (_, bytes))| !bytes.is_empty());
   let mut section = Vec::new();
   let mut count = 0;

   for (index, (part, bytes)) in used {
      count += 1;
      section.push(index as u8);
      section.extend(part.hash.to_le_bytes());
      section.extend((bytes.len() as u16).to_le_bytes());
      section.extend(bytes);
   }

   if count > 0 {
      section.insert(0, count);
   }

   Ok(section)
}

/// The section for the game's own data; empty without any.
pub fn game_section(data: &[u8], version: u16) -> Vec<u8> {
   if data.is_empty() {
      return Vec::new();
   }

   let mut section = version.to_le_bytes().to_vec();
   section.extend((data.len() as u32).to_le_bytes());
   section.extend(data);
   section
}

/// A save's sections by their place among [`SECTIONS`], each with its version.
pub type SectionData = BTreeMap<usize, (u8, Vec<u8>)>;

/// The place of a section.
fn section_place(name: &str) -> usize {
   SECTIONS.iter().position(|own| *own == name).unwrap_or_default()
}

/// A save made of sections; empty ones are left out.
pub fn assemble(sections: &SectionData, sequence: u32) -> Vec<u8> {
   let used = || sections.iter().filter(|(_, (_, data))| !data.is_empty());
   let (mut table, mut body) = (Vec::<u8>::new(), Vec::<u8>::new());

   for (place, (version, data)) in used() {
      table.extend([*place as u8, *version, 0, 0]);
      table.extend((data.len() as u32).to_le_bytes());
      table.extend(checksum(data, HASH_BASIS).to_le_bytes());
      body.extend(data);
   }

   let mut image = MAGIC.to_le_bytes().to_vec();
   image.extend(VERSION.to_le_bytes());
   image.extend([used().count() as u8, 0]);
   image.extend(sequence.to_le_bytes());
   image.extend(((table.len() + body.len()) as u32).to_le_bytes());
   let rest = [0; HEADER_REST_BYTES];
   let sum = checksum(&table, checksum(&rest, checksum(&image, HASH_BASIS)));
   image.extend(sum.to_le_bytes());
   image.extend(rest);
   image.extend(table);
   image.extend(body);
   image
}

/// The sections of a save with some data.
pub fn sections_of(battle: &CompiledBattle, parts: &[Shape], data: &SavedData) -> Outcome<SectionData> {
   let sections = [
      ("bag", bag_section(battle, &data.bag)),
      ("party", party_section(battle)),
      ("boxes", boxes_section(battle, data)?),
      ("script", script_section(parts, &data.variables)?),
      ("nursery", nursery_section(battle, &data.nurseries)?),
      (CONTACTS_SECTION, contacts_section(battle)),
   ];
   let with_version = |(name, data): (&str, Vec<u8>)| {
      let place = section_place(name);
      let has_several = name == "nursery" && battle.combine.nurseries.len() > 1;
      let version = if has_several {
         SEVERAL_NURSERIES_VERSION
      } else {
         SECTION_VERSIONS[place]
      };
      (place, (version, data))
   };
   Ok(sections.into_iter().map(with_version).collect())
}

/// Puts the game's own data among a save's sections.
pub fn set_game_section(sections: &mut SectionData, data: &[u8], version: u16) {
   let place = section_place(GAME_SECTION);
   sections.insert(place, (SECTION_VERSIONS[place], game_section(data, version)));
}

/// A little-endian number in some bytes.
fn number_at(bytes: &[u8], at: usize, width: usize) -> Option<u32> {
   let bytes = bytes.get(at..at + width)?;
   Some(
      bytes
         .iter()
         .rev()
         .fold(0, |value, byte| value << BYTE_BITS | u32::from(*byte)),
   )
}

/// The sections of a save that starts at some bytes, with its sequence number; nothing when it is damaged.
pub fn read_image(image: &[u8]) -> Option<(u32, BTreeMap<&'static str, &[u8]>)> {
   const WORD: usize = 4;
   const COUNT_AT: usize = 6;
   const SEQUENCE_AT: usize = 8;
   const SIZE_AT: usize = 12;

   if number_at(image, 0, WORD)? != MAGIC {
      return None;
   }

   let count = usize::from(*image.get(COUNT_AT)?);
   let sequence = number_at(image, SEQUENCE_AT, WORD)?;
   let size = number_at(image, SIZE_AT, WORD)? as usize;
   let sum = number_at(image, CHECKSUM_AT, WORD)?;

   if image.len() < HEADER_BYTES + size {
      return None;
   }

   let table_end = HEADER_BYTES + count * SECTION_ENTRY_BYTES;
   let table = &image[HEADER_BYTES..table_end.min(image.len())];
   let head = checksum(&image[..CHECKSUM_AT], HASH_BASIS);
   let head = checksum(&image[CHECKSUM_AT + CHECKSUM_BYTES..HEADER_BYTES], head);

   if checksum(table, head) != sum {
      return None;
   }

   let mut found = BTreeMap::new();
   let mut at = HEADER_BYTES + table.len();

   for index in 0..count {
      let entry = table.get(index * SECTION_ENTRY_BYTES..(index + 1) * SECTION_ENTRY_BYTES)?;
      let size = number_at(entry, WORD, WORD)? as usize;
      let data = image.get(at..at + size)?;
      at += size;

      if checksum(data, HASH_BASIS) != number_at(entry, WORD + WORD, WORD)? {
         return None;
      }

      found.insert(*SECTIONS.get(usize::from(entry[0]))?, data);
   }

   Some((sequence, found))
}

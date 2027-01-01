//! How a save keeps the flags, variables and names of the scripts, and the recorded shapes of older builds.
//!
//! A save holds parts: the flags of each lifetime, the variables of each lifetime, then the names the game fills in. A
//! part's shape is its entries in the order they are stored. A game records the shapes it ships in its save history,
//! so a newer build finds each old entry by its name.

use std::path::{Path, PathBuf};

use super::compiler::CompiledScripts;
use super::settings::HISTORY_KEY;
use crate::compilers::font_compiler::system_message;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, JsonArray, Layout, repr};
use crate::refuse;

/// What a history file says it is.
pub const HISTORY_FORMAT: &str = "capsule.save_history/1";

/// The history file of a manifest that names none.
pub const DEFAULT_HISTORY: &str = "save_history.json";

/// How a history file is written.
const HISTORY_LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: true,
};

/// The lifetimes a save keeps, in order.
pub const SAVED_LIFETIMES: [&str; 4] = ["permanent", "daily", "area", "map"];

/// What a part of a save holds.
const FLAGS: &str = "flags";

/// What a part with variables holds.
pub const VARIABLES: &str = "vars";

const NAMES: &str = "names";

/// The place of the name kind among the placeholders' kinds.
const NAME_KIND: usize = 0;

/// The numbers of the hash of a shape.
const HASH_BASIS: u32 = 0x811C_9DC5;
const HASH_PRIME: u32 = 0x0100_0193;

/// The fields of a variable's entry: without its range, and with it.
const VARIABLE_FIELDS: [usize; 2] = [4, 6];

/// Where an entry a build no longer has goes.
pub const DROPPED: i64 = 0xFFFF;

/// The range of a variable by its bytes, when its declaration gives none.
const RANGES: [(i64, (i64, i64)); 3] = [(1, (0, 0xFF)), (2, (0, 0xFFFF)), (4, (0, 0x7FFF_FFFF))];

/// The range of a variable of some bytes whose declaration gives none.
pub fn range_of(bytes: i64) -> (i64, i64) {
   RANGES
      .iter()
      .find(|(own, _)| *own == bytes)
      .map_or(RANGES[2].1, |(_, range)| *range)
}

/// The shape of one part of a save.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
   /// The part, such as "flags.permanent".
   pub bank: String,
   /// Its bytes.
   pub bytes: Json,
   /// Its entries: a flag's name; a variable's name, place, bytes, sign and maybe range; a name's placeholder, place
   /// and room.
   pub entries: JsonArray,
   /// The hash of the entries; 0 without any.
   pub hash: u32,
}

/// Where the entries of an older shape go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remap {
   /// The part's place in a save.
   pub part: usize,
   /// The part.
   pub bank: String,
   /// The older shape's hash.
   pub from_hash: u32,
   /// The older shape's bytes.
   pub from_bytes: i64,
   /// The entries, sorted: the old place, the new one or [`DROPPED`], the old size and the new one (a variable: its
   /// sign).
   pub moves: Vec<(i64, i64, i64, i64)>,
}

/// The parts of a save, in order.
pub fn bank_names() -> Vec<String> {
   let of = |kind: &'static str| {
      SAVED_LIFETIMES
         .iter()
         .map(move |lifetime| format!("{kind}.{lifetime}"))
   };
   of(FLAGS)
      .chain(of(VARIABLES))
      .chain([NAMES.to_string()])
      .collect()
}

/// An entry's field as the hash takes it.
fn plain(value: &Json) -> String {
   value.as_text().map_or_else(|| repr(value), str::to_string)
}

fn shape_hash(kind: &str, entries: &[Json]) -> u32 {
   if entries.is_empty() {
      return 0;
   }

   let mut text = kind.to_string();

   for entry in entries {
      text.push('\n');
      text += &match entry.as_array() {
         Some(fields) => fields.iter().map(plain).collect::<Vec<_>>().join(":"),
         None => plain(entry),
      };
   }

   text.bytes().fold(HASH_BASIS, |hash, byte| {
      (hash ^ u32::from(byte)).wrapping_mul(HASH_PRIME)
   })
}

/// What a part holds: the first half of its name.
pub fn kind_of(bank: &str) -> &str {
   bank.split('.').next().unwrap_or(bank)
}

fn shape(bank: String, bytes: i64, entries: JsonArray) -> Shape {
   Shape {
      hash: shape_hash(kind_of(&bank), &entries),
      bank,
      bytes: bytes.into(),
      entries,
   }
}

/// The shapes of a build; none when it did not compile.
pub fn shapes(scripts: &CompiledScripts) -> Vec<Shape> {
   let Some(bank) = &scripts.bank else {
      return Vec::new();
   };
   let mut found = Vec::new();

   for (at, lifetime) in SAVED_LIFETIMES.iter().enumerate() {
      let has_lifetime = |name: &&String| {
         let flag = scripts.declarations.flags.get(*name);
         flag.is_some_and(|flag| flag.value == *lifetime)
      };
      let entries = bank
         .flag_names
         .iter()
         .filter(has_lifetime)
         .map(|name| name.as_str().into())
         .collect();
      found.push(shape(format!("{FLAGS}.{lifetime}"), bank.flag_bytes[at], entries));
   }

   for (at, lifetime) in SAVED_LIFETIMES.iter().enumerate() {
      let variables = bank.variable_names.iter().zip(&bank.variables);
      let mut members: Vec<_> = variables
         .filter(|(_, variable)| variable.lifetime == at)
         .collect();
      members.sort_by_key(|(_, variable)| variable.offset);
      let entries = members
         .into_iter()
         .map(|(name, variable)| {
            let range = (variable.lowest, variable.highest);
            let is_signed = i64::from(variable.lowest < 0);
            let mut entry: JsonArray = vec![name.as_str().into()];
            entry.extend([variable.offset, variable.width, is_signed].map(Json::from));

            if !RANGES.contains(&(variable.width, range)) {
               entry.extend([range.0, range.1].map(Json::from));
            }

            Json::Array(entry)
         })
         .collect();
      found.push(shape(
         format!("{VARIABLES}.{lifetime}"),
         bank.variable_bytes[at],
         entries,
      ));
   }

   let slots = bank.placeholder_names.iter().zip(&bank.placeholders);
   let entries = slots
      .filter(|(_, slot)| slot.kind == NAME_KIND)
      .map(|(name, slot)| {
         Json::Array(vec![
            name.as_str().into(),
            slot.text.into(),
            slot.parameter.into(),
         ])
      })
      .collect();
   found.push(shape(NAMES.to_string(), bank.name_bytes, entries));
   found
}

/// The history file of a scripts manifest.
pub fn history_path(path: &Path, manifest: &Json) -> PathBuf {
   let name = manifest
      .get(HISTORY_KEY)
      .map_or(DEFAULT_HISTORY.to_string(), plain);
   path.parent().unwrap_or(Path::new("")).join(name)
}

/// The recorded shapes of a history file; none when there is no file.
pub fn load_history(path: &Path) -> Outcome<Vec<Shape>> {
   if !path.exists() {
      return Ok(Vec::new());
   }

   let shown = path.display();
   let text = std::fs::read_to_string(path).map_err(|e| {
      let reason = system_message(&e, path);
      StudioError::new(format!("{shown}: {reason}"))
   })?;
   let data = json::parse(&text).map_err(|e| StudioError::new(format!("{shown}: {}", e.message())))?;
   let Some(recorded) = data
      .list("shapes")
      .filter(|_| data.text("format") == Some(HISTORY_FORMAT))
   else {
      refuse!("{shown}: not a {HISTORY_FORMAT} file");
   };
   let banks = bank_names();
   let mut found = Vec::new();

   for (k, entry) in recorded.iter().enumerate() {
      let bank = entry
         .text("bank")
         .filter(|bank| banks.iter().any(|known| known == bank));
      let (Some(bank), Some(entries)) = (bank, entry.list("entries")) else {
         refuse!(
            "{shown}: shapes[{k}]: a bank ({}) and its entries",
            banks.join(", ")
         );
      };
      let is_variable = |entry: &Json| {
         entry
            .as_array()
            .is_some_and(|fields| VARIABLE_FIELDS.contains(&fields.len()))
      };

      if kind_of(bank) == VARIABLES && !entries.iter().all(is_variable) {
         refuse!("{shown}: shapes[{k}]: variables are [name, offset, width, signed] or [..., lo, hi]");
      }

      found.push(Shape {
         bank: bank.to_string(),
         bytes: entry.get("bytes").cloned().unwrap_or(0.into()),
         entries: entries.clone(),
         hash: shape_hash(kind_of(bank), entries),
      });
   }

   Ok(found)
}

fn is_recorded(shape: &Shape, history: &[Shape]) -> bool {
   history
      .iter()
      .any(|known| known.bank == shape.bank && known.hash == shape.hash)
}

/// The parts of a build with entries whose shape is not recorded. A game without a history is not checked.
pub fn unrecorded(scripts: &CompiledScripts, history: &[Shape]) -> Vec<String> {
   if history.is_empty() {
      return Vec::new();
   }

   shapes(scripts)
      .into_iter()
      .filter(|shape| shape.hash != 0 && !is_recorded(shape, history))
      .map(|shape| shape.bank)
      .collect()
}

/// Adds the shapes of a build a history file does not hold yet, and gives how many.
pub fn record(scripts: &CompiledScripts, path: &Path) -> Outcome<usize> {
   let old = load_history(path)?;
   let new: Vec<Shape> = shapes(scripts)
      .into_iter()
      .filter(|shape| shape.hash != 0 && !is_recorded(shape, &old))
      .collect();

   if new.is_empty() {
      return Ok(0);
   }

   let entry = |shape: &Shape| {
      Json::object([
         ("bank", shape.bank.as_str().into()),
         ("bytes", shape.bytes.clone()),
         ("entries", Json::Array(shape.entries.clone())),
      ])
   };
   let data = Json::object([
      ("format", HISTORY_FORMAT.into()),
      ("shapes", Json::array(old.iter().chain(&new).map(entry))),
   ]);
   json::save_as(path, &data, Some(HISTORY_LAYOUT))?;
   Ok(new.len())
}

/// Where the entries of every recorded shape that is not the build's go.
pub fn remaps(scripts: &CompiledScripts, history: &[Shape]) -> Vec<Remap> {
   let current = shapes(scripts);
   let Some(bank) = scripts.bank.as_ref().filter(|_| !current.is_empty()) else {
      return Vec::new();
   };
   let place = |names: &[String], name: &str| {
      let at = names.iter().position(|known| known == name);
      at.map_or(DROPPED, |at| at as i64)
   };
   let banks = bank_names();
   let mut found: Vec<Remap> = Vec::new();

   for shape in history {
      let Some(part) = banks.iter().position(|bank| *bank == shape.bank) else {
         continue;
      };
      let is_done = |remap: &Remap| remap.part == part && remap.from_hash == shape.hash;

      if shape.hash == 0 || shape.hash == current[part].hash || found.iter().any(is_done) {
         continue;
      }

      let number = |entry: &Json, at: usize| {
         let field = entry.as_array().and_then(|fields| fields.get(at));
         field.and_then(Json::as_integer).unwrap_or(0)
      };
      let name = |entry: &Json| {
         let field = entry.as_array().and_then(|fields| fields.first());
         field.map(plain).unwrap_or_default()
      };
      let entries = shape.entries.iter();
      let mut moves: Vec<(i64, i64, i64, i64)> = match kind_of(&shape.bank) {
         FLAGS => entries
            .enumerate()
            .map(|(bit, entry)| (bit as i64, place(&bank.flag_names, &plain(entry)), 1, 0))
            .collect(),
         VARIABLES => entries
            .map(|entry| {
               let to = place(&bank.variable_names, &name(entry));
               (number(entry, 1), to, number(entry, 2), number(entry, 3))
            })
            .collect(),
         _ => entries
            .map(|entry| {
               let slots = &current[banks.len() - 1].entries;
               let slot = slots.iter().find(|slot| name(slot) == name(entry));
               let (to, room) = slot.map_or((DROPPED, 0), |slot| (number(slot, 1), number(slot, 2)));
               (number(entry, 1), to, number(entry, 2), room)
            })
            .collect(),
      };
      moves.sort_unstable();
      found.push(Remap {
         part,
         bank: shape.bank.clone(),
         from_hash: shape.hash,
         from_bytes: shape.bytes.as_integer().unwrap_or(0),
         moves,
      });
   }

   found
}

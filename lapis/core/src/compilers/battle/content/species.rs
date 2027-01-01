//! The species, their passive slots and the fields a game gives them.

use std::collections::HashSet;

use indexmap::IndexMap;

use crate::compilers::battle::common::{
   Lookups, NONE8, Texts, U16_MAX, check_keys, flag_or, integer, integer_or, is_filled, is_lower_name,
   joined, name_of, names_of, number, part, plain, reference_key,
};
use crate::compilers::manifests::{asset_key, items_of};
use crate::compilers::ruleset::contract::MAX_TYPES_PER;
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// Most moves a species learns.
pub const MAX_LEARNSET: usize = 255;

/// Most moves a species learns at one level.
pub const MAX_LEARN_PER_LEVEL: usize = 4;

/// Most species fields.
pub const MAX_SPECIES_FIELDS: usize = 16;

/// Widest species field, in bits.
pub const MAX_SPECIES_FIELD_BITS: i64 = 31;

/// The keys of a passive slot.
const SLOT_KEYS: [&str; 2] = ["name", "rolled"];

/// The keys of a species field.
const FIELD_KEYS: [&str; 4] = ["name", "width", "values", "default"];

/// The keys of a species.
const SPECIES_KEYS: [&str; 15] = [
   "name",
   "front",
   "back",
   "base",
   "types",
   "passives",
   "growth",
   "exp_yield",
   "learnset",
   "fields",
   "teachable",
   "transforms",
   "forms",
   "combine_moves",
   "unowned_items",
];

/// The passive slots of a battle that names none.
pub fn default_passive_slots() -> Vec<Json> {
   vec![Json::object([
      ("name", "passive".into()),
      ("rolled", true.into()),
   ])]
}

/// The name of an entry: a lower-case identifier no earlier entry has.
fn own_name<'a>(entry: &'a Json, at: &str) -> Outcome<&'a str> {
   match entry.text("name").filter(|name| is_lower_name(name)) {
      Some(name) => Ok(name),
      None => refuse!(
         "{at}.name: a lower-case identifier, got {}",
         repr(part(entry, "name"))
      ),
   }
}

/// Compiles the passive slots of a species.
pub fn compile_passive_slots(source: Option<&Json>, most: i64, at: &str) -> Outcome<Vec<Json>> {
   let Some(source) = source.filter(|source| !source.is_null()) else {
      return Ok(default_passive_slots());
   };
   let at = format!("{at}: passive_slots");
   let Some(entries) = source
      .as_array()
      .filter(|entries| !entries.is_empty() && entries.len() as i64 <= most)
   else {
      refuse!("{at}: a list of 1 to {most} passive slots (this platform's engine holds {most})");
   };
   let mut slots: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}[{index}]");
      check_keys(entry, &SLOT_KEYS, &at)?;
      let name = own_name(entry, &at)?;

      if slots.iter().any(|slot| name_of(slot) == name) {
         refuse!("{at}: passive slot {} is declared twice", repr_text(name));
      }

      let rolled = flag_or(entry, "rolled", true, &at)?;
      slots.push(Json::object([("name", name.into()), ("rolled", rolled.into())]));
   }

   Ok(slots)
}

/// Compiles the fields a game gives its species.
pub fn compile_species_fields(source: Option<&Json>, at: &str) -> Outcome<Vec<Json>> {
   let Some(source) = source.filter(|source| !source.is_null()) else {
      return Ok(Vec::new());
   };
   let at = format!("{at}: species_fields");
   let Some(entries) = source
      .as_array()
      .filter(|entries| entries.len() <= MAX_SPECIES_FIELDS)
   else {
      refuse!("{at}: a list of at most {MAX_SPECIES_FIELDS} fields");
   };
   let mut fields: Vec<Json> = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let at = format!("{at}[{index}]");
      check_keys(entry, &FIELD_KEYS, &at)?;
      let name = own_name(entry, &at)?;

      if fields.iter().any(|field| name_of(field) == name) {
         refuse!("{at}.name: {} declared twice", repr_text(name));
      }

      let width = integer(
         part(entry, "width"),
         1,
         MAX_SPECIES_FIELD_BITS,
         &format!("{at}.width"),
      )?;
      let highest = (1_i64 << width) - 1;
      let values = entry.get("values").map_or(Some(&[][..]), |values| {
         let values = values.as_array()?;
         let are_names = values
            .iter()
            .all(|value| value.as_text().is_some_and(is_lower_name));
         are_names.then_some(values.as_slice())
      });
      let Some(values) = values else {
         refuse!("{at}.values: a list of lower-case identifiers (value 0 first)");
      };
      let distinct: HashSet<Option<&str>> = values.iter().map(Json::as_text).collect();

      if distinct.len() != values.len() {
         refuse!("{at}.values: a name is given twice");
      }

      if values.len() as i64 > highest + 1 {
         refuse!("{at}.values: {} names do not fit {width} bits", values.len());
      }

      let mut field = Json::object([
         ("name", name.into()),
         ("width", width.into()),
         ("max", highest.into()),
         ("values", Json::array(values.iter().cloned())),
      ]);
      let place = format!("{at}.default");
      let missing = 0.into();
      let default = field_value(entry.get("default").unwrap_or(&missing), &field, &place)?;
      field.set("default", integer(&default, 0, highest, &place)?);
      fields.push(field);
   }

   Ok(fields)
}

/// A value of a species field: the number of one of its names, or the value itself.
pub fn field_value(value: &Json, field: &Json, at: &str) -> Outcome<Json> {
   let Some(name) = value.as_text() else {
      return Ok(value.clone());
   };
   let names = field.entries("values");
   let found = names.iter().position(|own| own.as_text() == Some(name));

   match found {
      Some(number) => Ok(number.into()),
      None => refuse!(
         "{at}: {} is not a value of {} ({})",
         repr_text(name),
         repr(part(field, "name")),
         joined(names.iter().filter_map(Json::as_text), "it names no values")
      ),
   }
}

/// What species are compiled with.
pub struct SpeciesScope<'a> {
   /// The battle's names.
   pub lookups: &'a Lookups,
   /// The names of the growth curves.
   pub growth_names: &'a [String],
   /// The highest level.
   pub level_max: i64,
   /// Encodes the names.
   pub texts: &'a Texts,
   /// The names of the stats.
   pub stat_names: &'a [String],
   /// Most types of a species.
   pub types_per_species: i64,
   /// The passive slots.
   pub passive_slots: &'a [Json],
   /// The species fields.
   pub fields: &'a [Json],
}

/// The entries of a list that has 1 to some entries.
pub(in crate::compilers::battle) fn short_list(value: Option<&Json>, most: i64) -> Option<&[Json]> {
   let values = value?.as_array()?;
   (!values.is_empty() && values.len() as i64 <= most).then_some(values.as_slice())
}

/// The numbers of some names, and fillers up to a length.
pub(in crate::compilers::battle) fn types_and_filler(
   types: &[Json],
   lookups: &Lookups,
   at: &str,
) -> Outcome<Vec<i64>> {
   let mut found = types
      .iter()
      .map(|own| lookups.types.find(own, at))
      .collect::<Outcome<Vec<i64>>>()?;
   found.resize(MAX_TYPES_PER as usize, NONE8);
   Ok(found)
}

/// The passives of a species or form, one per slot.
pub(in crate::compilers::battle) fn passives_and_filler(
   passives: &[Json],
   slots: usize,
   lookups: &Lookups,
   at: &str,
) -> Outcome<Vec<i64>> {
   let mut found = passives
      .iter()
      .map(|own| {
         if own.is_null() {
            Ok(NONE8)
         } else {
            lookups.passives.find(own, at)
         }
      })
      .collect::<Outcome<Vec<i64>>>()?;
   found.resize(slots, NONE8);
   Ok(found)
}

/// The base stats of a species or form.
pub(in crate::compilers::battle) fn base_stats(
   value: Option<&Json>,
   stat_names: &[String],
   at: &str,
) -> Outcome<Vec<i64>> {
   let Some(values) = value
      .and_then(Json::as_array)
      .filter(|values| values.len() == stat_names.len())
   else {
      refuse!(
         "{at}.base: {} base stats ({})",
         stat_names.len(),
         stat_names.join(" ")
      );
   };
   let at = format!("{at}.base");
   values
      .iter()
      .map(|value| integer(value, 1, U16_MAX, &at))
      .collect()
}

/// The key of a picture; 0 when there is none.
pub(in crate::compilers::battle) fn picture_key(value: Option<&Json>, at: &str) -> Outcome<i64> {
   match value.filter(|value| is_filled(Some(value))) {
      Some(reference) => reference_key(reference, at),
      None => Ok(0),
   }
}

/// The moves a species learns with their levels, in the order of the levels.
fn compile_learnset(entry: &Json, scope: &SpeciesScope<'_>, at: &str) -> Outcome<Vec<(i64, i64)>> {
   let mut learnset = Vec::new();

   for (index, learned) in items_of(entry.get("learnset")).iter().enumerate() {
      let at = format!("{at}.learnset[{index}]");
      let Some([level, name]) = learned.as_array().map(Vec::as_slice) else {
         refuse!("{at}: [level, move]");
      };
      learnset.push((
         integer(level, 1, scope.level_max, &at)?,
         scope.lookups.moves.find(name, &at)?,
      ));
   }

   learnset.sort_by_key(|learned| learned.0);

   for same in learnset.chunk_by(|a, b| a.0 == b.0) {
      let level = same[0].0;

      if level > 1 && same.len() > MAX_LEARN_PER_LEVEL {
         refuse!("{at}.learnset: at most {MAX_LEARN_PER_LEVEL} moves at one level ({level})");
      }
   }

   if learnset.is_empty() {
      refuse!("{at}: needs at least one learnset move");
   }

   if learnset.len() > MAX_LEARNSET {
      refuse!("{at}: at most {MAX_LEARNSET} learnset entries");
   }

   Ok(learnset)
}

/// The value of every species field.
fn compile_fields(entry: &Json, fields: &[Json], at: &str) -> Outcome<Json> {
   let empty = Json::Object(Default::default());
   let given = entry.get("fields").unwrap_or(&empty);
   let Some(names) = given.as_object() else {
      refuse!("{at}.fields: an object {{species field: value}}");
   };

   if let Some(name) = names
      .keys()
      .find(|name| !fields.iter().any(|field| name_of(field) == **name))
   {
      refuse!(
         "{at}.fields.{name}: not a species field of the structure ({}; species_fields)",
         joined(names_of(fields), "none declared")
      );
   }

   let mut values = Json::Object(Default::default());

   for field in fields {
      let name = name_of(field);
      let at = format!("{at}.fields.{name}");
      let value = given.get(name).unwrap_or(part(field, "default"));
      let value = field_value(value, field, &at)?;
      values.set(name, integer(&value, 0, number(field, "max"), &at)?);
   }

   Ok(values)
}

/// The moves a species can be taught; `null` when it does not say.
fn compile_teachable(entry: &Json, lookups: &Lookups, at: &str) -> Outcome<Json> {
   let Some(given) = entry.given("teachable") else {
      return Ok(Json::Null);
   };
   let at = format!("{at}.teachable");
   let is_repeated = |moves: &[Json]| (1..moves.len()).any(|index| moves[..index].contains(&moves[index]));
   let Some(given) = given.as_array().filter(|moves| !is_repeated(moves)) else {
      refuse!("{at}: a list of move names (each once)");
   };
   let mut moves = given
      .iter()
      .map(|name| lookups.moves.find(name, &at))
      .collect::<Outcome<Vec<i64>>>()?;
   moves.sort_unstable();
   Ok(Json::array(moves))
}

fn compile_one(entry: &Json, scope: &SpeciesScope<'_>, at: &str) -> Outcome<Json> {
   check_keys(entry, &SPECIES_KEYS, at)?;
   let most = scope.types_per_species;
   let Some(types) = short_list(entry.get("types"), most) else {
      refuse!("{at}.types: 1 to {most} types (chart.types_per_species)");
   };
   let types = types_and_filler(types, scope.lookups, &format!("{at}.types"))?;
   let base = base_stats(entry.get("base"), scope.stat_names, at)?;
   let slots = scope.passive_slots;
   let passives = match entry.get("passives") {
      None => Some(&[][..]),
      Some(given) => given
         .as_array()
         .map(Vec::as_slice)
         .filter(|given| given.len() <= slots.len()),
   };
   let Some(passives) = passives else {
      refuse!(
         "{at}.passives: up to {}, one per passive slot ({}; structure passive_slots)",
         slots.len(),
         names_of(slots).join(", ")
      );
   };
   let passives = passives_and_filler(passives, slots.len(), scope.lookups, &format!("{at}.passives"))?;
   let growth = entry
      .text("growth")
      .and_then(|name| scope.growth_names.iter().position(|own| own == name));
   let Some(growth) = growth else {
      refuse!("{at}.growth: one of {}", scope.growth_names.join(", "));
   };
   let learnset = compile_learnset(entry, scope, at)?;
   let fields = compile_fields(entry, scope.fields, at)?;
   let teachable = compile_teachable(entry, scope.lookups, at)?;
   let key = asset_key("species", name_of(entry), at)?;
   Ok(Json::object([
      ("name", part(entry, "name").clone()),
      (
         "text",
         scope.texts.text(part(entry, "name"), &format!("{at}.name"))?,
      ),
      ("key", i64::from(key).into()),
      ("teachable", teachable),
      (
         "front",
         picture_key(entry.get("front"), &format!("{at}.front"))?.into(),
      ),
      (
         "back",
         picture_key(entry.get("back"), &format!("{at}.back"))?.into(),
      ),
      ("base", Json::array(base)),
      ("types", Json::array(types)),
      ("passives", Json::array(passives)),
      ("growth", growth.into()),
      (
         "exp_yield",
         integer_or(entry, "exp_yield", 0, (0, U16_MAX), &format!("{at}.exp_yield"))?.into(),
      ),
      (
         "learnset",
         Json::array(learnset.into_iter().map(|(level, own)| Json::array([level, own]))),
      ),
      ("fields", fields),
   ]))
}

/// Compiles the species, in the order of their keys.
pub fn compile_species(entries: &[Json], scope: &SpeciesScope<'_>, at: &str) -> Outcome<Vec<Json>> {
   let mut species = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: species[{index}] ({})", plain(entry.get("name")));
      species.push(compile_one(entry, scope, &place)?);
   }

   species.sort_by_key(|own| number(own, "key"));

   for pair in species.windows(2) {
      if number(&pair[0], "key") == number(&pair[1], "key") {
         refuse!(
            "{at}: species {} and {} have the same key",
            repr_text(name_of(&pair[0])),
            repr_text(name_of(&pair[1]))
         );
      }
   }

   Ok(species)
}

/// The number of every species by name.
pub fn species_numbers(species: &[Json]) -> IndexMap<&str, i64> {
   (0..)
      .zip(species)
      .map(|(number, own)| (name_of(own), number))
      .collect()
}

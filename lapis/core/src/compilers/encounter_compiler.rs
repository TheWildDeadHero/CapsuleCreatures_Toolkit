//! The encounter compiler: how creatures are met, the tables of each map's encounter slots, and the species they name.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::battle::context::{CONTEXT_KEY, ENCOUNTER_METHODS, MAP_KINDS, check_world};
use super::battle::manifest::{self as battle_manifest, BATTLE_SCHEMA, file_name};
use super::fraction::Fraction;
use super::manifest_paths::resolved;
use super::manifests::{asset_key, check_keys, integer, shown};
use super::world::Sources;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// Schema of encounter files.
pub const SCHEMA: &str = "capsule.encounters/1";

/// Encounter slots of a map.
pub const MAX_SLOTS: i64 = 16;

/// Methods of a world.
pub const MAX_METHODS: usize = 16;

/// Conditions of a world, one bit each.
pub const MAX_CONDITIONS: usize = 32;

/// Entries of a table.
pub const MAX_ENTRIES: usize = 64;

/// Modifiers of an entry.
pub const MAX_MODIFIERS: usize = 8;

/// Largest weight of an entry.
pub const MAX_WEIGHT: i64 = 65535;

/// What starts a method's encounters, in the engine's order.
pub const TRIGGERS: [&str; 2] = ["step", "script"];

/// The method of a world that names none.
pub const DEFAULT_METHOD: &str = "step";

/// Largest multiplier, in 256ths.
const MAX_MULTIPLIER: i128 = 0x7FFF;

/// A multiplier of 1, in 256ths.
const MULTIPLIER_ONE: i64 = 256;

/// Bits of a multiplier's fraction.
const MULTIPLIER_BITS: u32 = 8;

/// Largest denominator of a rate.
const MAX_RATE_UNDER: i64 = 65535;

/// The levels a ruleset may name as its highest.
const LEVEL_MAX_RANGE: std::ops::RangeInclusive<i64> = 2..=255;

/// Highest level when the ruleset names none.
const DEFAULT_LEVEL_MAX: i64 = 255;

/// A table's weights times their multipliers stay below this.
const WEIGHT_SUM_LIMIT: i128 = 1 << 32;

/// Different tables of a world.
const MAX_TABLES: usize = 0xFFFE;

/// Entries of a world.
const MAX_ALL_ENTRIES: usize = 0xFFFF;

const METHOD_KEYS: &[&str] = &["name", "trigger", "vehicles"];
const FILE_KEYS: &[&str] = &["schema", "id", "tables"];
const MAP_TABLE_KEYS: &[&str] = &["slot", "method", "rate", "entries", "table"];
const SHARED_TABLE_KEYS: &[&str] = &["name", "rate", "entries"];
const ENTRY_KEYS: &[&str] = &["species", "levels", "weight", "requires", "excludes", "modifiers"];
const MODIFIER_KEYS: &[&str] = &["when", "multiply"];

/// A way creatures are met.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
   /// Its name.
   pub name: String,
   /// Its place in [`TRIGGERS`].
   pub trigger: usize,
   /// The movement modes whose steps start it, as bits.
   pub vehicles: i64,
}

/// A creature a table may give.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
   /// Its species' number.
   pub species: usize,
   /// Its lowest level.
   pub lowest: i64,
   /// Its highest level.
   pub highest: i64,
   /// Its weight among the entries.
   pub weight: i64,
   /// Conditions that must hold, as bits.
   pub required: u32,
   /// Conditions that must not hold, as bits.
   pub excluded: u32,
   /// The conditions that change its weight, each with a multiplier in 256ths.
   pub modifiers: Vec<(usize, i64)>,
}

impl Entry {
   /// The largest weight it can reach.
   fn largest_weight(&self) -> i128 {
      let raising = self
         .modifiers
         .iter()
         .filter(|(_, multiplier)| *multiplier > MULTIPLIER_ONE);
      raising.fold(self.weight.into(), |weight: i128, (_, multiplier)| {
         (weight * i128::from(*multiplier)) >> MULTIPLIER_BITS
      })
   }
}

/// The odds that a trigger starts an encounter: so many of so many.
pub type Rate = (i64, i64);

/// A table: its rate and its entries.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Table {
   /// How often it starts an encounter.
   pub rate: Rate,
   /// What it gives.
   pub entries: Rc<[Entry]>,
}

/// The table a map uses for a slot and a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TableUse {
   /// The slot.
   pub slot: i64,
   /// The method's number.
   pub method: usize,
   /// The table's number.
   pub table: usize,
}

/// A world's encounters.
#[derive(Clone, Debug, Default)]
pub struct WorldEncounters {
   /// The methods.
   pub methods: Vec<Method>,
   /// The conditions' names, in the order of their bits.
   pub conditions: Vec<String>,
   /// The tables; equal ones are stored once.
   pub tables: Vec<Table>,
   /// What each map uses.
   pub uses: IndexMap<String, Vec<TableUse>>,
   /// The species' names in the order of their numbers, when anything needed them.
   pub species: Vec<String>,
   /// The shared tables' names.
   pub shared: Vec<String>,
}

/// The odds that a trigger starts an encounter: "1/144", "12.5%", [n, m], 0.5 or 1.
pub fn read_rate(value: Option<&Json>, at: &str) -> Outcome<Rate> {
   let value = value.filter(|value| !value.is_null());
   let within = format!("{at} rate");
   let (over, under) = match value {
      None => refuse!("{at}: needs a rate (the odds a trigger starts an encounter, e.g. \"1/10\")"),
      Some(Json::Array(pair)) => {
         let [over, under] = pair.as_slice() else {
            refuse!("{at}: rate [n, m] has two numbers");
         };
         let over = integer(Some(over), 0, MAX_RATE_UNDER, &within)?;
         (
            i128::from(over),
            i128::from(integer(Some(under), 1, MAX_RATE_UNDER, &within)?),
         )
      }
      _ => {
         let odds = Fraction::read(value, &within)?.limited(MAX_RATE_UNDER.into());
         (odds.over, odds.under)
      }
   };

   if over > under {
      refuse!("{at}: rate {} is above 1", shown(value));
   }

   // Neither is above the largest denominator now.
   Ok((over as i64, under as i64))
}

/// A multiplier in 256ths, rounded to the nearest.
pub fn read_multiplier(value: Option<&Json>, at: &str) -> Outcome<i64> {
   let number = Fraction::read(value, at)?;
   let doubled = number.over.checked_mul(2 * i128::from(MULTIPLIER_ONE));
   let scaled = doubled
      .and_then(|doubled| doubled.checked_add(number.under))
      .map(|doubled| doubled / 2 / number.under)
      .filter(|scaled| *scaled <= MAX_MULTIPLIER);

   match scaled {
      Some(scaled) => Ok(scaled as i64),
      None => refuse!(
         "{at}: multiplier {} is above {:.2}",
         shown(value),
         MAX_MULTIPLIER as f64 / MULTIPLIER_ONE as f64
      ),
   }
}

/// Reads the two manifests of a world's battle; the battle is not compiled.
pub fn read_battle(path: &Path, sources: &Sources) -> Outcome<battle_manifest::Parts> {
   let path = resolved(path);
   let battle = sources.load(&path, "world battle")?;

   if battle.text("schema") != Some(BATTLE_SCHEMA) {
      refuse!(
         "world battle: {} is not a {BATTLE_SCHEMA} manifest",
         file_name(&path)
      );
   }

   let structure = battle_manifest::structure_path_of(&battle, &path)
      .ok()
      .and_then(|path| Some((sources.load(&path, "").ok()?, path)));
   let mut given = battle_manifest::Sources::from([(path.clone(), &*battle)]);

   if let Some((structure, path)) = &structure {
      given.insert(path.clone(), structure);
   }

   battle_manifest::read_parts(&path, &given)
      .map_err(|e| StudioError::new(format!("world battle: {}", e.message())))
}

/// The species of a battle manifest in the order the battle compiler numbers them.
#[derive(Clone, Debug)]
pub struct Species {
   /// The names, by number.
   pub names: Vec<String>,
   /// The ruleset's highest level.
   pub level_max: i64,
   numbers: HashMap<u32, usize>,
   file: String,
   context: Json,
}

impl Species {
   /// Reads the species and the highest level of a battle manifest; the battle is not compiled.
   pub fn load(path: &Path, sources: &Sources) -> Outcome<Self> {
      let file = file_name(&resolved(path));
      let parts = read_battle(path, sources)?;
      let species = parts.battle.entries("species").iter();
      let names = species
         .filter(|species| species.as_object().is_some())
         .map(|species| species.text("name").filter(|name| !name.is_empty()));
      let Some(names) = names.collect::<Option<Vec<&str>>>() else {
         refuse!("world battle: {file}: every species needs a name");
      };
      let mut keyed = Vec::new();

      for name in names {
         let key = asset_key("species", name, &format!("battle species {}", repr_text(name)))?;
         keyed.push((key, name.to_string()));
      }

      keyed.sort();
      let rules = parts.structure.get("rules");
      let level_max = rules
         .and_then(|rules| rules.integer("level_max"))
         .filter(|level| LEVEL_MAX_RANGE.contains(level));
      Ok(Self {
         numbers: keyed.iter().map(|(key, _)| *key).zip(0..).collect(),
         names: keyed.into_iter().map(|(_, name)| name).collect(),
         level_max: level_max.unwrap_or(DEFAULT_LEVEL_MAX),
         file,
         context: parts.structure.get(CONTEXT_KEY).cloned().unwrap_or(Json::Null),
      })
   }

   /// A species' number. Case and spaces do not matter.
   pub fn number(&self, name: Option<&Json>, at: &str) -> Outcome<usize> {
      let Some(name) = name
         .and_then(Json::as_text)
         .filter(|name| !stripped(name).is_empty())
      else {
         refuse!("{at}: species needs a name");
      };

      match self.numbers.get(&asset_key("species", name, at)?) {
         Some(number) => Ok(*number),
         None => refuse!("{at}: unknown species {} (not in {})", repr_text(name), self.file),
      }
   }
}

/// The world's methods.
fn compile_methods(given: Option<&Json>, vehicles: &[String]) -> Outcome<Vec<Method>> {
   let vehicle_bit = |name: &Json| {
      let place = vehicles
         .iter()
         .position(|own| Some(own.as_str()) == name.as_text());
      place.map(|place| 1i64 << place)
   };
   let every_vehicle = (1 << vehicles.len()) - 1;
   let Some(given) = given.filter(|given| !given.is_null()) else {
      return Ok(vec![Method {
         name: DEFAULT_METHOD.to_string(),
         trigger: 0,
         vehicles: every_vehicle,
      }]);
   };
   let Some(listed) = given
      .as_array()
      .filter(|listed| (1..=MAX_METHODS).contains(&listed.len()))
   else {
      refuse!("world encounter_methods: 1-{MAX_METHODS} methods");
   };
   let mut methods: Vec<Method> = Vec::new();

   for (index, method) in listed.iter().enumerate() {
      let at = format!("world encounter_methods {index}");
      check_keys(Some(method), METHOD_KEYS, &at)?;
      let Some(name) = unique_name(method, methods.iter().map(|method| &method.name)) else {
         refuse!("{at}: needs a unique name");
      };
      let at = format!("{at} ({name})");
      let trigger = match method.get("trigger") {
         None => Some(0),
         Some(trigger) => TRIGGERS
            .iter()
            .position(|known| Some(*known) == trigger.as_text()),
      };
      let Some(trigger) = trigger else {
         refuse!("{at}: trigger must be one of {}", TRIGGERS.join(", "));
      };
      let bits = match method.get("vehicles") {
         None => Some(every_vehicle),
         Some(listed) => listed
            .as_array()
            .and_then(|listed| listed.iter().map(vehicle_bit).sum::<Option<i64>>()),
      };
      let Some(bits) = bits else {
         refuse!("{at}: vehicles lists vehicle classes ({})", vehicles.join(", "));
      };

      if trigger != 0 && method.has("vehicles") {
         refuse!("{at}: vehicles apply to step methods only");
      }

      methods.push(Method {
         name: name.to_string(),
         trigger,
         vehicles: if trigger == 0 { bits } else { 0 },
      });
   }

   Ok(methods)
}

/// The name of something, unless it is blank or taken.
fn unique_name<'n, 't>(from: &'n Json, mut taken: impl Iterator<Item = &'t String>) -> Option<&'n str> {
   let name = from.text("name").filter(|name| !stripped(name).is_empty())?;
   (!taken.any(|taken| taken == name)).then_some(name)
}

/// The world's conditions.
fn compile_conditions(given: Option<&Json>) -> Outcome<Vec<String>> {
   let Some(given) = given.filter(|given| !given.is_null()) else {
      return Ok(Vec::new());
   };
   let Some(listed) = given.as_array().filter(|listed| listed.len() <= MAX_CONDITIONS) else {
      refuse!("world encounter_conditions: up to {MAX_CONDITIONS} names");
   };
   let mut names = Vec::new();

   for (index, name) in listed.iter().enumerate() {
      match name.as_text().filter(|name| !stripped(name).is_empty()) {
         Some(name) => names.push(name.to_string()),
         None => refuse!("world encounter_conditions {index}: needs a name"),
      }
   }

   if names.iter().collect::<HashSet<_>>().len() != names.len() {
      refuse!("world encounter_conditions: names must be unique");
   }

   Ok(names)
}

/// The place of a condition among the world's.
fn condition_place(conditions: &[String], name: &Json) -> Option<usize> {
   conditions
      .iter()
      .position(|condition| Some(condition.as_str()) == name.as_text())
}

/// The bits of a list of conditions.
fn condition_bits(names: Option<&Json>, conditions: &[String], at: &str) -> Outcome<u32> {
   let Some(names) = names.filter(|names| !names.is_null()) else {
      return Ok(0);
   };
   let Some(names) = names.as_array() else {
      refuse!("{at}: expected a list of condition names");
   };
   let mut bits = 0;

   for name in names {
      match condition_place(conditions, name) {
         Some(place) => bits |= 1 << place,
         None if conditions.is_empty() => refuse!(
            "{at}: unknown condition {} (the world lists no encounter_conditions)",
            repr(name)
         ),
         None => refuse!(
            "{at}: unknown condition {} (the world's: {})",
            repr(name),
            conditions.join(", ")
         ),
      }
   }

   Ok(bits)
}

/// A level, or the lowest and the highest.
fn read_levels(levels: Option<&Json>, level_max: i64, at: &str) -> Outcome<(i64, i64)> {
   let (lowest, highest) = match levels {
      Some(Json::Array(range)) if range.len() == 2 => (&range[0], &range[1]),
      Some(level @ (Json::Integer(_) | Json::BigInteger(_))) => (level, level),
      _ => refuse!("{at}: levels is a level or [lowest, highest]"),
   };
   let at = format!("{at} levels");
   let lowest = integer(Some(lowest), 1, level_max, &at)?;
   Ok((lowest, integer(Some(highest), lowest, level_max, &at)?))
}

fn compile_entries(
   given: Option<&Json>,
   species: &Species,
   conditions: &[String],
   at: &str,
) -> Outcome<Rc<[Entry]>> {
   let Some(listed) = given
      .and_then(Json::as_array)
      .filter(|listed| listed.len() <= MAX_ENTRIES)
   else {
      refuse!("{at}: entries lists up to {MAX_ENTRIES} entries (an empty table rolls nothing)");
   };
   let mut entries = Vec::new();

   for (index, entry) in listed.iter().enumerate() {
      entries.push(compile_entry(
         entry,
         species,
         conditions,
         &format!("{at} entry {index}"),
      )?);
   }

   let worst: i128 = entries.iter().map(Entry::largest_weight).sum();

   if worst >= WEIGHT_SUM_LIMIT {
      refuse!(
         "{at}: weights times multipliers can reach {worst}; at most {} (P-18)",
         WEIGHT_SUM_LIMIT - 1
      );
   }

   Ok(entries.into())
}

fn compile_entry(entry: &Json, species: &Species, conditions: &[String], at: &str) -> Outcome<Entry> {
   check_keys(Some(entry), ENTRY_KEYS, at)?;
   let number = species.number(entry.get("species"), at)?;
   let (lowest, highest) = read_levels(entry.get("levels"), species.level_max, at)?;
   let weight = integer(entry.get("weight"), 1, MAX_WEIGHT, &format!("{at} weight"))?;
   let required = condition_bits(entry.get("requires"), conditions, &format!("{at} requires"))?;
   let excluded = condition_bits(entry.get("excludes"), conditions, &format!("{at} excludes"))?;

   if required & excluded != 0 {
      refuse!("{at}: a condition is both required and excluded");
   }

   let listed = match entry.get("modifiers") {
      None => &[],
      Some(Json::Array(listed)) if listed.len() <= MAX_MODIFIERS => listed.as_slice(),
      Some(_) => refuse!("{at}: modifiers lists up to {MAX_MODIFIERS} modifiers"),
   };
   let mut modifiers = Vec::new();

   for (index, modifier) in listed.iter().enumerate() {
      let at = format!("{at} modifier {index}");
      check_keys(Some(modifier), MODIFIER_KEYS, &at)?;
      let when = modifier.get("when");
      let Some(condition) = when.and_then(|when| condition_place(conditions, when)) else {
         refuse!("{at}: unknown condition {}", shown(when));
      };
      let multiplier = read_multiplier(modifier.get("multiply"), &format!("{at} multiply"))?;
      modifiers.push((condition, multiplier));
   }

   Ok(Entry {
      species: number,
      lowest,
      highest,
      weight,
      required,
      excluded,
      modifiers,
   })
}

/// Reads an encounter file; its tables are under "tables".
fn load_file(path: &Path, at: &str, sources: &Sources) -> Outcome<Rc<Json>> {
   let file = sources.load(path, at)?;
   check_keys(Some(&file), FILE_KEYS, at)?;

   if file.text("schema") != Some(SCHEMA) {
      refuse!("{at}: schema must be '{SCHEMA}'");
   }

   if file
      .get("tables")
      .is_some_and(|tables| tables.as_array().is_none())
   {
      refuse!("{at}: tables must be a list");
   }

   Ok(file)
}

/// Where the encounter compiler reads a world from.
pub struct EncounterSource<'a> {
   /// The world manifest.
   pub world: &'a Json,
   /// Its folder.
   pub folder: &'a Path,
   /// The movement modes' names.
   pub vehicles: &'a [String],
   /// The files of the maps to compile, by name.
   pub maps: &'a [(&'a String, &'a PathBuf)],
   /// The maps that are changed by the rules of their place in the world.
   pub changed_maps: &'a IndexMap<String, (PathBuf, Rc<Json>)>,
   /// The manifests.
   pub sources: &'a Sources,
}

/// Compiles the encounter tables of a world's maps.
pub fn compile(source: &EncounterSource) -> Outcome<WorldEncounters> {
   let mut compiler = Compiler::new(source)?;
   compiler.read_shared()?;
   let mut uses = IndexMap::new();

   for (name, path) in source.maps {
      uses.insert(name.to_string(), compiler.read_map(name, path)?);
   }

   let tables: Vec<Table> = compiler.tables.into_keys().collect();
   let entries: usize = tables.iter().map(|table| table.entries.len()).sum();

   if tables.len() > MAX_TABLES {
      refuse!(
         "world: {} distinct encounter tables; at most {MAX_TABLES}",
         tables.len()
      );
   }

   if entries > MAX_ALL_ENTRIES {
      refuse!("world: {entries} encounter entries; at most {MAX_ALL_ENTRIES}");
   }

   Ok(WorldEncounters {
      methods: compiler.methods,
      conditions: compiler.conditions,
      tables,
      uses,
      species: compiler.species.map(|species| species.names).unwrap_or_default(),
      shared: compiler.shared.into_keys().collect(),
   })
}

struct Compiler<'a> {
   source: &'a EncounterSource<'a>,
   methods: Vec<Method>,
   conditions: Vec<String>,
   /// Read when the first table needs them.
   species: Option<Species>,
   shared: IndexMap<String, Table>,
   /// The different tables, in the order of their numbers.
   tables: IndexMap<Table, ()>,
}

impl<'a> Compiler<'a> {
   fn new(source: &'a EncounterSource<'a>) -> Outcome<Self> {
      let world = source.world;
      let mut compiler = Self {
         source,
         methods: compile_methods(world.get(ENCOUNTER_METHODS), source.vehicles)?,
         conditions: compile_conditions(world.get("encounter_conditions"))?,
         species: None,
         shared: IndexMap::new(),
         tables: IndexMap::new(),
      };

      if let Some(battle) = world.given("battle") {
         if battle.as_text().is_none() {
            refuse!("world battle: expected a file name");
         }

         compiler.check_context()?;
      }

      Ok(compiler)
   }

   /// The battle's names of methods and map kinds are the world's.
   fn check_context(&mut self) -> Outcome<()> {
      let world = self.source.world;
      let methods = Json::array(self.methods.iter().map(|method| method.name.as_str()));
      let methods = world.given(ENCOUNTER_METHODS).map_or(Json::Null, |_| methods);
      let kinds = world.get(MAP_KINDS).and_then(Json::as_array).map(|kinds| {
         let names = kinds.iter().filter(|kind| kind.as_text().is_some());
         Json::array(names.cloned())
      });
      let names = Json::object([
         (ENCOUNTER_METHODS, methods),
         (MAP_KINDS, kinds.unwrap_or(Json::Null)),
      ]);
      check_world(&self.species("world")?.context, &names, "world battle")
   }

   fn species(&mut self, at: &str) -> Outcome<&Species> {
      if self.species.is_none() {
         let Some(battle) = self.source.world.text("battle") else {
            refuse!(
               "{at}: encounters name species, so the world needs \"battle\" (its capsule.battle/1 manifest)"
            );
         };
         let path = self.source.folder.join(battle);
         self.species = Some(Species::load(&path, self.source.sources)?);
      }

      Ok(self.species.as_ref().expect("just read"))
   }

   fn entries(&mut self, table: &Json, at: &str) -> Outcome<Rc<[Entry]>> {
      self.species(at)?;
      let species = self.species.as_ref().expect("just read");
      compile_entries(table.get("entries"), species, &self.conditions, at)
   }

   fn read_shared(&mut self) -> Outcome<()> {
      let Some(file) = self.source.world.given("encounter_tables") else {
         return Ok(());
      };
      let Some(file) = file.as_text() else {
         refuse!("world encounter_tables: expected a file name");
      };
      let at = format!("shared encounter tables {file}");
      let file = load_file(&self.source.folder.join(file), &at, self.source.sources)?;

      for (index, table) in file.entries("tables").iter().enumerate() {
         check_keys(Some(table), SHARED_TABLE_KEYS, &format!("{at} table {index}"))?;
         let Some(name) = unique_name(table, self.shared.keys()) else {
            refuse!("{at} table {index}: needs a unique name");
         };
         let at = format!("{at} table {}", repr_text(name));
         let rate = read_rate(table.get("rate"), &at)?;
         let entries = self.entries(table, &at)?;
         self.shared.insert(name.to_string(), Table { rate, entries });
      }

      Ok(())
   }

   fn read_map(&mut self, name: &str, path: &Path) -> Outcome<Vec<TableUse>> {
      let at = format!("map {}", repr_text(name));
      let map = match self.source.changed_maps.get(name) {
         Some((_, map)) => map.clone(),
         None => self.source.sources.load(path, &at)?,
      };
      let Some(file) = map.given("encounters") else {
         return Ok(Vec::new());
      };
      let Some(file) = file.as_text() else {
         refuse!("{at} encounters: expected a file name");
      };
      let at = format!("{at} encounters {file}");
      let folder = path.parent().unwrap_or(Path::new(""));
      let file = load_file(&folder.join(file), &at, self.source.sources)?;
      let mut uses: Vec<TableUse> = Vec::new();

      for (index, table) in file.entries("tables").iter().enumerate() {
         let at = format!("{at} table {index}");
         let (slot, method) = self.read_place(table, &uses, &at)?;
         let at = format!("{at} (slot {slot}, {})", self.methods[method].name);
         let table = self.read_table(table, &at)?;
         let table = self.tables.insert_full(table, ()).0;
         uses.push(TableUse { slot, method, table });
      }

      uses.sort();
      Ok(uses)
   }

   /// The slot and method of a map's table; no other table may have them.
   fn read_place(&self, table: &Json, others: &[TableUse], at: &str) -> Outcome<(i64, usize)> {
      check_keys(Some(table), MAP_TABLE_KEYS, at)?;
      let slot = integer(table.get("slot"), 0, MAX_SLOTS - 1, &format!("{at} slot"))?;
      let method = match table.get("method") {
         None => Some(0),
         Some(named) => {
            let is_named = |method: &Method| Some(method.name.as_str()) == named.as_text();
            self.methods.iter().position(is_named)
         }
      };
      let Some(method) = method else {
         let names: Vec<&str> = self.methods.iter().map(|method| method.name.as_str()).collect();
         refuse!(
            "{at}: unknown method {} (the world's: {})",
            shown(table.get("method")),
            names.join(", ")
         );
      };

      if let Some(other) = others
         .iter()
         .position(|other| (other.slot, other.method) == (slot, method))
      {
         refuse!(
            "{at}: slot {slot} already has a {} table (table {other})",
            repr_text(&self.methods[method].name)
         );
      }

      Ok((slot, method))
   }

   /// A map's own table, or the shared one it names.
   fn read_table(&mut self, table: &Json, at: &str) -> Outcome<Table> {
      let Some(name) = table.given("table") else {
         let rate = read_rate(table.get("rate"), at)?;
         return Ok(Table {
            rate,
            entries: self.entries(table, at)?,
         });
      };

      if table.given("entries").is_some() {
         refuse!("{at}: give entries or a shared table, not both");
      }

      let Some(shared) = name.as_text().and_then(|name| self.shared.get(name)) else {
         let has_file = self
            .source
            .world
            .get("encounter_tables")
            .is_some_and(Json::is_true);
         let why = if has_file {
            ""
         } else {
            " (the world names no encounter_tables file)"
         };
         refuse!("{at}: unknown shared table {}{why}", repr(name));
      };
      let rate = match table.given("rate") {
         Some(rate) => read_rate(Some(rate), at)?,
         None => shared.rate,
      };
      Ok(Table {
         rate,
         entries: shared.entries.clone(),
      })
   }
}

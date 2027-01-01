//! Compiles a game's bestiary: its entries and their numberings, the fields the game declares for them, and what the
//! engine computes of them. It refuses what the engine's bestiary compiler refuses, in the same order and words.

pub mod checks;
pub mod functions;
pub mod habitat;
pub mod held_items;
pub mod outline;
pub mod parameters;
pub mod places;
pub mod research;
pub mod reveal;
pub mod values;

use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use self::checks::{check_keys, joined};
use self::functions::{
   Function, HABITAT_KIND, HELD_ITEMS_KIND, RESEARCH_KIND, REVEAL_KIND, functions, of_kind,
};
use self::habitat::Habitat;
use self::held_items::HeldItems;
use self::outline::{Area, Dex, Entry, areas, dexes, entries};
use self::parameters::{Parameter, parameters};
use self::places::Places;
use self::research::Research;
use self::reveal::Reveal;
use self::values::{Resolver, Value};
use super::battle::manifest::{self as battle_manifest, file_name};
use super::encounter_compiler::{Species, read_battle};
use super::manifest_paths::resolved;
use super::text_encoder::CodePage;
use super::world::{self, Sources};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The manifest's schema.
pub const SCHEMA: &str = "capsule.bestiary/1";

/// Key of a connector plugin's block.
const EXTENSION_KEY: &str = "ext";

/// Bytes at the start of the bestiary's part of a save, and of each parameter in it.
const SAVE_HEAD_BYTES: usize = 3;

/// Bytes a parameter takes in the head of the bestiary's part of a save.
const SAVE_PARAMETER_BYTES: usize = 5;

const FILE_KEYS: &[&str] = &[
   "areas",
   "dexes",
   "entries",
   "functions",
   "id",
   "parameters",
   "schema",
   "values",
];

/// The files of the game a bestiary belongs to.
pub struct Surroundings<'a> {
   /// The game's world: its encounter tables give the habitats.
   pub world: Option<&'a Path>,
   /// The game's battle; without it the world's.
   pub battle: Option<&'a Path>,
   /// The game's code page.
   pub code_page: &'a CodePage,
   /// How many entries the project says its dex has.
   pub dex_entries: Option<&'a Json>,
   /// The manifests.
   pub sources: &'a Sources,
}

/// A compiled bestiary.
#[derive(Clone, Debug)]
pub struct CompiledBestiary {
   /// The entries.
   pub entries: Vec<Entry>,
   /// The dexes.
   pub dexes: Vec<Dex>,
   /// The parameters.
   pub parameters: Vec<Parameter>,
   /// The areas.
   pub areas: Vec<Area>,
   /// The functions.
   pub functions: Vec<Function>,
   /// The entries' species by number.
   pub species: Vec<Option<usize>>,
   /// The values, by parameter and entry.
   pub values: Vec<Vec<Value>>,
   /// The habitats, when a function gives them.
   pub habitat: Option<Habitat>,
   /// The reveal rules, when a function gives them.
   pub reveal: Option<Reveal>,
   /// The held items, when a function gives them.
   pub held_items: Option<HeldItems>,
   /// The research, when a function gives it.
   pub research: Option<Research>,
   /// Where the areas and dexes are, when the world has a tree.
   pub places: Option<Places>,
   /// The battle's species in the order of their numbers.
   pub species_names: Vec<String>,
   /// What is probably not meant.
   pub warnings: Vec<String>,
}

impl CompiledBestiary {
   /// Bytes the values that change take in memory.
   pub fn save_bytes(&self) -> usize {
      let saved = self.parameters.iter().filter(|parameter| parameter.is_saved);
      saved.map(|parameter| parameter.bytes).sum::<usize>() * self.entries.len()
   }

   /// Bytes the bestiary takes in a save.
   pub fn save_section_bytes(&self) -> usize {
      match self
         .parameters
         .iter()
         .filter(|parameter| parameter.is_saved)
         .count()
      {
         0 => 0,
         count => SAVE_HEAD_BYTES + count * SAVE_PARAMETER_BYTES + self.save_bytes(),
      }
   }

   /// An entry's place.
   pub fn entry(&self, key: &str) -> Option<usize> {
      self.entries.iter().position(|entry| entry.key == key)
   }
}

/// Reads a bestiary manifest without its plugins' blocks, and checks what it is.
pub fn load(path: &Path, sources: &Sources) -> Outcome<Json> {
   let path = resolved(path);
   let file = file_name(&path);
   let mut bestiary = (*sources.load(&path, &file)?).clone();
   bestiary.remove(EXTENSION_KEY);

   for area in bestiary.list_mut("areas").into_iter().flatten() {
      area.remove(EXTENSION_KEY);
   }

   check_keys(&bestiary, FILE_KEYS, &file)?;

   if bestiary.text("schema") != Some(SCHEMA) {
      refuse!("{file}: schema must be '{SCHEMA}'");
   }

   Ok(bestiary)
}

/// A refusal of a world's compiler, which names the world.
fn of_world<T>(result: Outcome<T>, world: &Path) -> Outcome<T> {
   result.map_err(|e| StudioError::new(format!("world {}: {}", file_name(world), e.message())))
}

/// The battle a world names.
fn world_battle(world: &Path, sources: &Sources) -> Outcome<Option<PathBuf>> {
   let manifest = sources.load(world, &format!("world {}", file_name(world)))?;
   let folder = world.parent().unwrap_or(Path::new(""));
   Ok(manifest
      .text("battle")
      .map(|battle| resolved(&folder.join(battle))))
}

/// Both manifests of a battle as one.
fn merged_battle(battle: &Path, sources: &Sources) -> Outcome<Json> {
   let parts = read_battle(battle, sources)?;
   Ok(battle_manifest::merge(parts.battle, parts.structure))
}

/// Compiles a bestiary.
pub fn compile(path: &Path, game: &Surroundings<'_>) -> Outcome<CompiledBestiary> {
   let path = resolved(path);
   let file = file_name(&path);
   let bestiary = load(&path, game.sources)?;
   let world = game.world.map(resolved);
   let entries = entries(&bestiary, &file)?;

   if let Some(count) = game
      .dex_entries
      .filter(|count| **count != Json::from(entries.len()))
   {
      refuse!(
         "{file}: the project's dex has {} entries but the bestiary has {}; leave \"dex\" out of project.json (the \
          bestiary gives it) or make them agree",
         plain(count),
         entries.len()
      );
   }

   let world_maps = match &world {
      Some(world) => Some(of_world(world::map_names(world, game.sources), world)?),
      None => None,
   };
   let areas = areas(&bestiary, &file, world_maps.as_deref())?;
   let mut dexes = dexes(&bestiary, &entries, &file)?;
   let functions = functions(&bestiary, &file)?;
   let parameters = parameters(&bestiary, &file)?;
   let mut twice: Vec<&str> = functions
      .iter()
      .map(|function| function.name.as_str())
      .filter(|name| parameters.iter().any(|parameter| parameter.name == *name))
      .collect();
   twice.sort_unstable();

   if !twice.is_empty() {
      refuse!("{file}: {} is both a parameter and a function", twice.join(", "));
   }

   let battle = match (game.battle, &world) {
      (Some(battle), _) => Some(resolved(battle)),
      (None, Some(world)) => world_battle(world, game.sources)?,
      (None, None) => None,
   };
   let species = match &battle {
      Some(battle) => Some(
         Species::load(battle, game.sources)
            .map_err(|e| StudioError::new(format!("{file}: {}", e.message())))?,
      ),
      None => None,
   };
   let resolver = Resolver::new(species.as_ref(), &areas, game.code_page);
   let species_of = |entry: &Entry| match &entry.species {
      Some(name) => {
         let at = format!("{file}: entry {} species", repr_text(&entry.key));
         resolver.species_number(&name.as_str().into(), &at).map(Some)
      }
      None => Ok(None),
   };
   let entry_species = entries.iter().map(species_of).collect::<Outcome<Vec<_>>>()?;
   let given = Given {
      bestiary: &bestiary,
      entries: &entries,
      parameters: &parameters,
      functions: &functions,
      file: &file,
   };
   let (values, changes) = given.values(&resolver)?;

   let mut warnings = Vec::new();
   let mut habitat = None;

   if let Some(function) = of_kind(&functions, HABITAT_KIND) {
      let Some(world) = &world else {
         refuse!(
            "{file}: the {} function reads the world's encounter tables, but the project names no world (\"maps\")",
            repr_text(&function.name)
         );
      };
      let encounters = of_world(world::read_encounters(world, game.sources), world)?;
      let (made, unplaced) =
         habitat::compile(&encounters, &areas, &entries, &function.tiers, changes, &file)?;
      warnings = unplaced;
      habitat = Some(made);
   }

   let reveal = match of_kind(&functions, REVEAL_KIND) {
      Some(function) => Some(reveal::compile(function, &functions, &parameters, &file)?),
      None => None,
   };
   let held_items = match of_kind(&functions, HELD_ITEMS_KIND) {
      Some(function) => {
         let name = repr_text(&function.name);
         let Some(battle) = &battle else {
            refuse!(
               "{file}: the {name} function reads the battle manifest's species, but the project names no battle \
                manifest (\"battle\")"
            );
         };
         let merged = merged_battle(battle, game.sources)
            .map_err(|e| StudioError::new(format!("{file}: {name}: {}", e.message())))?;
         Some(held_items::compile(
            &merged,
            &file_name(battle),
            &entries,
            &function.name,
            &file,
         )?)
      }
      None => None,
   };
   let research = match of_kind(&functions, RESEARCH_KIND) {
      Some(function) => {
         let moves = given.moves(function, battle.as_deref(), game.sources)?;
         let known = research::Known {
            parameters: &parameters,
            entries: &entries,
            moves: moves.as_deref(),
         };
         Some(research::compile(function, &known, &file)?)
      }
      None => None,
   };
   let places = match &world {
      Some(world) => {
         let tree = of_world(world::read_tree(world, game.sources), world)?;
         places::compile(tree.as_ref(), &areas, &mut dexes, habitat.as_ref(), &file)?
      }
      None => None,
   };

   Ok(CompiledBestiary {
      entries,
      dexes,
      parameters,
      areas,
      functions,
      species: entry_species,
      values,
      habitat,
      reveal,
      held_items,
      research,
      places,
      species_names: species.map(|species| species.names).unwrap_or_default(),
      warnings,
   })
}

/// The entries' changes of their habitats.
type Overrides = Vec<Option<values::Override>>;

/// A bestiary whose parts are read, to read its values.
struct Given<'a> {
   bestiary: &'a Json,
   entries: &'a [Entry],
   parameters: &'a [Parameter],
   functions: &'a [Function],
   file: &'a str,
}

impl Given<'_> {
   /// The values by parameter and entry, and the habitat changes by entry.
   fn values(&self, resolver: &Resolver<'_>) -> Outcome<(Vec<Vec<Value>>, Overrides)> {
      let (file, count) = (self.file, self.entries.len());
      let empty = Json::object([]);
      let given = self.bestiary.get("values").unwrap_or(&empty);
      let Some(given) = given.as_object() else {
         refuse!("{file}: values maps entry keys to their values");
      };
      let numbers: IndexMap<&str, usize> = self
         .entries
         .iter()
         .map(|entry| entry.key.as_str())
         .zip(0..)
         .collect();

      if let Some(unknown) = given.keys().find(|key| !numbers.contains_key(key.as_str())) {
         refuse!("{file}: values: unknown entry {}", repr_text(unknown));
      }

      let mut values = Vec::new();
      let mut changes = vec![None; count];

      for parameter in self.parameters {
         let at = format!("{file}: parameter {}", repr_text(&parameter.name));
         values.push(vec![resolver.default(parameter, &at)?; count]);
      }

      for (key, given) in given {
         let at = format!("{file}: entry {}", repr_text(key));
         let Some(given) = given.as_object() else {
            refuse!("{at}: values is an object of parameter values");
         };
         let entry = numbers[key.as_str()];

         for (name, value) in given {
            if of_kind(self.functions, HABITAT_KIND).is_some_and(|function| function.name == *name) {
               changes[entry] = Some(resolver.habitat_override(value, &format!("{at} {name}"))?);
               continue;
            }

            let number = self.parameter_of(name, &at)?;
            let parameter = &self.parameters[number];
            values[number][entry] = resolver.value(parameter, value, &format!("{at} {name}"))?;
         }
      }

      Ok((values, changes))
   }

   /// The parameter an entry gives a value for.
   fn parameter_of(&self, name: &str, at: &str) -> Outcome<usize> {
      let shown = repr_text(name);

      match self.functions.iter().find(|function| function.name == name) {
         Some(function) if function.kind == HELD_ITEMS_KIND => refuse!(
            "{at}: {shown} is the held_items function: its items come from the battle manifest's species \
             (unowned_items), an entry gives no value for it"
         ),
         Some(_) => refuse!("{at}: {shown} is a function that takes no per-entry value"),
         None => {}
      }

      let Some(number) = self
         .parameters
         .iter()
         .position(|parameter| parameter.name == name)
      else {
         let mut functions: Vec<&str> = self.functions.iter().map(|own| own.name.as_str()).collect();
         functions.sort_unstable();
         let parameters = self.parameters.iter().map(|own| own.name.as_str());
         refuse!(
            "{at}: unknown parameter {shown} ({})",
            joined(parameters.chain(functions), "the manifest declares none")
         );
      };

      if self.parameters[number].is_saved {
         refuse!(
            "{at}: {shown} is a save parameter: its values come from play (its start is its \"default\")"
         );
      }

      Ok(number)
   }

   /// The battle's moves, when a research task names one.
   fn moves(
      &self,
      research: &Function,
      battle: Option<&Path>,
      sources: &Sources,
   ) -> Outcome<Option<Vec<String>>> {
      let mut tasks = research.given.entries("tasks").iter();
      let Some(battle) = battle.filter(|_| tasks.any(|task| task.given("move").is_some())) else {
         return Ok(None);
      };
      move_names(battle, sources).map(Some)
   }
}

/// The names of a battle's moves, in its order.
pub fn move_names(battle: &Path, sources: &Sources) -> Outcome<Vec<String>> {
   let merged = merged_battle(battle, sources)
      .map_err(|e| StudioError::new(format!("battle {}: {}", file_name(battle), e.message())))?;
   let moves = merged.entries("moves").iter();
   let named = moves.filter(|own| own.as_object().is_some());
   Ok(named
      .map(|own| own.get("name").map_or("None".to_string(), plain))
      .collect())
}

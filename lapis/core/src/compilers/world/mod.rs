//! Compiles a whole world: its rules, its tilesets and maps, and everything that ties them together. It refuses what
//! the engine's world compiler refuses, in the same order and words.

pub mod explain;
pub mod parts;
pub mod rules;
pub mod settings;
pub mod sources;
pub mod tree;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use self::rules::{
   Behavior, Darkness, DrawOrder, Elevation, FadeRule, FlightPoint, StartPlace, VehicleClass,
};
use self::settings::{Clock, DoorBinding, Interaction, PlotNames, Plots, Spotters, WorldOverrideSet};
pub use self::sources::{Snapshot, Sources};
use self::tree::WorldTree;
use super::compiled_map::CompiledMap;
use super::encounter_compiler::{self, EncounterSource, WorldEncounters};
use super::event_compiler::{self, EventGround, MapEvents, StepHook};
use super::location_compiler::{self, LocationSource, WorldLocations};
use super::manifest_paths::resolved;
use super::manifests::check_keys;
use super::map_compiler::{self, MAX_MAP_KINDS, Tilesets, WorldRules, name_list};
use super::object_compiler::{self, MapObjects, ObjectNames};
use super::script_names::ScriptNames;
use super::text_encoder::default_page;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::format::{MAX_MAP_TAGS, WORLD_SCHEMA};

const WORLD_KEYS: &[&str] = &[
   "schema",
   "id",
   "vehicle_classes",
   "behaviors",
   "elevations",
   "elevation_priority",
   "tilesets",
   "maps",
   "start",
   "map_groups",
   "battle",
   "encounter_methods",
   "encounter_conditions",
   "encounter_tables",
   "scripts",
   "step_hooks",
   "transition",
   "banner_styles",
   "locations",
   "object_kinds",
   "map_tags",
   "flight_points",
   "darkness_levels",
   "draw_order",
   "doors",
   "interactions",
   "spotters",
   "clock",
   "plots",
   "map_kinds",
   "fade_rules",
   "worlds",
   "advanced",
];

/// Connector plugins' blocks, which are checked on their own.
const EXTENSION_KEY: &str = "ext";

/// The maps' events and objects with the names they use.
#[derive(Clone, Debug, Default)]
pub struct WorldEvents {
   /// The maps' events.
   pub events: IndexMap<String, MapEvents>,
   /// The world's step hooks.
   pub hooks: Vec<StepHook>,
   /// The scripts' names.
   pub names: ScriptNames,
   /// The maps' objects.
   pub objects: IndexMap<String, MapObjects>,
   /// The self switches the objects use.
   pub self_switches: i64,
}

/// A compiled world.
pub struct CompiledWorld {
   /// The movement modes.
   pub vehicles: Vec<VehicleClass>,
   /// The behaviors.
   pub behaviors: Vec<Behavior>,
   /// The levels.
   pub elevations: Vec<Elevation>,
   /// The darkness levels.
   pub darkness: Vec<Darkness>,
   /// The tilesets, by name.
   pub tilesets: Tilesets,
   /// The maps, by name.
   pub maps: IndexMap<String, Rc<CompiledMap>>,
   /// Every map of the world, in order.
   pub map_names: Vec<String>,
   /// Where the game starts.
   pub start: StartPlace,
   /// The flight points.
   pub flight_points: Vec<FlightPoint>,
   /// The encounters.
   pub encounters: WorldEncounters,
   /// The locations.
   pub locations: WorldLocations,
   /// Events, objects and names.
   pub events: WorldEvents,
   /// The draw order, when the world gives one.
   pub draw_order: Option<DrawOrder>,
   /// The maps' door bindings.
   pub doors: IndexMap<String, Vec<DoorBinding>>,
   /// The cell interactions.
   pub interactions: Vec<Interaction>,
   /// How groups of spotters are handled.
   pub spotters: Option<Spotters>,
   /// The clock.
   pub clock: Option<Clock>,
   /// The plots.
   pub plots: Option<Plots>,
   /// The override sets.
   pub override_sets: Vec<WorldOverrideSet>,
   /// The fade rules.
   pub fade_rules: Vec<FadeRule>,
   /// The tree of worlds, regions and subregions.
   pub tree: Option<WorldTree>,
   /// The maps' rule modules, as bits.
   pub tree_modules: IndexMap<String, u64>,
   /// The maps' flight menus, when a map gives its own.
   pub tree_flights: Option<IndexMap<String, usize>>,
   /// The maps' own fade rules.
   pub tree_fades: IndexMap<String, Vec<FadeRule>>,
}

/// Which part of a world to compile.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scope<'a> {
   /// Only these maps, with the tilesets they draw from; none: all of them. The rest of the world is checked anyway.
   pub maps: Option<&'a [String]>,
   /// The scripts manifest the game's project names.
   pub scripts: Option<&'a Path>,
}

/// The files a world lists under a key, by name.
pub(crate) fn listed_files(world: &Json, key: &str, folder: &Path) -> Outcome<IndexMap<String, PathBuf>> {
   let Some(listed) = world.get(key).filter(|listed| rules::is_truthy(Some(listed))) else {
      return Ok(IndexMap::new());
   };
   let Some(entries) = listed.as_object() else {
      refuse!("world: {key} names files by their relative paths");
   };
   let file = |(name, path): (&String, &Json)| match path.as_text() {
      Some(path) => Ok((name.clone(), resolved(&folder.join(path)))),
      None => refuse!("world: {key} names files by their relative paths"),
   };
   entries.iter().map(file).collect()
}

/// The maps' manifests by name, with their files.
pub(crate) type MapFiles = IndexMap<String, (PathBuf, Rc<Json>)>;

/// Reads a world manifest without its connectors' blocks.
fn load_world(file: &Path, sources: &Sources) -> Outcome<Json> {
   let mut world = (*sources.load(file, "world")?).clone();
   world.remove(EXTENSION_KEY);
   check_keys(Some(&world), WORLD_KEYS, "world")?;
   Ok(world)
}

/// Compiles a world and everything it lists.
pub fn compile(file: &Path, sources: &Sources, scope: Scope) -> Outcome<CompiledWorld> {
   let file = resolved(file);
   let world = load_world(&file, sources)?;

   if world.text("schema") != Some(WORLD_SCHEMA) {
      refuse!("world: schema must be '{WORLD_SCHEMA}'");
   }

   let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
   tree::check_advanced(&world)?;
   let map_paths = listed_files(&world, "maps", &folder)?;
   let map_names: Vec<String> = map_paths.keys().cloned().collect();
   let is_wanted = |name: &String| scope.maps.is_none_or(|maps| maps.contains(name));

   // With a tree, everything below reads the maps with the values their levels give them.
   let mut maps = MapFiles::new();
   let tree = tree::load(&world, &map_names)?;
   let mut resolved_tree = None;

   if let Some(tree) = tree {
      let given = load_maps(&map_paths, sources)?;
      let resolved = tree::resolve_maps(tree, &given, &file)?;
      let manifests = resolved.manifests.iter();
      maps = manifests
         .map(|(name, map)| (name.clone(), (map_paths[name].clone(), map.clone())))
         .collect();
      resolved_tree = Some(resolved);
   }

   let vehicles = rules::read_vehicles(&world)?;
   let vehicle_names: Vec<String> = vehicles.iter().map(|class| class.name.clone()).collect();
   let behaviors = rules::read_behaviors(&world, &vehicles)?;
   let elevations = rules::read_elevations(&world)?;
   let darkness = rules::read_darkness(&world)?;
   let tilesets = compile_tilesets(&world, &folder, &map_paths, &maps, sources, scope.maps)?;

   let map_rules = |world: &Json| -> Outcome<WorldRules> {
      Ok(WorldRules {
         behaviors: behaviors.iter().map(|behavior| behavior.name.clone()).collect(),
         tags: name_list(world, "map_tags", MAX_MAP_TAGS)?,
         darkest: darkness.len() as i64,
         kinds: name_list(world, "map_kinds", MAX_MAP_KINDS)?,
      })
   };
   let mut compiled = IndexMap::new();

   for (name, path) in map_paths.iter().filter(|(name, _)| is_wanted(name)) {
      let map = match sources.compiled_map(name) {
         Some(map) => map?,
         None => {
            let source = match maps.get(name) {
               Some((_, map)) => map.clone(),
               None => sources.load(path, &format!("map {}", repr_text(name)))?,
            };
            Rc::new(map_compiler::compile(
               name,
               &source,
               &tilesets,
               &map_rules(&world)?,
            )?)
         }
      };
      compiled.insert(name.clone(), map);
   }

   if compiled.is_empty() {
      refuse!("world: needs at least one map");
   }

   if compiled.values().map(|map| map.key).collect::<HashSet<_>>().len() != compiled.len() {
      refuse!("world: two map names give the same key");
   }

   rules::check_map_groups(&world, &map_names)?;
   let start = rules::read_start(&world, &map_names)?;
   let flight_points = rules::read_flight_points(&world, &map_names)?;
   rules::object_kinds(&world)?;
   let wanted_maps: Vec<(&String, &PathBuf)> = map_paths.iter().filter(|(name, _)| is_wanted(name)).collect();
   let encounters = encounter_compiler::compile(&EncounterSource {
      world: &world,
      folder: &folder,
      vehicles: &vehicle_names,
      maps: &wanted_maps,
      changed_maps: &maps,
      sources,
   })?;

   if maps.is_empty() {
      maps = load_maps(&map_paths, sources)?;
   }

   let scripts = parts::scripts_manifest(&world, &folder, scope.scripts)?;
   let events = compile_events(&world, &maps, parts::script_names(scripts.as_deref())?)?;
   let locations = location_compiler::compile(&LocationSource {
      world: &world,
      folder: &folder,
      maps: &maps,
      conditions: &encounters.conditions,
      code_page: &*default_page()?,
      field: parts::field_placeholders(scripts.as_deref())?.as_ref(),
   })?;
   let compiled_names: Vec<String> = compiled.keys().cloned().collect();
   let plot_names = PlotNames {
      maps: &compiled_names,
      world_maps: &map_names,
      objects: &events.objects,
      items: &|| parts::item_names(&world, &folder),
   };
   let draw_order = rules::read_draw_order(&world)?;
   let doors = settings::read_doors(&world, &compiled, &events.events)?;
   let behavior_names: Vec<String> = behaviors.iter().map(|behavior| behavior.name.clone()).collect();
   let interactions = settings::read_interactions(&world, &behavior_names, &vehicle_names, &events.names)?;
   let spotters = settings::read_spotters(&world, &events.names)?;
   let clock = settings::read_clock(&world)?;
   let plots = settings::read_plots(&world, &plot_names)?;
   let override_sets = settings::read_override_sets(&compiled, &events.names)?;
   let fade_rules = rules::fade_rules_of(&world)?;
   let (tree, tree_modules, tree_flights, tree_fades) = match resolved_tree {
      Some(maps) => (Some(maps.tree), maps.modules, maps.flights, maps.fades),
      None => (None, IndexMap::new(), None, IndexMap::new()),
   };

   Ok(CompiledWorld {
      vehicles,
      behaviors,
      elevations,
      darkness,
      tilesets,
      maps: compiled,
      map_names,
      start,
      flight_points,
      encounters,
      locations,
      events,
      draw_order,
      doors,
      interactions,
      spotters,
      clock,
      plots,
      override_sets,
      fade_rules,
      tree,
      tree_modules,
      tree_flights,
      tree_fades,
   })
}

fn load_maps(paths: &IndexMap<String, PathBuf>, sources: &Sources) -> Outcome<MapFiles> {
   let load = |(name, path): (&String, &PathBuf)| {
      let map = sources.load(path, &format!("map {}", repr_text(name)))?;
      Ok((name.clone(), (path.clone(), map)))
   };
   paths.iter().map(load).collect()
}

/// Compiles the tilesets the wanted maps draw from; a map that names none may use any.
fn compile_tilesets(
   world: &Json,
   folder: &Path,
   map_paths: &IndexMap<String, PathBuf>,
   maps: &MapFiles,
   sources: &Sources,
   wanted: Option<&[String]>,
) -> Outcome<Tilesets> {
   let mut used: Option<HashSet<String>> = wanted.map(|_| HashSet::new());

   for name in wanted.unwrap_or_default() {
      let Some(path) = map_paths.get(name) else {
         continue;
      };
      let map = match maps.get(name) {
         Some((_, map)) => Some(map.clone()),
         None => sources.load(path, "map").ok(),
      };

      match map.as_ref().and_then(|map| map.list("tilesets")) {
         Some(named) => {
            let named = named.iter().filter_map(Json::as_text).map(str::to_string);
            used.iter_mut().for_each(|used| used.extend(named.clone()));
         }
         None => {
            used = None;
            break;
         }
      }
   }

   let mut tilesets = Tilesets::new();
   let listed = world.get("tilesets").and_then(Json::as_object);

   for (name, path) in listed.into_iter().flatten() {
      let Some(path) = path.as_text() else {
         refuse!("world: tilesets names files by their relative paths");
      };

      if used.as_ref().is_none_or(|used| used.contains(name)) {
         let tileset = sources.tileset(name, &folder.join(path))?;
         tilesets.insert(name.clone(), tileset);
      }
   }

   Ok(tilesets)
}

/// Compiles the events and objects of a world's maps, and nothing else of it. With no scripts manifest given, the
/// world's own counts. The names of a manifest that was compiled already can be given with it.
pub fn check_events(
   file: &Path,
   sources: &Sources,
   scripts: Option<&Path>,
   known: Option<(PathBuf, ScriptNames)>,
) -> Outcome<()> {
   let file = resolved(file);
   let world = load_world(&file, sources)?;
   let folder = file.parent().unwrap_or(Path::new(""));
   let maps = load_maps(&listed_files(&world, "maps", folder)?, sources)?;
   let scripts = parts::scripts_manifest(&world, folder, scripts)?;
   let names = match known {
      Some((manifest, names)) if scripts.as_ref() == Some(&manifest) => names,
      _ => parts::script_names(scripts.as_deref())?,
   };
   compile_events(&world, &maps, names).map(|_| ())
}

/// Compiles the encounter tables of a world's maps, or of one of them, and nothing else of it. The maps are given as
/// far as the tables need them: with the names of their encounter files.
pub fn check_encounters(
   file: &Path,
   sources: &Sources,
   maps: &IndexMap<String, Json>,
   wanted: Option<&str>,
) -> Outcome<()> {
   let file = resolved(file);
   let world = load_world(&file, sources)?;
   let folder = file.parent().unwrap_or(Path::new(""));
   let paths = listed_files(&world, "maps", folder)?;
   let given = maps
      .iter()
      .filter_map(|(name, map)| Some((name.clone(), (paths.get(name)?.clone(), Rc::new(map.clone())))));
   let wanted_maps: Vec<(&String, &PathBuf)> = paths
      .iter()
      .filter(|(name, _)| wanted.is_none_or(|wanted| wanted == name.as_str()))
      .collect();
   let source = EncounterSource {
      world: &world,
      folder,
      vehicles: &rules::vehicle_names(&world),
      maps: &wanted_maps,
      changed_maps: &given.collect(),
      sources,
   };
   encounter_compiler::compile(&source).map(|_| ())
}

/// The names of a world's maps, in order; the maps are not read.
pub fn map_names(file: &Path, sources: &Sources) -> Outcome<Vec<String>> {
   let file = resolved(file);
   let world = load_world(&file, sources)?;
   let paths = listed_files(&world, "maps", file.parent().unwrap_or(Path::new("")))?;
   Ok(paths.into_keys().collect())
}

/// A world's tree of worlds, regions and subregions, when it has one; nothing else of the world is compiled.
pub fn read_tree(file: &Path, sources: &Sources) -> Outcome<Option<WorldTree>> {
   let world = load_world(&resolved(file), sources)?;
   tree::load(&world, &map_names(file, sources)?)
}

/// Compiles the encounter tables of every map as the world's levels give them, and nothing else of the world.
pub fn read_encounters(file: &Path, sources: &Sources) -> Outcome<WorldEncounters> {
   let file = resolved(file);
   let world = load_world(&file, sources)?;
   let folder = file.parent().unwrap_or(Path::new(""));
   let paths = listed_files(&world, "maps", folder)?;
   let names: Vec<String> = paths.keys().cloned().collect();
   let mut changed_maps = MapFiles::new();

   if let Some(tree) = tree::load(&world, &names)? {
      let given = load_maps(&paths, sources)?;
      let resolved_maps = tree::resolve_maps(tree, &given, &file)?.manifests.into_iter();
      changed_maps = resolved_maps
         .map(|(name, map)| (name.clone(), (paths[&name].clone(), map)))
         .collect();
   }

   encounter_compiler::compile(&EncounterSource {
      world: &world,
      folder,
      vehicles: &rules::vehicle_names(&world),
      maps: &paths.iter().collect::<Vec<_>>(),
      changed_maps: &changed_maps,
      sources,
   })
}

/// Compiles every map's events and objects. The maps need not compile for it.
pub fn compile_events(world: &Json, maps: &MapFiles, names: ScriptNames) -> Outcome<WorldEvents> {
   let map_names: Vec<String> = maps.keys().cloned().collect();
   let mut parsed = IndexMap::new();
   let mut grounds = IndexMap::new();

   for (name, (_, map)) in maps {
      parsed.insert(name.clone(), event_compiler::parse_map(name, map, &map_names)?);
   }

   for (name, (_, map)) in maps {
      grounds.insert(name.clone(), EventGround::of(map)?);
   }

   let events = event_compiler::compile(&parsed, &names, &grounds)?;
   let hooks = event_compiler::compile_hooks(world.get("step_hooks"))?;
   let mut parsed_objects = IndexMap::new();

   for (name, (_, map)) in maps {
      parsed_objects.insert(name.clone(), object_compiler::parse_objects(name, map)?);
   }

   let object_names = ObjectNames {
      scripts: &names,
      kinds: &rules::object_kinds(world)?,
      vehicles: &rules::vehicle_names(world),
   };
   let (objects, self_switches) = object_compiler::compile(&parsed_objects, &object_names, &grounds)?;
   let listed = parsed_objects
      .iter()
      .map(|(name, objects)| (name.clone(), objects.names()));
   event_compiler::check_ids(&map_names, &listed.collect())?;
   Ok(WorldEvents {
      events,
      hooks,
      names,
      objects,
      self_switches,
   })
}

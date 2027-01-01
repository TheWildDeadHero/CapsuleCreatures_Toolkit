//! Compiles the maps' objects: characters, spotters and pickups with their event pages, movements and move routes.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use super::event_compiler::{DIRECTIONS, EventGround, MAX_ELEVATION, MAX_VALUE, MIN_VALUE, read_at, word};
use super::manifests::{asset_key, check_keys, integer, shown};
use super::route_compiler::{
   self, DEFAULT_OPTIONS, MAX_FREQUENCY, MAX_SPEED, OPTIONS, RouteError, RouteNames,
};
use super::script_names::{NO_CONDITION, ScriptNames};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::format::Cell;
use crate::worlds::map_cells;

mod pages;
mod reading;

pub use reading::settings_of;
use reading::{
   check_runs, directions, packed, read_facing, read_movement, read_options, read_pace, read_range,
   read_trigger, sprite,
};

/// Movements, in the engine's order.
pub const MOVEMENTS: [&str; 16] = [
   "static",
   "look_around",
   "wander",
   "pace_vertical",
   "pace_horizontal",
   "schedule",
   "approach",
   "custom",
   "turn",
   "roam",
   "rotate",
   "patrol",
   "circuit",
   "mirror",
   "in_place",
   "invisible",
];

/// The movement that follows a route.
const CUSTOM: usize = 7;

/// A movement the engine does not have yet.
const SCHEDULE: &str = "schedule";

/// What starts an object's script, in the engine's order.
pub const TRIGGERS: [&str; 5] = ["action", "player_touch", "event_touch", "autorun", "parallel"];

const AUTORUN: usize = 3;
const PARALLEL: usize = 4;

/// How long a turning object waits.
pub const DELAYS: [&str; 2] = ["medium", "short"];

/// How fast an object walks in place.
pub const PACES: [&str; 4] = ["slow", "walk", "jog", "run"];

/// An object's own switches.
pub const SELF_SWITCHES: [&str; 4] = ["A", "B", "C", "D"];

/// Objects of a map.
pub const MAX_OBJECTS: usize = 15;

/// Objects of a map whose objects spawn near the player.
pub const MAX_VIEW_OBJECTS: usize = 64;

/// Longest sight of a spotter.
pub const MAX_SIGHT: i64 = 8;

/// Largest range each way.
pub const MAX_RANGE: i64 = 15;

/// Objects of a map that can run alongside play.
pub const MAX_PARALLEL: usize = 4;

/// Speed of an object that names none.
pub const DEFAULT_SPEED: i64 = 2;

/// Frequency of an object that names none.
pub const DEFAULT_FREQUENCY: i64 = 3;

/// No route.
pub const NO_ROUTE: usize = 0xFFFF;

/// No self switches.
pub const NO_SELF: i64 = 0xFFFF;

/// Page fields, as bits.
pub mod page_fields {
   /// The sprite.
   pub const SPRITE: i64 = 1;
   /// The script.
   pub const SCRIPT: i64 = 2;
   /// Movement, range, route and settings.
   pub const MOVEMENT: i64 = 4;
   /// The facing.
   pub const FACING: i64 = 8;
   /// The trigger.
   pub const TRIGGER: i64 = 16;
   /// Speed and frequency.
   pub const MOTION: i64 = 32;
   /// The movement options.
   pub const OPTIONS: i64 = 64;
   /// The object is absent.
   pub const HIDDEN: i64 = 128;
}

/// Page condition: the variable must equal the value.
const VARIABLE_EQUAL: i64 = 1;

const TWO_CHOICES_FLAG: i64 = 1;
const WATCHES_RUNNER: i64 = 0x40;
const KEEPS_FACING: i64 = 0x80;
const TURNS_CLOCKWISE: i64 = 1;
const DELAYS_SHIFT: usize = 4;

/// Bits of a direction in a choice table or circuit.
const LEG_SHIFT: usize = 2;

/// Directions of a circuit, or of a full choice table.
const LEGS: usize = 4;

/// Directions of a two-way choice table.
const TWO_CHOICES: usize = 2;

const MIRROR_CLASS_SHIFT: usize = 2;

/// Highest number of a vehicle class a mirror can keep to.
const MAX_MIRROR_CLASS: usize = 6;

const MAX_PAGES: usize = 0xFFFF;
const MAX_OBJECT_PAGES: usize = 254;
const MAX_ROUTES: usize = 0xFFFE;

/// Position of y in a range box, and of the frequency in a motion byte.
const HIGH_HALF_SHIFT: i64 = 4;

/// One cell each way.
const DEFAULT_RANGE: i64 = 1 | 1 << HIGH_HALF_SHIFT;

/// The level of an object on every level.
const EVERY_LEVEL: i64 = 15;

/// The level that matches any other.
const ANY_LEVEL: i64 = 0;

/// Most self switches of a world.
const MAX_SELF_BITS: i64 = 0xFFFE;

const OBJECT_KEYS: &[&str] = &[
   "name",
   "at",
   "elevation",
   "sprite",
   "facing",
   "movement",
   "range",
   "route",
   "speed",
   "frequency",
   "options",
   "script",
   "trigger",
   "flag",
   "self_switches",
   "spotter",
   "pages",
   "kind",
   "movement_args",
];
const PAGE_KEYS: &[&str] = &[
   "when",
   "sprite",
   "facing",
   "movement",
   "range",
   "route",
   "speed",
   "frequency",
   "options",
   "script",
   "trigger",
   "hidden",
   "movement_args",
];
const SPOTTER_KEYS: &[&str] = &["sight", "until", "pair"];
const WHEN_KEYS: &[&str] = &["flag", "var", "value", "equal", "self"];
const ROUTE_KEYS: &[&str] = &["steps", "repeat", "skip"];

/// How an object moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
   /// The movement's number.
   pub movement: usize,
   /// The range box: x | y << 4.
   pub range: i64,
   /// Its route in the map's list, or [`NO_ROUTE`].
   pub route: usize,
   /// The movement's setting.
   pub argument: i64,
   /// The movement's switches.
   pub flags: i64,
}

impl Default for Motion {
   fn default() -> Self {
      Self {
         movement: 0,
         range: DEFAULT_RANGE,
         route: NO_ROUTE,
         argument: 0,
         flags: 0,
      }
   }
}

/// A compiled object.
#[derive(Clone, Debug)]
pub struct MapObject {
   /// Its name.
   pub name: String,
   /// Its sprite, as "sprite:NAME".
   pub sprite: String,
   /// The sprite's asset key.
   pub sprite_key: u32,
   /// Its cell.
   pub at: Cell,
   /// Its level.
   pub elevation: i64,
   /// The script its trigger starts.
   pub script: i64,
   /// The flag that hides it.
   pub flag: i64,
   /// The flag that ends its sight.
   pub until: i64,
   /// How far it sees.
   pub sight: i64,
   /// Whether it fills two places of a group of spotters.
   pub pair: bool,
   /// Its kind's number + 1, or 0.
   pub kind: usize,
   /// Its first page in the map's list.
   pub first_page: usize,
   /// How many pages it has.
   pub page_count: usize,
   /// Its first self switch, or [`NO_SELF`].
   pub self_base: i64,
   /// The direction it faces.
   pub facing: usize,
   /// How it moves.
   pub motion: Motion,
   /// The trigger's number.
   pub trigger: usize,
   /// Speed | frequency << 4.
   pub pace: i64,
   /// The movement options.
   pub options: i64,
}

/// A compiled event page.
#[derive(Clone, Debug, Default)]
pub struct ObjectPage {
   /// The fields it replaces, as [`page_fields`] bits.
   pub fields: i64,
   /// The flag that must be set.
   pub flag: i64,
   /// The variable that must reach the value.
   pub variable: i64,
   /// That value.
   pub value: i64,
   /// 1 when the variable must equal the value.
   pub condition: i64,
   /// The self switches that must be on.
   pub self_mask: i64,
   /// The sprite's asset key.
   pub sprite_key: u32,
   /// The script.
   pub script: i64,
   /// How it moves.
   pub motion: Motion,
   /// The direction it faces.
   pub facing: usize,
   /// The trigger.
   pub trigger: usize,
   /// Speed | frequency << 4.
   pub pace: i64,
   /// The movement options.
   pub options: i64,
}

/// The compiled objects of a map.
#[derive(Clone, Debug, Default)]
pub struct MapObjects {
   /// The objects, in the manifest's order.
   pub objects: Vec<MapObject>,
   /// Their pages.
   pub pages: Vec<ObjectPage>,
   /// Their routes, each once.
   pub routes: Vec<Vec<u8>>,
}

/// An object as the manifest gives it, with its checked name and cell.
struct Given<'a> {
   source: &'a Json,
   name: &'a str,
   at: Cell,
   place: String,
}

/// A map's objects before their names are looked up.
#[derive(Default)]
pub struct ParsedObjects<'a> {
   given: Vec<Given<'a>>,
   /// Whether objects may share a cell.
   stacked: bool,
}

impl ParsedObjects<'_> {
   /// The objects' names.
   pub fn names(&self) -> Vec<String> {
      self.given.iter().map(|object| object.name.to_string()).collect()
   }
}

/// Reads a map's objects.
pub fn parse_objects<'a>(name: &str, map: &'a Json) -> Outcome<ParsedObjects<'a>> {
   let at = format!("map {}", repr_text(name));
   let listed = match map.get("objects") {
      None => &[][..],
      Some(Json::Array(listed)) => listed,
      Some(_) => refuse!("{at}: objects must be a list"),
   };
   let is_viewed = map.given("object_view").is_some();
   let stacked = match map.get("stacked_objects") {
      None => false,
      Some(Json::Bool(stacked)) => *stacked,
      Some(_) => refuse!("{at}: stacked_objects must be true or false"),
   };
   let (most, hint) = if is_viewed {
      (MAX_VIEW_OBJECTS, "")
   } else {
      (MAX_OBJECTS, " (sprite slots 1-15; an object_view allows 64)")
   };

   if listed.len() > most {
      refuse!("{at}: {} objects; at most {most}{hint}", listed.len());
   }

   let mut given: Vec<Given> = Vec::new();

   for (i, source) in listed.iter().enumerate() {
      let place = format!("{at} object {i}");
      check_keys(Some(source), OBJECT_KEYS, &place)?;
      let Some(name) = source.text("name").filter(|name| is_plain_identifier(name)) else {
         refuse!("{place}: needs a name that is an identifier");
      };

      if given.iter().any(|other| other.name == name) {
         refuse!("{place}: another object is named {}", repr_text(name));
      }

      let place = format!("{at} object {}", repr_text(name));
      given.push(Given {
         source,
         name,
         at: read_at(source, &place)?,
         place,
      });
   }

   Ok(ParsedObjects { given, stacked })
}

/// Whether a text is an identifier of letters, digits and "_".
pub fn is_plain_identifier(text: &str) -> bool {
   !text.starts_with(|c: char| c.is_ascii_digit())
      && !text.is_empty()
      && text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// The world's names objects use.
pub struct ObjectNames<'a> {
   /// Scripts, flags and variables.
   pub scripts: &'a ScriptNames,
   /// The object kinds.
   pub kinds: &'a [String],
   /// The vehicle classes.
   pub vehicles: &'a [String],
}

/// Compiles every map's objects, with the number of self switches they use.
pub fn compile(
   parsed: &IndexMap<String, ParsedObjects>,
   names: &ObjectNames,
   grounds: &IndexMap<String, EventGround>,
) -> Outcome<(IndexMap<String, MapObjects>, i64)> {
   let mut self_bits = 0;
   let mut out = IndexMap::new();

   for (name, objects) in parsed {
      let compiler = ObjectCompiler {
         map: name,
         names,
         ground: &grounds[name],
         stacked: objects.stacked,
         out: MapObjects::default(),
         route_index: HashMap::new(),
         cells: Vec::new(),
         parallel: 0,
         self_bits: &mut self_bits,
      };
      out.insert(name.clone(), compiler.map(&objects.given)?);
   }

   Ok((out, self_bits))
}

struct ObjectCompiler<'a> {
   map: &'a str,
   names: &'a ObjectNames<'a>,
   ground: &'a EventGround,
   stacked: bool,
   out: MapObjects,
   route_index: HashMap<Vec<u8>, usize>,
   cells: Vec<(Cell, i64, &'a str)>,
   parallel: usize,
   self_bits: &'a mut i64,
}

impl<'a> ObjectCompiler<'a> {
   fn map(mut self, given: &'a [Given]) -> Outcome<MapObjects> {
      let chunks: HashSet<Cell> = self.ground.chunks.iter().copied().collect();

      for object in given {
         let object = self.object(object, &chunks)?;
         self.out.objects.push(object);
      }

      Ok(self.out)
   }

   fn object(&mut self, given: &'a Given, chunks: &HashSet<Cell>) -> Outcome<MapObject> {
      let Given {
         source,
         name,
         at,
         place,
      } = given;
      let scripts = self.names.scripts;
      let elevation = self.stand(given, chunks)?;
      let sprite_key = sprite(source.get("sprite"), place)?;
      let facing = match source.get("facing") {
         Some(facing) => read_facing(facing, &format!("{place} facing"))?,
         None => 0,
      };
      let motion = self.motion(source, place, None)?;
      let pace = read_pace(source, place)?;
      let options = read_options(source.get("options"), place)?;
      let trigger = match source.get("trigger") {
         Some(trigger) => read_trigger(trigger, &format!("{place} trigger"))?,
         None => 0,
      };
      let script = match source.get("script") {
         Some(script) => scripts.script(Some(script), &format!("{place} script"))?,
         None => NO_CONDITION,
      };
      check_runs(trigger, script, place)?;
      let flag = match source.get("flag") {
         Some(flag) => scripts.flag(Some(flag), &format!("{place} flag"))?,
         None => NO_CONDITION,
      };
      let kind = self.kind(source, place)?;
      let (sight, until, pair) = self.spotter(source, script, place)?;
      let Some(asks_self) = source.get("self_switches").map_or(Some(false), Json::as_bool) else {
         refuse!("{place}: self_switches must be true or false");
      };
      let first_page = self.out.pages.len();
      let pages_use_self = self.pages(source, motion, (trigger, script), place)?;
      let uses_self = asks_self || self.uses_self(source) || pages_use_self;
      self.count_parallel(trigger, first_page, place)?;
      let self_base = if uses_self {
         self.take_self_switches()?
      } else {
         NO_SELF
      };
      Ok(MapObject {
         name: name.to_string(),
         sprite: source.text("sprite").unwrap_or_default().to_string(),
         sprite_key,
         at: *at,
         elevation,
         script,
         flag,
         until,
         sight,
         pair,
         kind,
         first_page,
         page_count: self.out.pages.len() - first_page,
         self_base,
         facing,
         motion,
         trigger,
         pace,
         options,
      })
   }

   /// Checks where an object stands, and gives its level.
   fn stand(&mut self, given: &'a Given, chunks: &HashSet<Cell>) -> Outcome<i64> {
      let Given {
         source,
         name,
         at,
         place,
      } = given;
      let Cell { x, y } = at;
      let is_painted = self.ground.takes(*at);

      if !is_painted && !chunks.contains(&map_cells::chunk_of(*at)) {
         refuse!("{place}: cell {x},{y} is outside the map's chunks");
      }

      if !is_painted {
         refuse!("{place}: cell {x},{y} is not painted");
      }

      let elevation = match source.get("elevation") {
         Some(level) => integer(Some(level), 0, MAX_ELEVATION, &format!("{place} elevation"))?,
         None => ANY_LEVEL,
      };
      let meets_all = |level: i64| [ANY_LEVEL, EVERY_LEVEL].contains(&level);
      let blocker = self.cells.iter().find(|(cell, level, _)| {
         cell == at && (meets_all(*level) || meets_all(elevation) || *level == elevation)
      });

      if let Some((_, _, other)) = blocker.filter(|_| !self.stacked) {
         let other = repr_text(other);
         refuse!("{place}: object {other} stands on {x},{y} on a level that meets this one");
      }

      self.cells.push((*at, elevation, name));
      Ok(elevation)
   }

   fn kind(&self, source: &Json, place: &str) -> Outcome<usize> {
      let kinds = self.names.kinds;
      let Some(named) = source.get("kind") else {
         return Ok(0);
      };
      let found = named
         .as_text()
         .and_then(|name| kinds.iter().position(|kind| kind == name));

      match found {
         Some(found) => Ok(found + 1),
         None => {
            let known = match kinds {
               [] => "none declared".to_string(),
               kinds => kinds.join(", "),
            };
            refuse!(
               "{place}: kind must be one of the world's object_kinds ({known}), got {}",
               shown(Some(named))
            )
         }
      }
   }

   /// Sight, the flag that ends it, and whether the spotter is a pair.
   fn spotter(&self, source: &Json, script: i64, place: &str) -> Outcome<(i64, i64, bool)> {
      let Some(spotter) = source.get("spotter") else {
         return Ok((0, NO_CONDITION, false));
      };
      let at = format!("{place} spotter");
      check_keys(Some(spotter), SPOTTER_KEYS, &at)?;
      let sight = integer(spotter.get("sight"), 1, MAX_SIGHT, &format!("{at} sight"))?;

      if !spotter.has("until") {
         refuse!(
            "{place}: a spotter needs its until flag (its sight stays on until the flag is set, so without one it \
             would spot the player again and again)"
         );
      }

      let until = self
         .names
         .scripts
         .flag(spotter.get("until"), &format!("{at} until"))?;
      let Some(pair) = spotter.get("pair").map_or(Some(false), Json::as_bool) else {
         refuse!("{place}: spotter pair must be true or false");
      };

      if script == NO_CONDITION {
         refuse!("{place}: a spotter needs a script (it runs when the spotter sees the player)");
      }

      Ok((sight, until, pair))
   }

   fn uses_self(&self, source: &Json) -> bool {
      let script = source.text("script");
      script.is_some_and(|script| self.names.scripts.uses_self.contains(script))
   }

   /// How an object or page moves; a page starts from its object's movement.
   fn motion(&mut self, source: &Json, place: &str, base: Option<Motion>) -> Outcome<Motion> {
      let base = base.unwrap_or_default();
      let has_route = source.has("route");
      let movement = match source.get("movement") {
         Some(movement) => read_movement(movement, &format!("{place} movement"))?,
         // A page that only gives a route follows it.
         None if has_route && source.has("when") => CUSTOM,
         None => base.movement,
      };
      let range = match source.get("range") {
         Some(range) => read_range(range, place)?,
         None => base.range,
      };
      let route = match source.get("route") {
         Some(_) if movement != CUSTOM => refuse!("{place}: a route needs movement 'custom'"),
         Some(route) => {
            let code = self.route(route, place)?;
            self.add_route(code)?
         }
         None if movement == CUSTOM && base.route == NO_ROUTE => {
            refuse!("{place}: movement 'custom' needs a route")
         }
         None if movement == CUSTOM => base.route,
         None => NO_ROUTE,
      };
      let names_movement = source.has("movement") || has_route && source.has("when");
      let (argument, flags) = if names_movement || source.has("movement_args") {
         self.settings(movement, source.given("movement_args"), place)?
      } else {
         (base.argument, base.flags)
      };
      Ok(Motion {
         movement,
         range,
         route,
         argument,
         flags,
      })
   }

   fn route(&self, route: &Json, place: &str) -> Outcome<Vec<u8>> {
      let at = format!("{place} route");
      check_keys(Some(route), ROUTE_KEYS, &at)?;
      let Some(steps) = route.list("steps").filter(|steps| !steps.is_empty()) else {
         refuse!("{at}: steps must be a non-empty list");
      };
      let switch = |key: &str, missing: bool| match route.get(key) {
         None => Ok(missing),
         Some(Json::Bool(on)) => Ok(*on),
         Some(_) => Err(StudioError::new(format!("{at}: {key} must be true or false"))),
      };
      let (repeats, skips) = (switch("repeat", true)?, switch("skip", false)?);
      let names = RouteNames {
         flag: &|flag| self.names.scripts.flag(Some(&Json::from(flag)), &at),
         sprite: &|name| sprite(Some(&Json::from(name)), &at),
         step: None,
      };
      let words: Outcome<Vec<Vec<&str>>> = steps.iter().map(route_compiler::words_of).collect();
      let compiled = words
         .map_err(RouteError::Rule)
         .and_then(|words| route_compiler::compile(&words, repeats, skips, &names));
      compiled.map_err(|e| match e {
         RouteError::Rule(e) => StudioError::new(format!("{at}: {e}")),
         RouteError::Name(e) => e,
      })
   }

   fn add_route(&mut self, code: Vec<u8>) -> Outcome<usize> {
      if let Some(&known) = self.route_index.get(&code) {
         return Ok(known);
      }

      let index = self.out.routes.len();

      if index >= MAX_ROUTES {
         refuse!("more than {MAX_ROUTES} move routes in one map");
      }

      self.out.routes.push(code.clone());
      self.route_index.insert(code, index);
      Ok(index)
   }

   /// A movement's settings, as its argument and its switches.
   fn settings(&self, movement: usize, given: Option<&Json>, place: &str) -> Outcome<(i64, i64)> {
      let name = MOVEMENTS[movement];
      let allowed = settings_of(name);
      let none = Json::object([]);
      let given = given.unwrap_or(&none);
      let Some(entries) = given.as_object() else {
         refuse!("{place}: movement_args must be an object");
      };

      if !entries.is_empty() && allowed.is_none() {
         refuse!("{place}: movement {} takes no movement_args", repr_text(name));
      }

      let at = format!("{place} movement_args");
      let allowed = allowed.unwrap_or_default();
      let mut unknown: Vec<&str> = entries.keys().map(String::as_str).collect();
      unknown.retain(|key| !allowed.contains(key));
      unknown.sort_unstable();

      if !unknown.is_empty() {
         let known = match allowed {
            [] => "nothing".to_string(),
            known => known.join(", "),
         };
         refuse!("{at}: {name} takes {known}, not {}", unknown.join(", "));
      }

      let switches = [
         ("watch_runner", WATCHES_RUNNER),
         ("clockwise", TURNS_CLOCKWISE),
         ("keep_facing", KEEPS_FACING),
      ];
      let mut flags = 0;

      for (key, bit) in switches {
         match given.get(key) {
            None | Some(Json::Bool(false)) => {}
            Some(Json::Bool(true)) => flags |= bit,
            Some(_) => refuse!("{at}: {key} must be true or false"),
         }
      }

      let argument = match name {
         "turn" | "roam" => {
            let choices = match given.get("choices") {
               None => Some((0..DIRECTIONS.len()).collect()),
               Some(choices) => directions(choices),
            };
            let is_whole = |choices: &Vec<usize>| [TWO_CHOICES, LEGS].contains(&choices.len());
            let Some(choices) = choices.filter(is_whole) else {
               refuse!(
                  "{at}: choices lists 2 or 4 directions ({})",
                  DIRECTIONS.join(", ")
               );
            };
            let Some(delays) = given.get("delays").map_or(Some(0), |d| word(Some(d), &DELAYS)) else {
               refuse!("{at}: delays must be one of {}", DELAYS.join(", "));
            };
            flags |= (delays << DELAYS_SHIFT) as i64;

            if choices.len() == TWO_CHOICES {
               flags |= TWO_CHOICES_FLAG;
            }

            packed(&choices)
         }
         "circuit" => {
            let legs = given.get("legs").and_then(directions);
            let Some(legs) = legs.filter(|legs| legs.len() == LEGS) else {
               refuse!("{at}: a circuit needs legs: four directions");
            };
            packed(&legs)
         }
         "mirror" => self.mirror(given, &at)?,
         "in_place" => {
            let walk = Json::from(PACES[1]);
            let Some(pace) = word(given.get("pace").or(Some(&walk)), &PACES) else {
               refuse!("{at}: pace must be one of {}", PACES.join(", "));
            };
            pace as i64
         }
         _ => 0,
      };
      Ok((argument, flags))
   }

   fn mirror(&self, given: &Json, at: &str) -> Outcome<i64> {
      let up = Json::from(DIRECTIONS[1]);
      let Some(facing) = word(given.get("facing").or(Some(&up)), &DIRECTIONS) else {
         refuse!("{at}: facing must be one of {}", DIRECTIONS.join(", "));
      };
      let vehicles = self.names.vehicles;
      let class = match given.get("keep_to") {
         None => return Ok(facing as i64),
         Some(named) => named
            .as_text()
            .and_then(|name| vehicles.iter().position(|known| known == name)),
      };

      match class.filter(|&class| class <= MAX_MIRROR_CLASS) {
         Some(class) => Ok((facing | (class + 1) << MIRROR_CLASS_SHIFT) as i64),
         None => refuse!(
            "{at}: keep_to must name one of the world's first {} vehicle classes ({})",
            MAX_MIRROR_CLASS + 1,
            vehicles.join(", ")
         ),
      }
   }
}

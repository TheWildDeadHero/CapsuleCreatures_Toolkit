//! The world's own rules: movement modes, behaviors, levels, darkness, map kinds, flight points and the draw order.

use std::collections::{HashMap, HashSet};

use crate::compilers::event_compiler::{DIRECTIONS, is_identifier, word};
use crate::compilers::manifests::{check_keys, integer, integer_or, shown, strip};
use crate::compilers::map_compiler::{MAX_MAP_KINDS, name_list};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;
use crate::worlds::format::{MAX_BEHAVIORS, MAX_DARKNESS, MAX_MAP_TAGS, MAX_PRIORITY};

mod elevations;
mod vehicles;

pub use elevations::{Elevation, default_elevations, read_elevations};
pub use vehicles::{VehicleClass, read_vehicles, vehicle_names};

/// Movement modes of a world.
pub const MAX_VEHICLE_CLASSES: usize = 8;

/// The class of a world that names none, and class 0's usual name.
pub const ON_FOOT: &str = "foot";

/// Speeds of a movement mode, in pixels per frame.
pub const VEHICLE_SPEEDS: [i64; 4] = [1, 2, 4, 8];

/// Walking speed of a mode that gives none.
pub const DEFAULT_WALK: i64 = 1;

/// Running speed of a mode that gives none.
pub const DEFAULT_RUN: i64 = 2;

/// Animations of a set: one per direction.
pub const ANIMATION_SET: i64 = 4;

/// Highest first animation of a mode.
pub const MAX_FIRST_ANIMATION: i64 = 255;

/// Longest turn in place, in frames.
pub const MAX_TURN_FRAMES: i64 = 255;

/// What a behavior does to the walker, in the engine's order.
pub const BEHAVIOR_KINDS: [&str; 5] = ["none", "slide", "ledge", "push", "counter"];

/// Levels of a world.
pub const ELEVATIONS: usize = 16;

/// Sprite priority of a level that gives none.
pub const DEFAULT_PRIORITY: i64 = 2;

/// Words of a level that meets every level, or only itself.
pub const MEETS_WORDS: [&str; 2] = ["all", "same"];

/// What arriving on a level does to the walker's own.
pub const ON_ARRIVE: [&str; 2] = ["take", "keep"];

/// Object kinds of a world.
pub const MAX_OBJECT_KINDS: usize = 254;

/// Flight points of a world.
pub const MAX_FLIGHT_POINTS: usize = 32;

/// Letters of a flight point's label.
pub const MAX_FLIGHT_LABEL: usize = 16;

/// Lowest coordinate of a place.
pub const MIN_COORDINATE: i64 = i16::MIN as i64;

/// Highest coordinate of a place.
pub const MAX_COORDINATE: i64 = i16::MAX as i64;

/// How deep map groups nest.
pub const MAX_GROUP_DEPTH: usize = 8;

/// The side of a fade rule that matches every map kind.
pub const ANY_KIND: usize = 0xFF;

/// Colors of a fade.
pub const FADE_COLORS: [&str; 2] = ["black", "white"];

/// Most fade rules a world has.
pub const MAX_FADE_RULES: usize = 255;

/// Widest lit box of a darkness level: half its side, in pixels.
pub const MAX_LIT_HALF: i64 = 255;

/// Darkest brightness of a darkness level.
pub const MAX_BRIGHTNESS: i64 = 16;

const MAX_BYTE: i64 = 255;

/// Rows of pixels a draw order can tell apart.
pub const MAX_DRAW_WRAP: i64 = 256;

const VEHICLE_KEYS: &[&str] = &[
   "name",
   "speeds",
   "can_run",
   "first_animation",
   "passable",
   "dismount",
   "turn_frames",
   "bumps",
   "keeps_moving",
];
const SPEED_KEYS: &[&str] = &["walk", "run"];
const BEHAVIOR_KEYS: &[&str] = &[
   "name", "solid", "passable", "slide", "ledge", "push", "walls", "counter",
];
const ELEVATION_KEYS: &[&str] = &["name", "meets", "on_arrive", "priority"];
const DARKNESS_KEYS: &[&str] = &["lit", "brightness"];
const FLIGHT_KEYS: &[&str] = &["name", "label", "map", "x", "y", "facing"];
const GROUP_KEYS: &[&str] = &["name", "maps", "groups"];
const START_KEYS: &[&str] = &["map", "x", "y", "facing"];
const DRAW_ORDER_KEYS: &[&str] = &[
   "elevation_base",
   "bias",
   "row_pixels",
   "rows",
   "row_step",
   "add",
   "wrap",
];

/// Fade rule keys, sorted as the message lists them.
const FADE_RULE_KEYS: [&str; 4] = ["from", "in", "out", "to"];

/// A behavior as the engine loads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behavior {
   /// Its name.
   pub name: String,
   /// The movement modes that may enter, as bits.
   pub passable: i64,
   /// What it does to the walker.
   pub kind: usize,
   /// The direction it does it in.
   pub direction: usize,
   /// Its closed sides, as bits.
   pub walls: i64,
}

/// How dark a level of darkness is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Darkness {
   /// Half the size of the lit box, in pixels.
   pub lit: i64,
   /// How dark the rest goes.
   pub brightness: i64,
}

/// The darkness levels of a world that gives none.
pub const DEFAULT_DARKNESS: [Darkness; 4] = [
   Darkness {
      lit: 72,
      brightness: 6,
   },
   Darkness {
      lit: 56,
      brightness: 10,
   },
   Darkness {
      lit: 40,
      brightness: 13,
   },
   Darkness {
      lit: 24,
      brightness: 16,
   },
];

/// The colors of warps between two kinds of maps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FadeRule {
   /// The kind of the map left: its number + 1, or [`ANY_KIND`].
   pub from: usize,
   /// The kind of the map entered.
   pub to: usize,
   /// Whether the screen fades out to white.
   pub white_out: bool,
   /// Whether it fades in from white.
   pub white_in: bool,
   /// "KIND -> KIND".
   pub text: String,
}

/// A place players fly to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlightPoint {
   /// Its name.
   pub name: String,
   /// What the menu shows.
   pub label: String,
   /// Its map.
   pub map: String,
   /// Its column.
   pub x: i64,
   /// Its row.
   pub y: i64,
   /// The direction the walker faces there.
   pub facing: usize,
}

/// Where the game starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartPlace {
   /// The map's number.
   pub map: usize,
   /// The column.
   pub x: i64,
   /// The row.
   pub y: i64,
   /// The direction faced.
   pub facing: usize,
}

/// How a sprite's place on screen and its level become its sub-priority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawOrder {
   /// A value per level.
   pub base: Vec<i64>,
   /// Added to the sprite's lower edge.
   pub bias: i64,
   /// The pixels of the edge that count, as bits.
   pub mask: i64,
   /// Pixels per row, as a shift.
   pub row_shift: u32,
   /// Rows.
   pub rows: i64,
   /// What a row counts.
   pub row_step: i64,
   /// Added to the result.
   pub add: i64,
}

/// A value as Python's str() shows it.
pub fn plain_text(value: &Json) -> String {
   match value {
      Json::Text(text) => text.clone(),
      other => repr(other),
   }
}

/// Whether Python counts a value as true.
pub fn is_truthy(value: Option<&Json>) -> bool {
   match value {
      None | Some(Json::Null | Json::Bool(false) | Json::Integer(0)) => false,
      Some(Json::Decimal(number)) => *number != 0.0,
      Some(Json::Text(text)) => !text.is_empty(),
      Some(Json::Array(values)) => !values.is_empty(),
      Some(Json::Object(entries)) => !entries.is_empty(),
      Some(_) => true,
   }
}

fn directions() -> String {
   DIRECTIONS.join(", ")
}

fn read_facing(from: &Json, at: &str) -> Outcome<usize> {
   let down = Json::from(DIRECTIONS[0]);

   match word(from.get("facing").or(Some(&down)), &DIRECTIONS) {
      Some(facing) => Ok(facing),
      None => refuse!("{at}: facing must be one of {}", directions()),
   }
}

/// A number Python compares equal to a whole one: 2 and 2.0.
fn whole(value: &Json) -> Option<i64> {
   match value {
      Json::Decimal(number) if number.fract() == 0.0 => Some(*number as i64),
      other => other.as_integer(),
   }
}

/// Reads the world's behaviors, with what each movement mode may enter.
pub fn read_behaviors(world: &Json, vehicles: &[VehicleClass]) -> Outcome<Vec<Behavior>> {
   let missing = Json::array([Json::object([("name", "normal".into())])]);
   let raw = world.get("behaviors").unwrap_or(&missing);
   let is_sound = |listed: &&Vec<Json>| (1..=MAX_BEHAVIORS).contains(&listed.len());
   let Some(listed) = raw.as_array().filter(is_sound) else {
      refuse!("world: behaviors needs 1-256 entries");
   };
   let classes: Vec<&str> = vehicles.iter().map(|class| class.name.as_str()).collect();
   let mut seen = HashSet::new();
   let mut out = Vec::new();

   for (i, given) in listed.iter().enumerate() {
      let at = format!("world behavior {i}");
      check_keys(Some(given), BEHAVIOR_KEYS, &at)?;
      let Some(name) = given
         .text("name")
         .filter(|name| !name.is_empty() && !seen.contains(name))
      else {
         refuse!("{at}: needs a unique name");
      };

      if i == 0 && name != "normal" {
         refuse!("world: behavior 0 must be \"normal\" (cells without a behavior use it)");
      }

      seen.insert(name);
      out.push(read_behavior(given, name, &classes, &at)?);
   }

   // A mode with its own list enters only those behaviors, and only where they let it.
   for (i, class) in vehicles.iter().enumerate() {
      let Some(passable) = &class.passable else {
         continue;
      };

      if let Some(unknown) = passable.iter().find(|name| !seen.contains(name.as_str())) {
         refuse!(
            "world vehicle class {i} ({}): passable: unknown behavior {}",
            class.name,
            repr_text(unknown)
         );
      }

      for behavior in out
         .iter_mut()
         .filter(|behavior| !passable.contains(&behavior.name))
      {
         behavior.passable &= !(1 << i);
      }
   }

   Ok(out)
}

fn read_behavior(given: &Json, name: &str, classes: &[&str], at: &str) -> Outcome<Behavior> {
   let moves = &BEHAVIOR_KINDS[1..];
   let used: Vec<&str> = moves
      .iter()
      .copied()
      .filter(|key| is_truthy(given.get(key)))
      .collect();

   if used.len() > 1 {
      refuse!("{at}: slide, ledge, push and counter exclude each other");
   }

   let named = |listed: &Json, words: &[&str]| -> Option<Vec<usize>> {
      listed
         .as_array()?
         .iter()
         .map(|entry| word(Some(entry), words))
         .collect()
   };
   let passable = match given.get("passable") {
      None => Some((0..classes.len()).collect()),
      Some(listed) => named(listed, classes),
   };
   let Some(passable) = passable else {
      refuse!("{at}: passable lists vehicle classes ({})", classes.join(", "));
   };
   let entered = if is_truthy(given.get("solid")) {
      0
   } else {
      // A class listed twice counts twice, as in the engine's compiler.
      passable.iter().map(|class| 1 << class).sum()
   };
   let (mut kind, mut direction) = (0, 0);

   if let Some(key) = used.first() {
      kind = BEHAVIOR_KINDS.iter().position(|known| known == key).unwrap_or(0);

      if ["ledge", "push"].contains(key) {
         direction = match word(given.get(key), &DIRECTIONS) {
            Some(direction) => direction,
            None => refuse!("{at}: {key} needs a direction ({})", directions()),
         };
      }
   }

   let walls = given
      .get("walls")
      .map_or(Some(Vec::new()), |walls| named(walls, &DIRECTIONS));
   let is_once = |walls: &Vec<usize>| walls.iter().collect::<HashSet<_>>().len() == walls.len();
   let Some(walls) = walls.filter(is_once) else {
      refuse!("{at}: walls lists directions ({}), each once", directions());
   };
   Ok(Behavior {
      name: name.to_string(),
      passable: entered,
      kind,
      direction,
      walls: walls.iter().map(|side| 1 << side).sum(),
   })
}

/// Reads the world's darkness levels.
pub fn read_darkness(world: &Json) -> Outcome<Vec<Darkness>> {
   let Some(raw) = world.get("darkness_levels") else {
      return Ok(DEFAULT_DARKNESS.to_vec());
   };
   let Some(levels) = raw.as_array().filter(|levels| levels.len() <= MAX_DARKNESS) else {
      refuse!("world: darkness_levels must be a list of at most {MAX_DARKNESS} levels");
   };
   let read = |(i, level): (usize, &Json)| {
      let at = format!("world darkness level {}", i + 1);
      let level = &strip(level);
      check_keys(Some(level), DARKNESS_KEYS, &at)?;
      Ok(Darkness {
         lit: integer(level.get("lit"), 0, MAX_LIT_HALF, &format!("{at} lit"))?,
         brightness: integer(
            level.get("brightness"),
            0,
            MAX_BRIGHTNESS,
            &format!("{at} brightness"),
         )?,
      })
   };
   levels.iter().enumerate().map(read).collect()
}

/// The world's kinds of objects.
pub fn object_kinds(world: &Json) -> Outcome<Vec<String>> {
   name_list(world, "object_kinds", MAX_OBJECT_KINDS)
}

/// Reads the world's fade rules.
pub fn fade_rules_of(world: &Json) -> Outcome<Vec<FadeRule>> {
   let kinds = name_list(world, "map_kinds", MAX_MAP_KINDS)?;
   let none = Json::Array(Vec::new());
   let is_sound = |rules: &&Vec<Json>| rules.len() <= MAX_FADE_RULES;
   let Some(rules) = world
      .get("fade_rules")
      .unwrap_or(&none)
      .as_array()
      .filter(is_sound)
   else {
      refuse!("world: fade_rules must be a list of at most {MAX_FADE_RULES} rules");
   };
   let mut out = Vec::new();

   for (i, rule) in rules.iter().enumerate() {
      let at = format!("world fade rule {i}");

      if check_keys(Some(rule), &FADE_RULE_KEYS, &at).is_err() {
         refuse!("{at}: an object with {}", FADE_RULE_KEYS.join(", "));
      }

      let side = |key: &str| -> Outcome<usize> {
         let Some(name) = rule.given(key) else {
            return Ok(ANY_KIND);
         };

         match kinds.iter().position(|kind| name.as_text() == Some(kind)) {
            Some(found) => Ok(found + 1),
            None => refuse!(
               "{at}: {key} {} is not one of the world's map_kinds",
               shown(Some(name))
            ),
         }
      };
      let (from, to) = (side("from")?, side("to")?);
      let black = Json::from(FADE_COLORS[0]);
      let is_white = |key: &str| -> Outcome<bool> {
         match word(rule.get(key).or(Some(&black)), &FADE_COLORS) {
            Some(color) => Ok(color == 1),
            None => refuse!("{at}: {key} must be one of {}", FADE_COLORS.join(", ")),
         }
      };
      let name = |key: &str| rule.get(key).map_or("any".to_string(), plain_text);
      out.push(FadeRule {
         from,
         to,
         white_out: is_white("out")?,
         white_in: is_white("in")?,
         text: format!("{} -> {}", name("from"), name("to")),
      });
   }

   Ok(out)
}

/// Reads the world's flight points.
pub fn read_flight_points(world: &Json, map_names: &[String]) -> Outcome<Vec<FlightPoint>> {
   let none = Json::Array(Vec::new());
   let is_sound = |points: &&Vec<Json>| points.len() <= MAX_FLIGHT_POINTS;
   let Some(points) = world
      .get("flight_points")
      .unwrap_or(&none)
      .as_array()
      .filter(is_sound)
   else {
      refuse!("world: flight_points must be a list of at most {MAX_FLIGHT_POINTS}");
   };
   let mut out: Vec<FlightPoint> = Vec::new();

   for (i, point) in points.iter().enumerate() {
      let at = format!("world flight point {i}");
      check_keys(Some(point), FLIGHT_KEYS, &at)?;
      let is_new = |name: &&str| is_identifier(name) && out.iter().all(|other| other.name != **name);
      let Some(name) = point.text("name").filter(is_new) else {
         refuse!("{at}: needs a name of its own (an identifier)");
      };
      let label = point.get("label").map_or(Some(name), Json::as_text);
      let Some(label) = label.filter(|label| (1..=MAX_FLIGHT_LABEL).contains(&label.chars().count())) else {
         refuse!("{at} ({name}): label: 1 to {MAX_FLIGHT_LABEL} letters");
      };
      let map = point
         .text("map")
         .filter(|map| map_names.iter().any(|known| known == map));
      let Some(map) = map else {
         refuse!("{at} ({name}): unknown map {}", shown(point.get("map")));
      };
      out.push(FlightPoint {
         name: name.to_string(),
         label: label.to_string(),
         map: map.to_string(),
         facing: read_facing(point, &format!("{at} ({name})"))?,
         x: integer(point.get("x"), MIN_COORDINATE, MAX_COORDINATE, &format!("{at} x"))?,
         y: integer(point.get("y"), MIN_COORDINATE, MAX_COORDINATE, &format!("{at} y"))?,
      });
   }

   Ok(out)
}

/// Reads where the game starts.
pub fn read_start(world: &Json, map_names: &[String]) -> Outcome<StartPlace> {
   let start = world.get("start");
   check_keys(start, START_KEYS, "world start")?;
   let start = start.unwrap_or(&Json::Null);
   let named = start.text("map");
   let Some(map) = map_names.iter().position(|map| named == Some(map)) else {
      refuse!("world start: unknown map {}", shown(start.get("map")));
   };
   let facing = read_facing(start, "world start")?;
   Ok(StartPlace {
      map,
      x: integer(start.get("x"), MIN_COORDINATE, MAX_COORDINATE, "world start x")?,
      y: integer(start.get("y"), MIN_COORDINATE, MAX_COORDINATE, "world start y")?,
      facing,
   })
}

/// Checks the tree of map groups: every map is in one group at most.
pub fn check_map_groups(world: &Json, map_names: &[String]) -> Outcome<()> {
   let known = map_names.iter().map(String::as_str).collect();
   let mut seen = HashMap::new();

   match world.get("map_groups") {
      None => Ok(()),
      Some(groups) => check_groups(groups, &known, &mut seen, "world map_groups", 1),
   }
}

fn check_groups<'a>(
   groups: &'a Json,
   known: &HashSet<&str>,
   seen: &mut HashMap<&'a str, &'a str>,
   at: &str,
   depth: usize,
) -> Outcome<()> {
   let Some(groups) = groups.as_array() else {
      refuse!("{at}: groups must be a list");
   };

   if depth > MAX_GROUP_DEPTH {
      refuse!("{at}: map groups nest at most {MAX_GROUP_DEPTH} deep");
   }

   let mut names = HashSet::new();

   for (i, group) in groups.iter().enumerate() {
      let place = format!("{at} {i}");
      check_keys(Some(group), GROUP_KEYS, &place)?;
      let is_name = |name: &&str| !name.trim().is_empty() && !name.contains('/');
      let Some(name) = group.text("name").filter(is_name) else {
         refuse!("{place}: needs a name without '/'");
      };

      if !names.insert(name) {
         refuse!("{place}: two groups named {} side by side", repr_text(name));
      }

      let place = format!("{at} {}", repr_text(name));
      let maps = match group.get("maps") {
         None => &[][..],
         Some(Json::Array(maps)) => maps,
         Some(_) => refuse!("{place}: maps must be a list of map names"),
      };

      for map in maps {
         let Some(text) = map.as_text().filter(|map| known.contains(map)) else {
            refuse!("{place}: unknown map {}", shown(Some(map)));
         };

         if let Some(other) = seen.get(text) {
            refuse!(
               "{place}: map {} is already in group {}",
               repr_text(text),
               repr_text(other)
            );
         }

         seen.insert(text, name);
      }

      if let Some(inner) = group.get("groups") {
         check_groups(inner, known, seen, &format!("{place} group"), depth + 1)?;
      }
   }

   Ok(())
}

/// The draw order's values of a world that gives none: every level's base is 0.
pub const DEFAULT_DRAW_ORDER: [(&str, i64); 6] = [
   ("bias", 8),
   ("row_pixels", 16),
   ("rows", 16),
   ("row_step", 2),
   ("add", 1),
   ("wrap", 256),
];

/// Reads the world's draw order; nothing when it has none.
pub fn read_draw_order(world: &Json) -> Outcome<Option<DrawOrder>> {
   let at = "world draw_order";
   let Some(given) = world.get("draw_order") else {
      return Ok(None);
   };
   check_keys(Some(given), DRAW_ORDER_KEYS, at)?;
   let value = |key: &str, lowest: i64, highest: i64| -> Outcome<i64> {
      let missing = DEFAULT_DRAW_ORDER.iter().find(|(known, _)| *known == key);
      let missing = missing.map_or(0, |(_, value)| *value);
      integer_or(given, key, missing, (lowest, highest), &format!("{at} {key}"))
   };
   let base = match given.get("elevation_base") {
      None => vec![0; ELEVATIONS],
      Some(base) => {
         let Some(base) = base.as_array().filter(|base| base.len() == ELEVATIONS) else {
            refuse!("{at}: elevation_base needs {ELEVATIONS} values (one per elevation)");
         };
         let level = |value| integer(Some(value), 0, MAX_BYTE, &format!("{at} elevation_base"));
         base.iter().map(level).collect::<Outcome<Vec<_>>>()?
      }
   };
   let row_pixels = value("row_pixels", 1, MAX_DRAW_WRAP)?;
   let wrap = value("wrap", 1, MAX_DRAW_WRAP)?;

   if [row_pixels, wrap]
      .iter()
      .any(|size| !(*size as u64).is_power_of_two())
   {
      refuse!("{at}: row_pixels and wrap are powers of two");
   }

   Ok(Some(DrawOrder {
      base,
      bias: value("bias", i8::MIN.into(), i8::MAX.into())?,
      mask: wrap - 1,
      row_shift: row_pixels.trailing_zeros(),
      rows: value("rows", 0, MAX_BYTE)?,
      row_step: value("row_step", 0, MAX_BYTE)?,
      add: value("add", 0, MAX_BYTE)?,
   }))
}

/// The world's map tags.
pub fn map_tags(world: &Json) -> Outcome<Vec<String>> {
   name_list(world, "map_tags", MAX_MAP_TAGS)
}

/// The world's map kinds.
pub fn map_kinds(world: &Json) -> Outcome<Vec<String>> {
   name_list(world, "map_kinds", MAX_MAP_KINDS)
}

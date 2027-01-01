//! The world's settings beside its maps: the clock, plots, spotter groups, cell interactions, door bindings and the
//! override sets' names.

use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use crate::compilers::compiled_map::{NO_METATILE, OverrideCell};
use crate::compilers::event_compiler::{ANY_DIRECTION, DIRECTIONS, MapEvents, word};
use crate::compilers::manifests::{asset_key, check_keys, integer, integer_or, shown};
use crate::compilers::script_names::{NO_CONDITION, ScriptNames};
use crate::compilers::{CompiledMap, object_compiler::MapObjects};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// Hours of a day.
pub const HOURS: i64 = 24;

/// Days of a week.
pub const WEEKDAYS: i64 = 7;

/// Orders a group of spotters comes in.
pub const SPOT_ORDERS: [&str; 2] = ["nearest", "local"];

/// Places in a group of spotters.
pub const MAX_SPOT_POSITIONS: i64 = 3;

/// How seasons pass.
pub const SEASON_MODES: [&str; 2] = ["fixed_days", "calendar_month"];

/// Who keeps the plots.
pub const PLOT_STORAGES: [&str; 2] = ["engine", "game"];

/// The mode of an interaction for every movement mode.
pub const ANY_VEHICLE: usize = 0xFF;

/// The tileset of a door binding for every tileset.
pub const ANY_TILESET: &str = "*";

/// The column of a door binding for every cell that shows a metatile.
pub const ANY_CELL: i64 = -32768;

/// Door bindings of a map.
pub const MAX_DOOR_BINDINGS: usize = 255;

const MAX_INTERACTIONS: usize = 0xFFFF;
const MAX_PERIODS: usize = 8;
const MAX_SEASONS: usize = 12;
const DEFAULT_START_HOUR: i64 = 10;

/// Half an hour, in seconds.
const DEFAULT_COOLDOWN: i64 = 1800;
const DEFAULT_LONGEST_WAIT: i64 = 23;
const DEFAULT_SEASON_DAYS: i64 = 7;
const MAX_SEASON_DAYS: i64 = 0xFFFF;
const MAX_COOLDOWN: i64 = 0xFFFF_FFFF;
const TIME_UNITS: [(char, i64); 4] = [('s', 1), ('m', 60), ('h', 3600), ('d', 86400)];
const MAX_STAGES: i64 = 8;
const MAX_WORD: i64 = 0xFFFF;
const MAX_BYTE: i64 = 0xFF;
const MAX_PLOT_IDS: usize = 0xFFFE;
const MAX_OVERRIDES: usize = 0xFFFF;

const INTERACTION_KEYS: &[&str] = &[
   "behavior",
   "script",
   "facing",
   "vehicle",
   "flag",
   "same_level",
   "after_actions",
];
const SPOTTER_KEYS: &[&str] = &["script", "positions", "order"];
const CLOCK_KEYS: &[&str] = &["periods", "start", "wait", "seasons"];
const DOOR_KEYS: &[&str] = &["tileset", "metatile", "door"];
const PLOT_KEYS: &[&str] = &["storage", "types", "crops", "places"];
const PLOT_TYPE_KEYS: &[&str] = &[
   "id",
   "stages",
   "water",
   "ripe_hours",
   "regrow",
   "replant",
   "sprite",
];
const CROP_KEYS: &[&str] = &["id", "item", "type", "stage_hours", "yield", "sprite"];
const PLACE_KEYS: &[&str] = &["map", "object", "type", "name", "start"];

/// What using a cell of a behavior does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interaction {
   /// The script it runs.
   pub script: i64,
   /// The flag that turns it off.
   pub flag: i64,
   /// The behavior's number.
   pub behavior: usize,
   /// The direction the walker faces.
   pub facing: i64,
   /// The movement mode, or [`ANY_VEHICLE`].
   pub vehicle: usize,
   /// Whether the cell must be on the walker's level.
   pub same_level: bool,
   /// Whether the field actions come first.
   pub after_actions: bool,
}

/// How spotters that see the player together are handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spotters {
   /// The script that runs.
   pub script: i64,
   /// The places of a group.
   pub positions: i64,
   /// The order they come in.
   pub order: usize,
}

/// The world's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
   /// The hours the periods of a day start at.
   pub periods: Vec<i64>,
   /// The hour a game without a clock chip starts at.
   pub start_hour: i64,
   /// The weekday it starts on.
   pub start_weekday: i64,
   /// Seconds between two waits.
   pub cooldown: i64,
   /// Hours of a wait.
   pub max_wait: i64,
   /// The seasons.
   pub seasons: Vec<String>,
   /// How they pass.
   pub mode: usize,
   /// Days of a season.
   pub season_days: i64,
}

/// A kind of plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlotType {
   /// Stages of growth.
   pub stages: i64,
   /// Whether it is watered.
   pub water: bool,
   /// Hours it stays ripe.
   pub ripe_hours: i64,
   /// How often it grows again.
   pub regrow: i64,
   /// Whether it plants itself again.
   pub replant: bool,
   /// Its sprite's key, or 0.
   pub sprite: u32,
}

/// A crop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crop {
   /// The item's number.
   pub item: i64,
   /// The kind of plot.
   pub plot_type: usize,
   /// Hours per stage.
   pub stage_hours: i64,
   /// Fewest items.
   pub least: i64,
   /// Most items.
   pub most: i64,
   /// The sprite's key.
   pub sprite: u32,
}

/// A plot's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlotPlace {
   /// The map's number.
   pub map: usize,
   /// The object's number.
   pub object: usize,
   /// The kind of plot.
   pub plot_type: usize,
   /// The crop it starts with, counted from 1 (0: none).
   pub start: usize,
}

/// The world's plots.
#[derive(Clone, Debug, Default)]
pub struct Plots {
   /// Whether the engine keeps them.
   pub in_engine: bool,
   /// The kinds of plots.
   pub types: Vec<PlotType>,
   /// The crops.
   pub crops: Vec<Crop>,
   /// The places.
   pub places: Vec<PlotPlace>,
   /// The places' names.
   pub place_names: Vec<String>,
   /// The crops' ids.
   pub crop_ids: Vec<String>,
}

/// A door on a map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoorBinding {
   /// The door asset's key.
   pub key: u32,
   /// The metatile that shows it, by its place in the map's dictionary.
   pub metatile: u16,
   /// The cell, or [`ANY_CELL`].
   pub x: i64,
   /// The cell's row.
   pub y: i64,
   /// The asset, as "door:NAME".
   pub name: String,
}

/// An override set of the world.
#[derive(Clone, Debug)]
pub struct WorldOverrideSet {
   /// Its name.
   pub name: String,
   /// Its map's number.
   pub map: usize,
   /// Where its state is kept: map, flag or variable.
   pub persist: usize,
   /// The flag's or variable's number.
   pub id: i64,
   /// The variable's value.
   pub value: i64,
   /// What it changes.
   pub cells: Vec<OverrideCell>,
}

/// Reads the world's cell interactions.
pub fn read_interactions(
   world: &Json,
   behaviors: &[String],
   vehicles: &[String],
   names: &ScriptNames,
) -> Outcome<Vec<Interaction>> {
   let none = Json::Array(Vec::new());
   let is_sound = |rules: &&Vec<Json>| rules.len() <= MAX_INTERACTIONS;
   let Some(rules) = world
      .get("interactions")
      .unwrap_or(&none)
      .as_array()
      .filter(is_sound)
   else {
      refuse!("world: interactions lists up to {MAX_INTERACTIONS} rules");
   };
   let mut out = Vec::new();

   for (i, rule) in rules.iter().enumerate() {
      let at = format!("world interaction {i}");
      check_keys(Some(rule), INTERACTION_KEYS, &at)?;
      let named = rule.text("behavior");
      let Some(behavior) = behaviors.iter().position(|known| named == Some(known)) else {
         refuse!("{at}: unknown behavior {}", shown(rule.get("behavior")));
      };
      let facing = match rule.given("facing") {
         None => ANY_DIRECTION,
         facing => match word(facing, &DIRECTIONS) {
            Some(facing) => facing as i64,
            None => refuse!("{at}: facing must be one of {}", DIRECTIONS.join(", ")),
         },
      };
      let vehicle = match rule.given("vehicle") {
         None => ANY_VEHICLE,
         Some(named) => match vehicles.iter().position(|known| named.as_text() == Some(known)) {
            Some(vehicle) => vehicle,
            None => refuse!("{at}: unknown vehicle class {}", shown(Some(named))),
         },
      };
      let switch = |key: &str| -> Outcome<bool> {
         match rule.get(key).map_or(Some(false), Json::as_bool) {
            Some(on) => Ok(on),
            None => refuse!("{at}: {key} must be true or false"),
         }
      };
      let (same_level, after_actions) = (switch("same_level")?, switch("after_actions")?);
      let script = names.script(rule.get("script"), &at)?;
      let flag = match rule.given("flag") {
         None => NO_CONDITION,
         flag => names.flag(flag, &at)?,
      };
      out.push(Interaction {
         script,
         flag,
         behavior,
         facing,
         vehicle,
         same_level,
         after_actions,
      });
   }

   Ok(out)
}

/// Reads how groups of spotters are handled.
pub fn read_spotters(world: &Json, names: &ScriptNames) -> Outcome<Option<Spotters>> {
   let at = "world spotters";
   let Some(given) = world.get("spotters") else {
      return Ok(None);
   };
   check_keys(Some(given), SPOTTER_KEYS, at)?;
   let positions = given.get("positions").map_or(Some(1), Json::as_integer);
   let Some(positions) = positions.filter(|count| (1..=MAX_SPOT_POSITIONS).contains(count)) else {
      refuse!("{at}: positions must be 1-{MAX_SPOT_POSITIONS}");
   };
   let nearest = Json::from(SPOT_ORDERS[0]);
   let Some(order) = word(given.get("order").or(Some(&nearest)), &SPOT_ORDERS) else {
      refuse!("{at}: order must be one of {}", SPOT_ORDERS.join(", "));
   };
   Ok(Some(Spotters {
      script: names.script(given.get("script"), at)?,
      positions,
      order,
   }))
}

/// A duration in seconds: a number, or one with a unit ("30m").
fn read_seconds(value: &Json, at: &str) -> Outcome<i64> {
   let with_unit = |text: &str| {
      let unit = text.chars().last()?;
      let digits = &text[..text.len() - unit.len_utf8()];
      let (_, seconds) = TIME_UNITS.iter().find(|(known, _)| *known == unit)?;
      let is_number = !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
      is_number.then(|| digits.parse::<i64>().unwrap_or(i64::MAX).saturating_mul(*seconds))
   };
   let Some(seconds) = value.as_integer().or(value.as_text().and_then(with_unit)) else {
      refuse!("{at}: a duration is whole seconds or a number with s, m, h or d (\"30m\")");
   };

   if !(0..=MAX_COOLDOWN).contains(&seconds) {
      refuse!("{at}: at most {MAX_COOLDOWN} seconds");
   }

   Ok(seconds)
}

/// Reads the world's clock.
pub fn read_clock(world: &Json) -> Outcome<Option<Clock>> {
   let at = "world clock";
   let Some(given) = world.get("clock") else {
      return Ok(None);
   };

   if given.as_object().is_none() {
      refuse!("{at}: an object");
   }

   check_keys(Some(given), CLOCK_KEYS, at)?;
   let part = |key: &str, allowed: &[&str]| -> Outcome<Json> {
      let part = given.get(key).cloned().unwrap_or(Json::object([]));
      check_keys(Some(&part), allowed, &format!("{at} {key}"))?;
      Ok(part)
   };
   let periods: Option<Vec<i64>> = match given.get("periods") {
      None => Some(vec![0]),
      Some(hours) => hours
         .as_array()
         .and_then(|hours| hours.iter().map(Json::as_integer).collect()),
   };
   let is_sound = |hours: &Vec<i64>| {
      (1..=MAX_PERIODS).contains(&hours.len())
         && hours.iter().all(|hour| (0..HOURS).contains(hour))
         && hours.is_sorted_by(|a, b| a < b)
   };
   let Some(periods) = periods.filter(is_sound) else {
      refuse!(
         "{at}: periods are 1-{MAX_PERIODS} start hours (0-{}), ascending, each once",
         HOURS - 1
      );
   };
   let start = part("start", &["hour", "weekday"])?;
   let start_hour = integer_or(
      &start,
      "hour",
      DEFAULT_START_HOUR,
      (0, HOURS - 1),
      &format!("{at} start hour"),
   )?;
   let start_weekday = integer_or(
      &start,
      "weekday",
      0,
      (0, WEEKDAYS - 1),
      &format!("{at} start weekday"),
   )?;
   let wait = part("wait", &["cooldown", "max_hours_per_use"])?;
   let cooldown = match wait.get("cooldown") {
      None => DEFAULT_COOLDOWN,
      Some(cooldown) => read_seconds(cooldown, &format!("{at} wait cooldown"))?,
   };
   let max_wait = integer_or(
      &wait,
      "max_hours_per_use",
      DEFAULT_LONGEST_WAIT,
      (1, HOURS * WEEKDAYS - 1),
      &format!("{at} wait max_hours_per_use"),
   )?;
   let seasons = part("seasons", &["names", "mode", "length_days"])?;
   let names: Option<Vec<String>> = match seasons.get("names") {
      None => Some(vec!["season".to_string()]),
      Some(names) => names.as_array().and_then(|names| {
         names
            .iter()
            .map(|name| name.as_text().map(str::to_string))
            .collect()
      }),
   };
   let is_sound = |names: &Vec<String>| {
      let distinct: HashSet<&String> = names.iter().collect();
      (1..=MAX_SEASONS).contains(&names.len())
         && distinct.len() == names.len()
         && names.iter().all(|name| !name.is_empty())
   };
   let Some(names) = names.filter(is_sound) else {
      refuse!("{at}: seasons names are 1-{MAX_SEASONS} distinct names");
   };
   let fixed = Json::from(SEASON_MODES[0]);
   let Some(mode) = word(seasons.get("mode").or(Some(&fixed)), &SEASON_MODES) else {
      refuse!("{at}: seasons mode must be one of {}", SEASON_MODES.join(", "));
   };
   let season_days = integer_or(
      &seasons,
      "length_days",
      DEFAULT_SEASON_DAYS,
      (1, MAX_SEASON_DAYS),
      &format!("{at} seasons length_days"),
   )?;
   Ok(Some(Clock {
      periods,
      start_hour,
      start_weekday,
      cooldown,
      max_wait,
      seasons: names,
      mode,
      season_days,
   }))
}

/// What the plots of a world refer to.
pub struct PlotNames<'a> {
   /// The maps being compiled.
   pub maps: &'a [String],
   /// Every map of the world.
   pub world_maps: &'a [String],
   /// The maps' objects.
   pub objects: &'a IndexMap<String, MapObjects>,
   /// The items of the world's battle data, looked up when a crop names one.
   pub items: &'a dyn Fn() -> Outcome<Option<Vec<Option<String>>>>,
}

fn read_sprite(value: Option<&Json>, at: &str) -> Outcome<u32> {
   let name = value
      .and_then(Json::as_text)
      .and_then(|text| text.strip_prefix("sprite:"));

   match name {
      Some(name) => asset_key("sprite", name, at),
      None => refuse!("{at}: a sprite asset reference, 'sprite:NAME'"),
   }
}

/// A list of the plots with its entries' ids.
fn read_ids<'a>(
   plots: &'a Json,
   key: &str,
   allowed: &[&str],
   at: &str,
   most: usize,
) -> Outcome<(&'a [Json], Vec<String>)> {
   let entries = match plots.get(key) {
      None => &[][..],
      Some(Json::Array(entries)) if entries.len() <= most => entries,
      Some(_) => refuse!("{at}: a list of up to {most}"),
   };
   let mut ids = Vec::new();

   for (i, entry) in entries.iter().enumerate() {
      check_keys(Some(entry), allowed, &format!("{at} {i}"))?;

      match entry.text("id").filter(|id| !id.is_empty()) {
         Some(id) => ids.push(id.to_string()),
         None => refuse!("{at} {i}: needs an id"),
      }
   }

   if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
      refuse!("{at}: ids must be distinct");
   }

   Ok((entries, ids))
}

/// Reads the world's plots.
pub fn read_plots(world: &Json, names: &PlotNames) -> Outcome<Option<Plots>> {
   let at = "world plots";
   let Some(given) = world.get("plots") else {
      return Ok(None);
   };
   check_keys(Some(given), PLOT_KEYS, at)?;
   let engine = Json::from(PLOT_STORAGES[0]);
   let Some(storage) = word(given.get("storage").or(Some(&engine)), &PLOT_STORAGES) else {
      refuse!("{at}: storage must be one of {}", PLOT_STORAGES.join(", "));
   };
   let (types, type_ids) = read_ids(
      given,
      "types",
      PLOT_TYPE_KEYS,
      &format!("{at} type"),
      MAX_BYTE as usize,
   )?;

   if type_ids.is_empty() {
      refuse!("{at}: needs a type");
   }

   let types = types
      .iter()
      .zip(&type_ids)
      .map(|(plot, id)| read_plot_type(plot, &format!("{at} type {}", repr_text(id))))
      .collect::<Outcome<Vec<_>>>()?;
   let (crops, crop_ids) = read_ids(given, "crops", CROP_KEYS, &format!("{at} crop"), MAX_PLOT_IDS)?;
   let items = if crops.iter().any(|crop| crop.text("item").is_some()) {
      (names.items)()?
   } else {
      None
   };
   let crops = crops
      .iter()
      .zip(&crop_ids)
      .map(|(crop, id)| {
         read_crop(
            crop,
            &type_ids,
            items.as_deref(),
            &format!("{at} crop {}", repr_text(id)),
         )
      })
      .collect::<Outcome<Vec<_>>>()?;
   let mut out = Plots {
      in_engine: storage == 0,
      types,
      crops,
      crop_ids,
      ..Plots::default()
   };
   read_places(given, names, &type_ids, &mut out)?;
   Ok(Some(out))
}

fn read_plot_type(plot: &Json, at: &str) -> Outcome<PlotType> {
   let number = |key: &str, highest: i64| integer_or(plot, key, 0, (0, highest), &format!("{at} {key}"));
   let switch = |key: &str| -> Outcome<bool> {
      match plot.get(key).map_or(Some(false), Json::as_bool) {
         Some(on) => Ok(on),
         None => refuse!("{at} {key}: true or false"),
      }
   };
   Ok(PlotType {
      stages: integer(plot.get("stages"), 1, MAX_STAGES, &format!("{at} stages"))?,
      water: switch("water")?,
      ripe_hours: number("ripe_hours", MAX_WORD)?,
      regrow: number("regrow", MAX_BYTE)?,
      replant: switch("replant")?,
      sprite: match plot.get("sprite") {
         None => 0,
         sprite => read_sprite(sprite, &format!("{at} sprite"))?,
      },
   })
}

fn read_crop(crop: &Json, types: &[String], items: Option<&[Option<String>]>, at: &str) -> Outcome<Crop> {
   let item = match crop.get("item") {
      Some(Json::Text(name)) => {
         let found = items.and_then(|items| items.iter().position(|item| item.as_ref() == Some(name)));
         let Some(found) = found else {
            refuse!(
               "{at}: item {} is no item of the world's battle data",
               repr_text(name)
            );
         };
         found as i64 + 1
      }
      item => integer(item, 1, MAX_WORD, &format!("{at} item"))?,
   };
   let named = crop.text("type");
   let Some(plot_type) = types.iter().position(|known| named == Some(known)) else {
      refuse!("{at}: unknown type {}", shown(crop.get("type")));
   };
   let one = Json::from(1);
   let (least, most) = match crop.get("yield").unwrap_or(&one) {
      Json::Array(range) => match range.as_slice() {
         [least, most] => (least, most),
         _ => (&Json::Null, &Json::Null),
      },
      count => (count, count),
   };
   let least = integer(Some(least), 0, MAX_BYTE, &format!("{at} yield"))?;
   let most = integer(
      Some(most),
      least,
      MAX_BYTE,
      &format!("{at} yield (its maximum is at least its minimum)"),
   )?;
   Ok(Crop {
      item,
      plot_type,
      stage_hours: integer(crop.get("stage_hours"), 1, MAX_WORD, &format!("{at} stage_hours"))?,
      least,
      most,
      sprite: read_sprite(crop.get("sprite"), &format!("{at} sprite"))?,
   })
}

fn read_places(plots: &Json, names: &PlotNames, types: &[String], out: &mut Plots) -> Outcome<()> {
   let at = "world plots";
   let places = match plots.get("places") {
      None => &[][..],
      Some(Json::Array(places)) if places.len() <= MAX_PLOT_IDS => places,
      Some(_) => refuse!("{at}: places is a list of up to {MAX_PLOT_IDS}"),
   };

   // A preview of some maps leaves out the places on the others.
   let is_elsewhere = |place: &&Json| {
      place.text("map").is_some_and(|map| {
         let is_listed = |maps: &[String]| maps.iter().any(|known| known == map);
         is_listed(names.world_maps) && !is_listed(names.maps)
      })
   };

   for (i, place) in places.iter().filter(|place| !is_elsewhere(place)).enumerate() {
      let at = format!("{at} place {i}");
      check_keys(Some(place), PLACE_KEYS, &at)?;
      let named = place.text("map");
      let Some(map) = names.maps.iter().position(|known| named == Some(known)) else {
         refuse!("{at}: unknown map {}", shown(place.get("map")));
      };
      let map_name = &names.maps[map];
      let on_map = names.objects.get(map_name).map(|map| map.objects.as_slice());
      let on_map = on_map.unwrap_or_default();
      let object = match place.get("object") {
         Some(Json::Text(name)) => on_map.iter().position(|object| object.name == *name),
         number => {
            let number = integer(number, 0, MAX_BYTE, &format!("{at} object"))? as usize;
            Some(number).filter(|number| *number < on_map.len())
         }
      };
      let Some(object) = object else {
         refuse!(
            "{at}: map {} has no object {}",
            repr_text(map_name),
            shown(place.get("object"))
         );
      };
      let named = place.text("type");
      let Some(plot_type) = types.iter().position(|known| named == Some(known)) else {
         refuse!("{at}: unknown type {}", shown(place.get("type")));
      };
      let start = match place.get("start") {
         None => 0,
         Some(crop) => {
            let found = out
               .crop_ids
               .iter()
               .position(|known| crop.as_text() == Some(known));
            let Some(found) = found else {
               refuse!("{at}: unknown start crop {}", shown(Some(crop)));
            };

            if out.crops[found].plot_type != plot_type {
               refuse!("{at}: start crop {} is of another type", shown(Some(crop)));
            }

            found + 1
         }
      };
      let name = match place.given("name") {
         None => "",
         Some(name) => {
            let is_new = |name: &&str| !name.is_empty() && out.place_names.iter().all(|known| known != name);
            let Some(name) = name.as_text().filter(is_new) else {
               refuse!("{at}: name must be a distinct name");
            };
            name
         }
      };
      out.place_names.push(name.to_string());
      out.places.push(PlotPlace {
         map,
         object,
         plot_type,
         start,
      });
   }

   if !out
      .places
      .is_sorted_by(|a, b| (a.map, a.object) < (b.map, b.object))
   {
      refuse!(
         "{at}: places are listed in the world's map order, then local ID, each object once (a plot's id is its \
          place's index)"
      );
   }

   Ok(())
}

/// Reads each map's door bindings: its warps' doors first, then the cells whose metatile the world binds.
pub fn read_doors(
   world: &Json,
   maps: &IndexMap<String, std::rc::Rc<CompiledMap>>,
   events: &IndexMap<String, MapEvents>,
) -> Outcome<IndexMap<String, Vec<DoorBinding>>> {
   let none = Json::Array(Vec::new());
   let Some(listed) = world.get("doors").unwrap_or(&none).as_array() else {
      refuse!("world: doors lists door bindings");
   };
   let mut rules = Vec::new();

   for (i, binding) in listed.iter().enumerate() {
      let at = format!("world door binding {i}");
      check_keys(Some(binding), DOOR_KEYS, &at)?;
      let Some(name) = binding.text("door").and_then(|door| door.strip_prefix("door:")) else {
         refuse!("{at}: door names a door asset (\"door:NAME\")");
      };
      let (Some(tileset), Some(metatile)) = (binding.text("tileset"), binding.text("metatile")) else {
         refuse!("{at}: needs a tileset (or \"*\") and a metatile name");
      };
      rules.push((tileset, metatile, asset_key("door", name, &at)?, name));
   }

   let mut out = IndexMap::new();

   for (map_name, map) in maps {
      let doors = events.get(map_name).into_iter().flat_map(|events| &events.doors);
      let mut found: Vec<DoorBinding> = doors
         .map(|door| DoorBinding {
            key: door.key,
            metatile: NO_METATILE,
            x: door.at.x.into(),
            y: door.at.y.into(),
            name: door.name.clone(),
         })
         .collect();
      let mut by_name: HashMap<&str, Vec<(u16, &str)>> = HashMap::new();

      if !rules.is_empty() {
         for (i, entry) in map.dictionary.iter().enumerate() {
            if let Some((tileset, metatile)) = entry.split_once('/') {
               by_name.entry(metatile).or_default().push((i as u16, tileset));
            }
         }
      }

      for (tileset, metatile, key, name) in &rules {
         let shown = by_name.get(metatile).into_iter().flatten();

         for (index, _) in shown.filter(|(_, own)| *tileset == ANY_TILESET || tileset == own) {
            found.push(DoorBinding {
               key: *key,
               metatile: *index,
               x: ANY_CELL,
               y: 0,
               name: format!("door:{name}"),
            });
         }
      }

      if found.len() > MAX_DOOR_BINDINGS {
         refuse!(
            "map {}: {} door bindings; at most {MAX_DOOR_BINDINGS}",
            repr_text(map_name),
            found.len()
         );
      }

      out.insert(map_name.clone(), found);
   }

   Ok(out)
}

/// The world's list of override sets, with their flags and variables looked up. A set's name is its own the world
/// over.
pub fn read_override_sets(
   maps: &IndexMap<String, std::rc::Rc<CompiledMap>>,
   names: &ScriptNames,
) -> Outcome<Vec<WorldOverrideSet>> {
   let mut out: Vec<WorldOverrideSet> = Vec::new();
   let mut seen: HashMap<&str, &str> = HashMap::new();

   for (index, (map_name, map)) in maps.iter().enumerate() {
      for (i, set) in map.override_sets.iter().enumerate() {
         let at = format!("map {} override set {i}", repr_text(map_name));

         if let Some(other) = seen.get(set.name.as_str()) {
            refuse!(
               "{at}: override set {} is also one of map {} (scripts name sets the world over)",
               repr_text(&set.name),
               repr_text(other)
            );
         }

         seen.insert(&set.name, map_name);
         let name = set.persist_name.as_deref().map(Json::from);
         let (persist, id) = match set.persist {
            "flag" => (1, names.flag(name.as_ref(), &at)?),
            "var" => {
               let variable = names.variable(name.as_ref(), &at)?;
               let (lowest, highest) = (variable.lowest, variable.highest);

               if !(lowest..=highest).contains(&set.value) {
                  refuse!(
                     "{at}: {} is outside {}'s range {lowest}..{highest}",
                     set.value,
                     set.persist_name.as_deref().unwrap_or_default()
                  );
               }

               (2, variable.id)
            }
            _ => (0, 0),
         };
         out.push(WorldOverrideSet {
            name: set.name.clone(),
            map: index,
            persist,
            id,
            value: set.value,
            cells: set.cells.clone(),
         });
      }
   }

   if out.len() > MAX_OVERRIDES || out.iter().map(|set| set.cells.len()).sum::<usize>() > MAX_OVERRIDES {
      refuse!("world: too many override sets or cells (16-bit indices)");
   }

   Ok(out)
}

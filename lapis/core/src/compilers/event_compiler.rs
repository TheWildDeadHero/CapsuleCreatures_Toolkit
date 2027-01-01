//! Compiles the maps' events: warps with where they land, triggers and signs, in the order of the map's chunks. Also
//! the world's step hooks, and the check that the generated header can name everything.

use std::collections::{BTreeSet, HashMap, HashSet};

use indexmap::IndexMap;

use super::manifests::{asset_key, check_keys, integer, integer_or, shown};
use super::script_names::{NO_CONDITION, ScriptNames};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::format::{CHUNK, CHUNK_MASK, Cell};
use crate::worlds::map_cells;

/// Directions, in the engine's order.
pub const DIRECTIONS: [&str; 4] = ["down", "up", "left", "right"];

/// No direction, or any.
pub const ANY_DIRECTION: i64 = DIRECTIONS.len() as i64;

/// Warp transitions, in the engine's order.
pub const TRANSITIONS: [&str; 7] = ["none", "fade", "white", "mosaic", "wipe_h", "wipe_v", "box"];

/// What fires a warp.
pub const WARP_TRIGGERS: [&str; 5] = ["step", "press", "arrow", "door", "none"];

/// The destination of a warp the game decides.
pub const DYNAMIC_TO: &str = "dynamic";

/// How a trigger starts its script: as a request to the field, or at once.
pub const TRIGGER_RUNS: [&str; 2] = ["step", "immediate"];

/// The highest elevation (0 matches any level).
pub const MAX_ELEVATION: i64 = 15;

/// Lowest coordinate of an event.
pub const MIN_CELL: i64 = -16384;

/// Highest coordinate of an event.
pub const MAX_CELL: i64 = 16383;

/// Lowest value a trigger compares a variable with.
pub const MIN_VALUE: i64 = i32::MIN as i64;

/// Highest value a trigger compares a variable with.
pub const MAX_VALUE: i64 = i32::MAX as i64;

/// Transition of a warp that names none.
const DEFAULT_TRANSITION: i64 = 0xFF;

/// The map of a warp whose destination the game decides.
const DYNAMIC_MAP: i64 = 0xFFFF;

/// Direction bit: the walker must face the direction.
const NEEDS_FACING: i64 = 0x10;

/// Direction bit: a door, fired from the cell beside it.
const FROM_ADJACENT: i64 = 0x20;

/// Direction bit of a trigger that runs at once.
const IMMEDIATE: i64 = 0x40;

const MAX_WARPS: usize = 255;
const MAX_CHUNK_EVENTS: usize = 255;
const MAX_EVENTS: usize = 0xFFFF;
const MAX_STEP_HOOKS: usize = 32;

/// Longest period of a step hook, in steps.
pub const MAX_HOOK_PERIOD: i64 = 32768;

/// Position of the row in an event's place inside its chunk.
const LOCAL_ROW_SHIFT: i64 = 4;

const EVENT_LISTS: &[&str] = &["warps", "triggers", "signs"];
const WARP_KEYS: &[&str] = &[
   "at",
   "elevation",
   "to",
   "warp",
   "trigger",
   "direction",
   "transition",
   "door",
];
const TRIGGER_KEYS: &[&str] = &["at", "elevation", "script", "var", "value", "run"];
const SIGN_KEYS: &[&str] = &["at", "elevation", "script", "facing", "flag"];
const HOOK_KEYS: &[&str] = &["name", "period", "phase"];

/// What an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EventKind {
   /// Leads to another place.
   Warp,
   /// Runs a script when it is stepped on.
   Trigger,
   /// Runs a script when it is read.
   Sign,
}

/// What a map allows for events and objects: its chunks, and the cells they may stand on.
#[derive(Clone, Debug, Default)]
pub struct EventGround {
   /// The chunks' positions, in the compiled order.
   pub chunks: Vec<Cell>,
   painted: HashSet<Cell>,
   /// Whether unpainted cells are allowed too.
   lenient: bool,
}

impl EventGround {
   /// Reads a map manifest.
   pub fn of(map: &Json) -> Outcome<Self> {
      let mut chunks: Vec<Cell> = Vec::new();
      let mut painted = HashSet::new();

      for chunk in map_cells::chunks(map) {
         let Some(at) = map_cells::position(chunk) else {
            continue;
         };

         // The first of two chunks in one place counts; compiling the map refuses them.
         if chunks.contains(&at) {
            continue;
         }

         chunks.push(at);
         let side = CHUNK as i32;
         let rows = chunk.entries("cells").iter().filter_map(Json::as_array);

         for (y, row) in rows.enumerate() {
            let filled = row.iter().enumerate().filter(|(_, cell)| !cell.is_null());
            painted.extend(filled.map(|(x, _)| Cell::new(at.x * side + x as i32, at.y * side + y as i32)));
         }
      }

      if chunks.is_empty() {
         chunks.push(Cell::new(0, 0));
      }

      chunks.sort_by_key(|at| (at.y, at.x));
      let lenient = match map.get("unpainted_events") {
         None => false,
         Some(Json::Bool(lenient)) => *lenient,
         Some(_) => refuse!("unpainted_events must be true or false"),
      };
      Ok(Self {
         chunks,
         painted,
         lenient,
      })
   }

   /// Whether an event may stand on a cell, or a warp land there.
   pub fn takes(&self, cell: Cell) -> bool {
      self.lenient || self.painted.contains(&cell)
   }
}

/// A compiled event.
#[derive(Clone, Copy, Debug)]
pub struct Event {
   /// Column and row inside its chunk: x | y << 4.
   pub local: i64,
   /// What it is.
   pub kind: EventKind,
   /// Its level.
   pub elevation: i64,
   /// The direction, with the bits that say how it fires.
   pub direction: i64,
   /// The warp's number, or the script's.
   pub target: i64,
   /// The flag or variable it depends on.
   pub condition: i64,
   /// The variable's value.
   pub value: i64,
}

/// A compiled warp.
#[derive(Clone, Copy, Debug)]
pub struct Warp {
   /// The map it leads to, with the cell there; for a warp the game decides, its number and 0.
   pub to: (i64, i64, i64),
   /// Its transition.
   pub transition: i64,
   /// The number of the warp it lands on.
   pub number: i64,
   /// Its own cell.
   pub at: Cell,
}

/// A door a warp names.
#[derive(Clone, Debug)]
pub struct WarpDoor {
   /// The warp's cell.
   pub at: Cell,
   /// The door asset's key.
   pub key: u32,
   /// The door asset, as "door:NAME".
   pub name: String,
}

/// The compiled events of a map.
#[derive(Clone, Debug, Default)]
pub struct MapEvents {
   /// The index of its area's outdoor map.
   pub area: usize,
   /// The events by chunk, then place, then kind.
   pub events: Vec<Event>,
   /// The warps by number.
   pub warps: Vec<Warp>,
   /// Per chunk with events: its index, its first event and how many it has.
   pub ranges: Vec<(usize, usize, usize)>,
   /// The doors its warps name.
   pub doors: Vec<WarpDoor>,
}

/// A step hook: game code that runs every so many steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepHook {
   /// Its name.
   pub name: String,
   /// Steps between two runs.
   pub period: i64,
   /// The step in the period it runs on.
   pub phase: i64,
}

/// An event as the manifest gives it, with its checked place.
struct Given<'a> {
   source: &'a Json,
   at: Cell,
   elevation: i64,
   place: String,
}

/// A map's events before their names are looked up.
pub struct ParsedEvents<'a> {
   area: &'a str,
   lists: [Vec<Given<'a>>; 3],
}

/// The place of a text among some words.
pub(super) fn word(value: Option<&Json>, words: &[&str]) -> Option<usize> {
   let text = value?.as_text()?;
   words.iter().position(|word| *word == text)
}

/// The cell an event or object stands on.
pub(super) fn read_at(source: &Json, place: &str) -> Outcome<Cell> {
   let Some([x, y]) = source.list("at").map(Vec::as_slice) else {
      refuse!("{place}: at must be [x, y]");
   };
   let at = format!("{place} at");
   Ok(Cell::new(
      integer(Some(x), MIN_CELL, MAX_CELL, &at)? as i32,
      integer(Some(y), MIN_CELL, MAX_CELL, &at)? as i32,
   ))
}

/// Reads a map's events.
pub fn parse_map<'a>(name: &'a str, map: &'a Json, map_names: &[String]) -> Outcome<ParsedEvents<'a>> {
   let at = format!("map {}", repr_text(name));
   let named = map.get("area");
   let area = named.map_or(Some(name), Json::as_text);
   let Some(area) = area.filter(|area| map_names.iter().any(|known| known == area)) else {
      refuse!("{at}: area {} is not a map of the world", shown(named));
   };
   let events = map.get("events");

   if events.is_some() {
      check_keys(events, EVENT_LISTS, &format!("{at} events"))?;
   }

   let mut lists = [Vec::new(), Vec::new(), Vec::new()];
   let kinds = [
      ("warp", WARP_KEYS),
      ("trigger", TRIGGER_KEYS),
      ("sign", SIGN_KEYS),
   ];

   for ((key, (kind, keys)), list) in EVENT_LISTS.iter().zip(kinds).zip(&mut lists) {
      let given = match events.and_then(|events| events.get(key)) {
         None => &[][..],
         Some(Json::Array(given)) => given,
         Some(_) => refuse!("{at} events: {key} must be a list"),
      };

      for (i, source) in given.iter().enumerate() {
         let place = format!("{at} {kind} {i}");
         check_keys(Some(source), keys, &place)?;
         list.push(Given {
            source,
            at: read_at(source, &place)?,
            elevation: integer_or(
               source,
               "elevation",
               0,
               (0, MAX_ELEVATION),
               &format!("{place} elevation"),
            )?,
            place,
         });
      }
   }

   if lists[0].len() > MAX_WARPS {
      refuse!("{at}: {} warps; at most {MAX_WARPS}", lists[0].len());
   }

   Ok(ParsedEvents { area, lists })
}

/// An event before it is sorted into its chunk.
struct Record<'a> {
   at: Cell,
   event: Event,
   place: &'a str,
}

struct EventCompiler<'a> {
   parsed: &'a IndexMap<String, ParsedEvents<'a>>,
   names: &'a ScriptNames,
   grounds: &'a IndexMap<String, EventGround>,
}

/// Compiles every map's events. Both lists hold the world's maps in order.
pub fn compile(
   parsed: &IndexMap<String, ParsedEvents>,
   names: &ScriptNames,
   grounds: &IndexMap<String, EventGround>,
) -> Outcome<IndexMap<String, MapEvents>> {
   let compiler = EventCompiler {
      parsed,
      names,
      grounds,
   };
   parsed
      .iter()
      .map(|(name, events)| Ok((name.clone(), compiler.map(name, events)?)))
      .collect()
}

impl<'a> EventCompiler<'a> {
   fn map(&self, name: &str, parsed: &'a ParsedEvents<'a>) -> Outcome<MapEvents> {
      let area = parsed.area;
      let root = self.parsed.get(area).map_or(area, |outdoor| outdoor.area);

      if root != area {
         refuse!(
            "map {}: area {} is itself in area {}; name the outdoor map at the root",
            repr_text(name),
            repr_text(area),
            repr_text(root)
         );
      }

      let mut out = MapEvents {
         area: self.parsed.get_index_of(area).unwrap_or(0),
         ..MapEvents::default()
      };
      let mut records = Vec::new();
      let [warps, triggers, signs] = &parsed.lists;

      for warp in warps {
         records.extend(self.warp(warp, &mut out)?);
      }

      for trigger in triggers {
         records.push(self.trigger(trigger)?);
      }

      for sign in signs {
         records.push(self.sign(sign)?);
      }

      self.check_places(name, &records)?;
      self.sort(name, records, &mut out)?;
      Ok(out)
   }

   fn warp(&self, given: &'a Given, out: &mut MapEvents) -> Outcome<Option<Record<'a>>> {
      let Given {
         source,
         at,
         elevation,
         place,
      } = given;
      let number = integer(
         source.get("warp"),
         0,
         MAX_WARPS as i64 - 1,
         &format!("{place} warp"),
      )?;
      let to = source.get("to");
      let target = if to.and_then(Json::as_text) == Some(DYNAMIC_TO) {
         (DYNAMIC_MAP, number, 0)
      } else {
         self.landing(to, number, place)?
      };
      let step = Json::from(WARP_TRIGGERS[0]);
      let Some(trigger) = word(source.get("trigger").or(Some(&step)), &WARP_TRIGGERS) else {
         refuse!("{place}: trigger must be one of {}", WARP_TRIGGERS.join(", "));
      };
      let trigger = WARP_TRIGGERS[trigger];
      let how = match trigger {
         "press" => Some(0),
         "arrow" => Some(NEEDS_FACING),
         "door" => Some(FROM_ADJACENT),
         _ => None,
      };
      let direction = match how {
         Some(how) => {
            let Some(direction) = word(source.get("direction"), &DIRECTIONS) else {
               refuse!(
                  "{place}: a {trigger} warp needs a direction ({})",
                  DIRECTIONS.join(", ")
               );
            };
            direction as i64 | how
         }
         None if source.has("direction") => {
            refuse!("{place}: direction is for press, arrow and door warps")
         }
         None => ANY_DIRECTION,
      };
      let named = source.given("transition");
      let transition = word(named, &TRANSITIONS);

      if named.is_some() && transition.is_none() {
         refuse!("{place}: transition must be one of {}", TRANSITIONS.join(", "));
      }

      if source.has("door") {
         let name = source.text("door").and_then(|door| door.strip_prefix("door:"));
         let Some(name) = name else {
            refuse!(
               "{place}: door names a door asset (\"door:NAME\"), got {}",
               shown(source.get("door"))
            );
         };
         out.doors.push(WarpDoor {
            at: *at,
            key: asset_key("door", name, place)?,
            name: format!("door:{name}"),
         });
      }

      let event = Event {
         local: 0,
         kind: EventKind::Warp,
         elevation: *elevation,
         direction,
         target: out.warps.len() as i64,
         condition: NO_CONDITION,
         value: 0,
      };
      out.warps.push(Warp {
         to: target,
         transition: transition.map_or(DEFAULT_TRANSITION, |at| at as i64),
         number,
         at: *at,
      });

      // A landing only is no event; it keeps its number.
      Ok((trigger != "none").then_some(Record {
         at: *at,
         event,
         place,
      }))
   }

   /// Where a warp leads: the map's index and the cell of the warp it names there.
   fn landing(&self, to: Option<&Json>, number: i64, place: &str) -> Outcome<(i64, i64, i64)> {
      let found = to
         .and_then(Json::as_text)
         .and_then(|name| self.parsed.get_full(name));
      let Some((index, name, there)) = found else {
         refuse!(
            "{place}: to must name a map of the world (or 'dynamic'), got {}",
            shown(to)
         );
      };
      let Some(landing) = there.lists[0].get(number as usize) else {
         refuse!(
            "{place}: map {} has {} warp(s); there is no warp {number}",
            repr_text(name),
            there.lists[0].len()
         );
      };
      let Cell { x, y } = landing.at;

      if !self.grounds[name].takes(landing.at) {
         refuse!("{place}: lands on {name} {x},{y}, which is not a painted cell");
      }

      Ok((index as i64, x.into(), y.into()))
   }

   fn trigger(&self, given: &'a Given) -> Outcome<Record<'a>> {
      let Given { source, place, .. } = given;
      let script = self.names.script(source.get("script"), place)?;
      let (mut condition, mut value) = (NO_CONDITION, 0);

      if source.has("var") {
         let variable = self.names.variable(source.get("var"), place)?;
         value = integer(
            source.get("value"),
            MIN_VALUE,
            MAX_VALUE,
            &format!("{place} value"),
         )?;
         condition = variable.id;

         if !(variable.lowest..=variable.highest).contains(&value) {
            refuse!(
               "{place}: {value} is outside {}'s range {}..{}; it would never fire",
               source.text("var").unwrap_or_default(),
               variable.lowest,
               variable.highest
            );
         }
      } else if source.has("value") {
         refuse!("{place}: value needs var");
      }

      let step = Json::from(TRIGGER_RUNS[0]);
      let Some(run) = word(source.get("run").or(Some(&step)), &TRIGGER_RUNS) else {
         refuse!("{place}: run must be one of {}", TRIGGER_RUNS.join(", "));
      };
      let name = source.text("script").unwrap_or_default();

      if run == 1 && self.names.waiting.contains(name) {
         refuse!("{place}: an immediate trigger runs its script to its end at once; {name} may wait");
      }

      Ok(given.record(Event {
         local: 0,
         kind: EventKind::Trigger,
         elevation: given.elevation,
         direction: ANY_DIRECTION | if run == 1 { IMMEDIATE } else { 0 },
         target: script,
         condition,
         value,
      }))
   }

   fn sign(&self, given: &'a Given) -> Outcome<Record<'a>> {
      let Given { source, place, .. } = given;
      let script = self.names.script(source.get("script"), place)?;
      let direction = match source.get("facing") {
         None => ANY_DIRECTION,
         Some(any) if any.as_text() == Some("any") => ANY_DIRECTION,
         facing => match word(facing, &DIRECTIONS) {
            Some(direction) => direction as i64,
            None => refuse!("{place}: facing must be any or one of {}", DIRECTIONS.join(", ")),
         },
      };
      let condition = if source.has("flag") {
         self.names.flag(source.get("flag"), place)?
      } else {
         NO_CONDITION
      };
      Ok(given.record(Event {
         local: 0,
         kind: EventKind::Sign,
         elevation: given.elevation,
         direction,
         target: script,
         condition,
         value: 0,
      }))
   }

   fn check_places(&self, name: &str, records: &[Record]) -> Outcome<()> {
      let mut warps = HashSet::new();

      for Record { at, event, place } in records {
         let Cell { x, y } = at;

         // A sign is read from the cell beside it, so its own may be unpainted.
         if event.kind != EventKind::Sign && !self.grounds[name].takes(*at) {
            refuse!("{place}: cell {x},{y} is not painted (the walker can never stand there)");
         }

         if event.kind == EventKind::Warp && !warps.insert((*at, event.elevation)) {
            refuse!("{place}: another warp on {x},{y} at the same elevation");
         }
      }

      Ok(())
   }

   fn sort(&self, name: &str, records: Vec<Record>, out: &mut MapEvents) -> Outcome<()> {
      let chunks = &self.grounds[name].chunks;
      let index: HashMap<Cell, usize> = chunks.iter().enumerate().map(|(i, &at)| (at, i)).collect();
      let mut sorted = Vec::with_capacity(records.len());

      for Record { at, event, place } in records {
         let Some(&chunk) = index.get(&map_cells::chunk_of(at)) else {
            refuse!("{place}: cell {},{} is outside the map's chunks", at.x, at.y);
         };
         let (column, row) = (i64::from(at.x & CHUNK_MASK), i64::from(at.y & CHUNK_MASK));
         let local = column | row << LOCAL_ROW_SHIFT;
         sorted.push(((chunk, row, column, event.kind), Event { local, ..event }));
      }

      sorted.sort_by_key(|(order, _)| *order);
      let at = format!("map {}", repr_text(name));

      if sorted.len() > MAX_EVENTS {
         refuse!("{at}: {} events; at most {MAX_EVENTS}", sorted.len());
      }

      for (i, ((chunk, ..), event)) in sorted.into_iter().enumerate() {
         out.events.push(event);

         match out.ranges.last_mut() {
            Some((last, _, count)) if *last == chunk => *count += 1,
            _ => out.ranges.push((chunk, i, 1)),
         }
      }

      if let Some((chunk, _, count)) = out.ranges.iter().find(|(_, _, count)| *count > MAX_CHUNK_EVENTS) {
         let Cell { x, y } = chunks[*chunk];
         refuse!("{at}: chunk {x},{y} has {count} events; at most {MAX_CHUNK_EVENTS}");
      }

      Ok(())
   }
}

impl<'a> Given<'a> {
   fn record(&'a self, event: Event) -> Record<'a> {
      Record {
         at: self.at,
         event,
         place: &self.place,
      }
   }
}

/// Whether a name can be an identifier of the generated code.
pub fn is_identifier(text: &str) -> bool {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';
   text.chars().next().is_some_and(|first| !first.is_numeric()) && text.chars().all(is_word)
}

/// Reads the world's step hooks; the ones without a phase are spread over their period.
pub fn compile_hooks(raw: Option<&Json>) -> Outcome<Vec<StepHook>> {
   let Some(raw) = raw.filter(|raw| !raw.is_null()) else {
      return Ok(Vec::new());
   };
   let Some(listed) = raw.as_array().filter(|listed| listed.len() <= MAX_STEP_HOOKS) else {
      refuse!("world step_hooks: a list of up to {MAX_STEP_HOOKS} hooks");
   };
   let mut taken: HashMap<i64, BTreeSet<i64>> = HashMap::new();
   let mut parsed: Vec<(String, i64, Option<i64>)> = Vec::new();

   for (i, hook) in listed.iter().enumerate() {
      let at = format!("world step hook {i}");
      check_keys(Some(hook), HOOK_KEYS, &at)?;
      let is_new = |name: &&str| is_identifier(name) && parsed.iter().all(|(known, ..)| known != name);
      let Some(name) = hook.text("name").filter(is_new) else {
         refuse!("{at}: needs a unique identifier name");
      };
      let period = integer(hook.get("period"), 1, MAX_HOOK_PERIOD, &format!("{at} period"))?;

      if !(period as u64).is_power_of_two() {
         refuse!("{at}: period {period} is not a power of two (a counter of its own is game code)");
      }

      let phase = match hook.get("phase") {
         Some(phase) => Some(integer(Some(phase), 0, period - 1, &format!("{at} phase"))?),
         None => None,
      };
      taken.entry(period).or_default().extend(phase);
      parsed.push((name.to_string(), period, phase));
   }

   let spread = |(name, period, phase): (String, i64, Option<i64>)| {
      let used = taken.entry(period).or_default();
      let phase = phase.unwrap_or_else(|| (0..period).find(|phase| !used.contains(phase)).unwrap_or(0));
      used.insert(phase);
      StepHook { name, period, phase }
   };
   Ok(parsed.into_iter().map(spread).collect())
}

/// A name as a part of a generated identifier: capitals, other characters as "_".
pub fn id_name(name: &str) -> String {
   let kept = |c: char| {
      if c.is_ascii_alphanumeric() {
         c.to_ascii_uppercase()
      } else {
         '_'
      }
   };
   match name.chars().map(kept).collect::<String>() {
      empty if empty.is_empty() => "_".to_string(),
      ident => ident,
   }
}

/// Checks that the generated header can name every map and object. The objects are listed by map.
pub fn check_ids(map_names: &[String], objects: &IndexMap<String, Vec<String>>) -> Outcome<()> {
   let mut seen: HashMap<String, &str> = HashMap::new();

   for name in map_names {
      let ident = id_name(name);

      if let Some(other) = seen.get(&ident) {
         refuse!(
            "maps {} and {} both become MAP_{ident} in world_ids.h; rename one",
            repr_text(other),
            repr_text(name)
         );
      }

      seen.insert(ident, name);
   }

   let mut taken: HashMap<String, String> = HashMap::new();

   for (map, object) in map_names.iter().flat_map(|map| {
      objects
         .get(map)
         .into_iter()
         .flatten()
         .map(move |object| (map, object))
   }) {
      let ident = format!("OBJ_{}_{}", id_name(map), id_name(object));
      let owner = format!("map {} object {}", repr_text(map), repr_text(object));

      if let Some(other) = taken.get(&ident) {
         refuse!("{owner} and {other} both become {ident} in world_ids.h; rename one");
      }

      taken.insert(ident, owner);
   }

   Ok(())
}

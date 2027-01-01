//! Map events: warps, triggers and signs, the area a map belongs to, and the world's scripts manifest and step hooks.
//! The functions that take a manifest change it in place, inside a step of its document. What is allowed is decided
//! by the event compiler, which [`diagnostics`] runs on the open documents.

use std::collections::HashSet;

use super::{shown_plainly, stored_path};
pub use crate::compilers::event_compiler::EventKind as Kind;
use crate::compilers::event_compiler::{
   DIRECTIONS, DYNAMIC_TO, MAX_ELEVATION, MAX_HOOK_PERIOD, TRANSITIONS, TRIGGER_RUNS, WARP_TRIGGERS,
   is_identifier,
};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::{AttributeField, Cell, Diagnostic, Severity, World, map_cells, script_names};

/// The trigger of warps, and the run of triggers, that is not written.
pub const STEP: &str = WARP_TRIGGERS[0];

/// The warp trigger of a door, and of a cell others only land on.
const DOOR: &str = WARP_TRIGGERS[3];
const LANDING: &str = WARP_TRIGGERS[4];

/// The run of a trigger whose script goes to its end at once.
const IMMEDIATE: &str = TRIGGER_RUNS[1];

/// What a warp's door starts with: it names a door of the game's assets.
pub const DOOR_PREFIX: &str = "door:";

impl Kind {
   /// Every kind, in the order they are listed.
   pub const ALL: [Self; 3] = [Self::Warp, Self::Trigger, Self::Sign];

   /// Its word: "warp".
   pub const fn word(self) -> &'static str {
      match self {
         Self::Warp => "warp",
         Self::Trigger => "trigger",
         Self::Sign => "sign",
      }
   }

   /// Its list in a map's events: "warps".
   pub const fn list(self) -> &'static str {
      match self {
         Self::Warp => "warps",
         Self::Trigger => "triggers",
         Self::Sign => "signs",
      }
   }

   /// The kind with a word or a list's name.
   pub fn named(name: &str) -> Option<Self> {
      Self::ALL
         .into_iter()
         .find(|kind| [kind.word(), kind.list()].contains(&name))
   }

   /// What an event of the kind can have besides its cell.
   pub const fn fields(self) -> &'static [&'static str] {
      match self {
         Self::Warp => &[
            "elevation",
            "to",
            "warp",
            "trigger",
            "direction",
            "transition",
            "door",
         ],
         Self::Trigger => &["elevation", "script", "var", "value", "run"],
         Self::Sign => &["elevation", "script", "facing", "flag"],
      }
   }
}

/// An event with its place in the list of its kind.
#[derive(Clone, Copy, Debug)]
pub struct Listed<'a> {
   /// Its kind.
   pub kind: Kind,
   /// Its place.
   pub index: usize,
   /// The event.
   pub event: &'a Json,
}

/// Fields to change: each with its new value, or nothing to take it off.
pub type Fields<'a> = [(&'a str, Option<Json>)];

// -- reading ----------------------------------------------------------------------------------------------------------

/// A map's events of a kind.
pub fn events(map: &Json, kind: Kind) -> &[Json] {
   map.get("events")
      .map_or(&[], |events| events.entries(kind.list()))
}

/// Every event of a map.
pub fn all(map: &Json) -> Vec<Listed<'_>> {
   let of_kind = |kind: Kind| {
      let listed = events(map, kind).iter().enumerate();
      listed.map(move |(index, event)| Listed { kind, index, event })
   };
   Kind::ALL.into_iter().flat_map(of_kind).collect()
}

/// The cell of an event or object.
pub fn cell_of(entry: &Json) -> Option<Cell> {
   cell_at(entry.get("at"))
}

/// The cell of a value: [x, y].
pub fn cell_at(value: Option<&Json>) -> Option<Cell> {
   let [x, y] = value?.as_array()?.as_slice() else {
      return None;
   };
   let part = |value: &Json| i32::try_from(value.as_integer()?).ok();
   Some(Cell::new(part(x)?, part(y)?))
}

/// The events on a cell.
pub fn events_at(map: &Json, cell: Cell) -> Vec<Listed<'_>> {
   let mut events = all(map);
   events.retain(|listed| cell_of(listed.event) == Some(cell));
   events
}

/// What fires a warp.
fn trigger_of(warp: &Json) -> String {
   warp.get("trigger").map_or(STEP.to_string(), crate::json::plain)
}

/// Whether warps with a trigger have a direction.
pub fn is_directed(trigger: &str) -> bool {
   trigger != STEP && trigger != LANDING && WARP_TRIGGERS.contains(&trigger)
}

/// An event in one line.
pub fn describe(kind: Kind, event: &Json) -> String {
   let text = |key: &str| shown_plainly(event.get(key));
   let or = |key: &str, without: &str| event.get(key).map_or(without.to_string(), crate::json::plain);
   let level = match event.get("elevation").filter(|level| level.is_true()) {
      Some(level) => format!(" (level {})", crate::json::plain(level)),
      None => String::new(),
   };
   let line = match kind {
      Kind::Warp => {
         let trigger = trigger_of(event);
         let how = match trigger.as_str() {
            LANDING => ", a landing only".to_string(),
            trigger if is_directed(trigger) => format!(", {trigger} {}", text("direction")),
            _ => String::new(),
         };
         let mut look = String::new();

         if event.has("transition") {
            look += &format!(", {}", text("transition"));
         }

         if event.has("door") {
            look += &format!(", door {}", text("door"));
         }

         let number = or("warp", "0");
         let target = match event.text("to") {
            Some(DYNAMIC_TO) => format!("a destination the game decides (warp {number})"),
            _ => format!("{} #{number}", text("to")),
         };
         format!("warp to {target}{how}{look}")
      }
      Kind::Trigger => {
         let condition = match event.has("var") {
            true => format!(" while {} == {}", text("var"), or("value", "0")),
            false => String::new(),
         };
         let runs = match or("run", STEP) {
            run if run == STEP => String::new(),
            run => format!(", runs at once ({run})"),
         };
         format!("trigger: {}{condition}{runs}", text("script"))
      }
      Kind::Sign => {
         let facing = match or("facing", "any") {
            any if any == "any" => String::new(),
            facing => format!(", facing {facing}"),
         };
         let flag = match event.has("flag") {
            true => format!(", until {}", text("flag")),
            false => String::new(),
         };
         format!("sign: {}{facing}{flag}", text("script"))
      }
   };
   line + &level
}

/// The cell a door warp is fired from: the one before it, seen in its direction.
pub fn door_front(warp: &Json) -> Option<Cell> {
   if warp.text("trigger") != Some(DOOR) {
      return None;
   }

   let at = cell_of(warp)?;
   let (dx, dy) = match warp.text("direction")? {
      "down" => (0, 1),
      "up" => (0, -1),
      "left" => (-1, 0),
      "right" => (1, 0),
      _ => return None,
   };
   Some(Cell::new(at.x - dx, at.y - dy))
}

/// Why the compiler refuses a trigger that runs at once: its script may wait.
pub fn immediate_problem(trigger: &Json, waiting: &HashSet<String>) -> Option<String> {
   let script = trigger.text("script")?;
   let is_refused = trigger.text("run") == Some(IMMEDIATE) && waiting.contains(script);
   is_refused.then(|| {
      format!(
         "{script} may wait (a message, a delay, a walk...); an immediate trigger runs its script to its end at \
          once: run it on step, or move the waiting part to a script it starts"
      )
   })
}

// -- changing ---------------------------------------------------------------------------------------------------------

/// Checks fields for a kind, and gives them as they are written: what is the default is taken off.
fn checked<'a>(kind: Kind, fields: &Fields<'a>) -> Outcome<Vec<(&'a str, Option<Json>)>> {
   let mut unknown: Vec<&str> = fields.iter().map(|(field, _)| *field).collect();
   unknown.retain(|field| !kind.fields().contains(field));
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "a {} has no field(s) {} (known: {})",
         kind.word(),
         unknown.join(", "),
         kind.fields().join(", ")
      );
   }

   let given = |field: &str| {
      let found = fields.iter().find(|(name, _)| *name == field);
      found.and_then(|(_, value)| value.as_ref())
   };
   let is_odd = |field: &str, words: &[&str]| {
      given(field).is_some_and(|value| !value.as_text().is_some_and(|word| words.contains(&word)))
   };

   if given("elevation").is_some_and(|level| {
      !level
         .as_integer()
         .is_some_and(|level| (0..=MAX_ELEVATION).contains(&level))
   }) {
      refuse!("elevation is 0 (any level) to {MAX_ELEVATION}");
   }

   if is_odd("transition", &TRANSITIONS) {
      refuse!(
         "transition is one of {} (none given: the world's default)",
         TRANSITIONS.join(", ")
      );
   }

   let words: [(&str, &[&str]); 3] = [
      ("trigger", &WARP_TRIGGERS),
      ("direction", &DIRECTIONS),
      ("run", &TRIGGER_RUNS),
   ];

   for (field, words) in words {
      if is_odd(field, words) {
         refuse!("{field} is one of {}", words.join(", "));
      }
   }

   let is_door = |door: &Json| door.as_text().is_some_and(|door| door.starts_with(DOOR_PREFIX));

   if given("door").is_some_and(|door| !is_door(door)) {
      refuse!("a warp's door names a door asset ({DOOR_PREFIX}NAME)");
   }

   let is_default = |field: &str, value: &Json| match field {
      "elevation" => value.as_integer() == Some(0),
      "run" => value.as_text() == Some(STEP),
      _ => false,
   };
   let written = |(field, value): &(&'a str, Option<Json>)| {
      let value = value.clone().filter(|value| !is_default(field, value));
      (*field, value)
   };
   Ok(fields.iter().map(written).collect())
}

/// Adds an event and gives its index.
pub fn add(map: &mut Json, kind: Kind, x: i64, y: i64, fields: &Fields) -> Outcome<usize> {
   let fields = checked(kind, fields)?;

   if map
      .get("events")
      .is_some_and(|events| events.as_object().is_none())
   {
      refuse!("\"events\" must be an object; fix the map file by hand");
   }

   let mut event = Json::object([("at", Json::array([x, y]))]);

   for (field, value) in fields {
      if let Some(value) = value {
         event.set(field, value);
      }
   }

   let listed = map.object_or_new("events").list_or_new(kind.list());
   listed.push(event);
   Ok(listed.len() - 1)
}

/// An event to change.
fn event_mut(map: &mut Json, kind: Kind, index: i64) -> Outcome<&mut Json> {
   let listed = map
      .get_mut("events")
      .and_then(|events| events.list_mut(kind.list()));
   let found = usize::try_from(index)
      .ok()
      .zip(listed)
      .and_then(|(index, listed)| listed.get_mut(index));
   let Some(event) = found else {
      refuse!("no {} {index}", kind.word());
   };
   Ok(event)
}

/// Changes an event's fields.
pub fn set(map: &mut Json, kind: Kind, index: i64, fields: &Fields) -> Outcome<()> {
   event_mut(map, kind, index)?;
   let fields = checked(kind, fields)?;
   let event = event_mut(map, kind, index)?;
   let (kept, dropped): (Vec<_>, Vec<_>) = fields.into_iter().partition(|(_, value)| value.is_some());

   for (field, value) in kept {
      event.set(field, value);
   }

   for (field, _) in dropped {
      event.remove(field);
   }

   // What only means something with another field goes with it.
   if kind == Kind::Warp && !is_directed(&trigger_of(event)) {
      event.remove("direction");

      if trigger_of(event) == STEP {
         event.remove("trigger");
      }
   }

   if kind == Kind::Trigger && !event.has("var") {
      event.remove("value");
   }

   Ok(())
}

/// Moves an event to another cell.
pub fn shift(map: &mut Json, kind: Kind, index: i64, x: i64, y: i64) -> Outcome<()> {
   event_mut(map, kind, index)?.set("at", Json::array([x, y]));
   Ok(())
}

/// The warps of all maps that land on a warp, or on a later one of its map.
fn landing(world: &World, map: &str, is_met: impl Fn(&Json) -> bool) -> Outcome<Vec<(String, usize)>> {
   let mut found = Vec::new();

   for name in world.map_names() {
      let document = world.map(&name)?;
      let data = document.data();
      let warps = events(&data, Kind::Warp).iter().enumerate();
      let meets = |(_, warp): &(usize, &Json)| {
         warp.text("to") == Some(map) && is_met(warp.get("warp").unwrap_or(&Json::Integer(0)))
      };
      found.extend(warps.filter(meets).map(|(index, _)| (name.clone(), index)));
   }

   Ok(found)
}

fn listed_warps(warps: &[(String, usize)]) -> String {
   let names = warps.iter().map(|(map, index)| format!("{map} warp {index}"));
   names.collect::<Vec<_>>().join(", ")
}

/// Removes an event. The map's own warps follow the new numbers of the warps after a removed one. It is refused
/// while a warp lands on it, and while another map's warp lands on a later one.
pub fn remove(world: &World, map: &str, kind: Kind, index: i64) -> Outcome<()> {
   let document = world.map(map)?;
   let Some(index) = usize::try_from(index)
      .ok()
      .filter(|index| *index < events(&document.data(), kind).len())
   else {
      refuse!("no {} {index}", kind.word());
   };
   let is_later = |number: &Json| number.as_integer().is_some_and(|number| number > index as i64);

   if kind == Kind::Warp {
      let mut on_it = landing(world, map, |number| number.as_integer() == Some(index as i64))?;
      on_it.retain(|(name, warp)| name != map || *warp != index);

      if !on_it.is_empty() {
         refuse!(
            "{map} warp {index} is where {} land(s); point them elsewhere first",
            listed_warps(&on_it)
         );
      }

      let mut outside = landing(world, map, is_later)?;
      outside.retain(|(name, _)| name != map);

      if !outside.is_empty() {
         refuse!(
            "{} land(s) on later warps of {map}, whose numbers would change; remove the map's last warps first, or \
             point them elsewhere",
            listed_warps(&outside)
         );
      }
   }

   document.edit(&format!("Remove {}", kind.word()), |data| {
      let events = data.object_or_new("events");
      events.list_or_new(kind.list()).remove(index);

      if kind == Kind::Warp {
         for warp in events.list_mut("warps").into_iter().flatten() {
            let number = warp.get("warp").cloned().filter(is_later);

            if let Some(number) = number.and_then(|number| number.as_integer())
               && warp.text("to") == Some(map)
            {
               warp.set("warp", number - 1);
            }
         }
      }

      let has_some = |kind: Kind| events.get(kind.list()).is_some_and(Json::is_true);

      if !Kind::ALL.into_iter().any(has_some) {
         data.remove("events");
      }

      Ok(())
   })
}

/// The map whose area a map is in: its own unless it names one.
pub fn area(map: &Json, name: &str) -> String {
   map.get("area").map_or(name.to_string(), crate::json::plain)
}

/// Puts a map into another one's area, or into its own.
pub fn set_area(map: &mut Json, name: &str, root: Option<&str>) {
   match root.filter(|root| *root != name) {
      Some(root) => map.set("area", root),
      None => {
         map.remove("area");
      }
   }
}

/// Lets a map's events and objects stand on unpainted cells, or not.
pub fn set_unpainted(map: &mut Json, is_allowed: bool) {
   if is_allowed {
      map.set("unpainted_events", true);
   } else {
      map.remove("unpainted_events");
   }
}

// -- the world --------------------------------------------------------------------------------------------------------

/// Names the world's scripts manifest, by its path from the world file; none: the world has none.
pub fn set_scripts(world: &World, path: Option<&str>) -> Outcome<()> {
   let named = path.map(|path| stored_path(world, path));
   world.file().edit("Set scripts manifest", |world| {
      match named {
         Some(path) => world.set("scripts", path),
         None => {
            world.remove("scripts");
         }
      }

      Ok(())
   })
}

/// The world's step hooks.
pub fn step_hooks(world: &Json) -> &[Json] {
   world.entries("step_hooks")
}

/// Adds a step hook; without a phase the compiler spreads it.
pub fn add_hook(world: &mut Json, name: &str, period: i64, phase: Option<i64>) -> Outcome<()> {
   if !is_identifier(name) {
      refuse!("{} is not an identifier", repr_text(name));
   }

   if step_hooks(world)
      .iter()
      .any(|hook| hook.text("name") == Some(name))
   {
      refuse!("step hook {} exists already", repr_text(name));
   }

   if !(1..=MAX_HOOK_PERIOD).contains(&period) || period.count_ones() != 1 {
      refuse!("period must be a power of two, 1-{MAX_HOOK_PERIOD}");
   }

   if phase.is_some_and(|phase| !(0..period).contains(&phase)) {
      refuse!("phase must be 0-{}", period - 1);
   }

   let mut hook = Json::object([("name", name.into()), ("period", period.into())]);

   if let Some(phase) = phase {
      hook.set("phase", phase);
   }

   world.list_or_new("step_hooks").push(hook);
   Ok(())
}

/// Removes a step hook; the numbers of the ones after it go down.
pub fn remove_hook(world: &mut Json, name: &str) -> Outcome<()> {
   let Some(place) = step_hooks(world)
      .iter()
      .position(|hook| hook.text("name") == Some(name))
   else {
      refuse!("no step hook {}", repr_text(name));
   };
   let hooks = world.list_or_new("step_hooks");
   hooks.remove(place);

   if hooks.is_empty() {
      world.remove("step_hooks");
   }

   Ok(())
}

// -- findings ---------------------------------------------------------------------------------------------------------

/// Compiles every map's events and objects, on the open documents.
pub fn check(world: &World) -> Outcome<()> {
   world.check_events(script_names::named_by_game(world).as_deref())
}

/// Whether the player can never stand on a cell of a map.
fn is_blocked(attributes: i64) -> bool {
   AttributeField::Collision.get(attributes) != 0
}

/// What is wrong with a map's events, or with all maps': what the compiler refuses, and events the player never
/// reaches.
pub fn diagnostics(world: &World, map: Option<&str>) -> Outcome<Vec<Diagnostic>> {
   let mut found = Vec::new();

   if let Err(refused) = check(world) {
      found.push(Diagnostic {
         map: map.map(str::to_string),
         ..Diagnostic::new(Severity::Error, refused.message())
      });
   }

   let waiting = script_names::of(world).unwrap_or_default().waiting;
   let maps = map.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);

   for name in &maps {
      let document = world.map(name)?;
      let data = document.data();

      for listed in all(&data) {
         if listed.kind != Kind::Sign {
            check_event(&data, name, listed, &waiting, &mut found);
         }
      }
   }

   Ok(found)
}

fn check_event(
   data: &Json,
   map: &str,
   listed: Listed,
   waiting: &HashSet<String>,
   found: &mut Vec<Diagnostic>,
) {
   let Listed { kind, index, event } = listed;
   let Some(at) = cell_of(event) else {
      return;
   };
   let mut tell = |severity: Severity, text: String| {
      let text = format!("map {map}: {text}");
      found.push(Diagnostic::on_map(severity, text, map, Some(at)));
   };

   // A door is fired from the cell before it, and a landing never: both may be blocked.
   let is_entered = kind != Kind::Warp || ![DOOR, LANDING].contains(&trigger_of(event).as_str());

   if is_entered && map_cells::get_attribute(data, at).is_some_and(is_blocked) {
      let text = format!(
         "{} {index} is on a cell with collision; the walker can never arrive there",
         kind.word()
      );
      tell(Severity::Warning, text);
   }

   if kind == Kind::Trigger
      && let Some(problem) = immediate_problem(event, waiting)
   {
      tell(Severity::Error, format!("trigger {index}: {problem}"));
   }

   if kind == Kind::Warp
      && let Some(front) = door_front(event)
      && map_cells::get_attribute(data, front).is_none_or(is_blocked)
   {
      let text = format!(
         "door warp {index} is opened from {}, {}, which the walker cannot stand on",
         front.x, front.y
      );
      tell(Severity::Warning, text);
   }
}

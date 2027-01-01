//! The Events tab: a map's warps, triggers and signs, the area it belongs to, and the world's scripts manifest and
//! step hooks.

use std::rc::Rc;

use super::event_tools::EventChoice;
use super::shown_map::{FOLLOW, ShownMap};
use crate::compilers::event_compiler::{
   DIRECTIONS, DYNAMIC_TO, MAX_CELL, MAX_ELEVATION, MAX_HOOK_PERIOD, MAX_VALUE, MIN_CELL, MIN_VALUE,
   TRANSITIONS, TRIGGER_RUNS, WARP_TRIGGERS,
};
use crate::compilers::script_names::ScriptNames;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::map_contents::events::{self, Kind, STEP};
use crate::studio::GameRef;
use crate::studio::form::{Element, Input, Kind as Control, Row};
use crate::studio::page::{Answer, Ask};
use crate::studio::worlds::{Desk, Panel, buttons, choice_of};
use crate::worlds::{World, door_bindings, script_names};

/// The transition of a warp that names none.
const DEFAULT_TRANSITION: &str = "(world default)";

/// The facing of a sign that is read from every side.
const ANY: &str = "any";

/// The area of a map that belongs to no other's.
const OWN_AREA: &str = "its own area";

/// Highest number of a warp another one can name.
const MAX_WARP: i64 = 254;

/// Period a new step hook starts with, in steps.
const NEW_PERIOD: i64 = 16;

/// Width the world's part starts with, in pixels.
const WORLD_WIDTH: i32 = 280;

/// Ids of the questions.
const SCRIPTS: &str = "scripts_file";
const ADD_HOOK: &str = "add_hook";

/// Starts the ids of the buttons that add an event of a kind.
const ADD_PREFIX: &str = "add:";

/// Starts the ids of the chosen event's fields.
const FIELD_PREFIX: &str = "event:";

const TRIGGER_TIP: &str = "step: arriving on the cell warps; press: pressing the direction while standing on it \
                           warps; arrow: the same, facing that way already (map-edge arrows); door: pressing the \
                           direction facing it from the cell before it (the game opens the door); none: never fires \
                           (a landing other warps name)";

const DOOR_TIP: &str = "The door animation (an asset door:NAME of the game's asset manifest) this warp's cell plays \
                        when the warp sequence opens it; it wins over a binding by metatile (World > Doors & draw \
                        order). Empty: none";

const RUN_TIP: &str = "step: the walker stops and the script runs (it may show messages and wait); immediate: the \
                       script runs to its end at once, the walker keeps walking and the cell's next events are still \
                       checked (its script may not wait)";

const AREA_TIP: &str = "The outdoor map whose area this map is in: leaving the area clears its area flags and \
                        variables (B-2). Interiors name their town; outdoor maps are their own area.";

const UNPAINTED_TIP: &str = "Lets this map's warps, triggers and objects stand on unpainted cells, and warps land on \
                             them (imported data kept as its source has it; the walker never steps onto such a cell \
                             by itself)";

/// The Events tab.
pub struct EventsPanel {
   desk: Desk,
   map: ShownMap,
   chosen: Rc<EventChoice>,
   /// The cell in the form: a new event is put there.
   at: (i64, i64),
   /// The step hook chosen.
   hook: Option<usize>,
   names: Outcome<ScriptNames>,
   doors: Vec<String>,
   problems: String,
   /// The map and the revisions the problems are of.
   seen: String,
}

impl EventsPanel {
   /// The tab for a world.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self {
         desk: Desk::new(game, world),
         map: ShownMap::default(),
         chosen: game.shared(),
         at: (0, 0),
         hook: None,
         names: Ok(ScriptNames::default()),
         doors: Vec::new(),
         problems: String::new(),
         seen: String::new(),
      }
   }

   fn map_name(&self) -> String {
      self.map.name.clone().unwrap_or_default()
   }

   fn map_document(&self) -> Option<DocumentRef> {
      self.desk.world.map(self.map.name.as_deref()?).ok()
   }

   /// The event chosen, with a copy of it.
   fn event(&self) -> Option<(Kind, usize, Json)> {
      let document = self.map_document()?;
      let data = document.data();
      let listed = self.chosen.on(&data, &self.map_name())?;
      Some((listed.kind, listed.index, listed.event.clone()))
   }

   /// Changes the map as one step. Tells whether it went through.
   fn change<T>(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<T>) -> Option<T> {
      let document = self.map_document()?;
      self.desk.step(label, &document, || document.edit(label, change))
   }

   fn add(&mut self, kind: Kind) {
      if self.map.name.is_none() {
         self.desk.explain(&format!("Add {}", kind.list()), "map");
         return;
      }

      let (x, y) = self.at;
      let added = self.change(&format!("Add {}", kind.word()), |map| {
         events::add(map, kind, x, y, &[])
      });

      if let Some(index) = added {
         let at = Some(Json::array([x, y]));
         self.chosen.choose(&self.map_name(), kind, index, at);
      }
   }

   fn remove(&mut self) {
      let (Some((kind, index, _)), Some(document)) = (self.event(), self.map_document()) else {
         self.desk.explain("Remove", "event");
         return;
      };
      let (world, map) = (Rc::clone(&self.desk.world), self.map_name());
      let label = format!("Remove {}", kind.word());
      let removed = self.desk.step(&label, &document, || {
         events::remove(&world, &map, kind, index as i64)
      });

      if removed.is_some() {
         self.chosen.clear();
      }
   }

   /// Moves the chosen event to the form's cell.
   fn shift(&mut self) {
      let Some((kind, index, event)) = self.event() else {
         return;
      };
      let (x, y) = self.at;
      let at = Json::array([x, y]);

      if event.get("at") == Some(&at) {
         return;
      }

      let moved = self.change(&format!("Move {}", kind.word()), |map| {
         events::shift(map, kind, index as i64, x, y)
      });

      if moved.is_some() {
         self.chosen.choose(&self.map_name(), kind, index, Some(at));
      }
   }

   /// Changes fields of the chosen event.
   fn set(&mut self, fields: &[(&str, Option<Json>)]) {
      let Some((kind, index, event)) = self.event() else {
         return;
      };
      let own = |field: &str| match (event.get(field), field) {
         (None, "elevation") => Some(Json::Integer(0)),
         (value, _) => value.cloned(),
      };

      if fields.iter().all(|(field, value)| own(field) == *value) {
         return;
      }

      self.change(&format!("Change {}", kind.word()), |map| {
         events::set(map, kind, index as i64, fields)
      });
   }

   /// Takes a field of the chosen event.
   fn field_input(&mut self, field: &str, input: &Input) {
      let Some((_, _, event)) = self.event() else {
         return;
      };
      let text = input.text().unwrap_or_default().trim().to_string();
      let number = input.number();
      let unless = |without: &str| (!text.is_empty() && text != without).then(|| Json::from(text.as_str()));

      match field {
         "x" => {
            self.at.0 = number.unwrap_or(self.at.0);
            self.shift();
         }
         "y" => {
            self.at.1 = number.unwrap_or(self.at.1);
            self.shift();
         }
         "elevation" | "warp" | "value" => {
            if let Some(number) = number {
               self.set(&[(field, Some(number.into()))]);
            }
         }
         "trigger" => {
            let direction = event.get("direction").cloned().unwrap_or(DIRECTIONS[0].into());
            let direction = events::is_directed(&text).then_some(direction);
            self.set(&[("trigger", unless(STEP)), ("direction", direction)]);
         }
         "transition" => self.set(&[(field, unless(DEFAULT_TRANSITION))]),
         "run" => self.set(&[(field, unless(STEP))]),
         "facing" => self.set(&[(field, unless(ANY))]),
         "var" => {
            let value = event.get("value").cloned().unwrap_or(0.into());
            let variable = unless("");
            let value = variable.is_some().then_some(value);
            self.set(&[("var", variable), ("value", value)]);
         }
         "to" | "direction" | "door" | "script" | "flag" => self.set(&[(field, unless(""))]),
         _ => {}
      }
   }

   fn change_area(&mut self, root: &str) {
      let name = self.map_name();
      let root = Some(root).filter(|root| !root.is_empty());
      let Some(document) = self.map_document() else {
         return;
      };

      if root.unwrap_or(&name) != events::area(&document.data(), &name) {
         self.change("Set area", |map| {
            events::set_area(map, &name, root);
            Ok(())
         });
      }
   }

   // -- what is shown -------------------------------------------------------------------------------------------------

   fn map_row(&self) -> Element {
      let name = self.map_name();
      let document = self.map_document();
      let data = document.as_ref().map(|document| document.data());
      let root = data
         .as_ref()
         .map(|map| events::area(map, &name))
         .unwrap_or_default();
      let names = self.desk.world.map_names();
      let others: Vec<(String, String)> = names
         .into_iter()
         .filter(|other| *other != name)
         .map(|other| (other.clone(), other))
         .collect();
      let shown = others.iter().any(|(other, _)| *other == root);
      let area = if shown { root } else { String::new() };
      let own = (String::new(), OWN_AREA.to_string());
      let unpainted = data.as_ref().and_then(|map| map.get("unpainted_events"));
      Element::group(
         Control::Row,
         "map_row",
         vec![
            self.map.chooser("map", &self.desk.world),
            self.map.follow_check(),
            Element::choice("area", "Area", area, [own].into_iter().chain(others)).with_tip(AREA_TIP),
            Element::check(
               "unpainted",
               "Events on unpainted cells",
               unpainted == Some(&Json::Bool(true)),
            )
            .with_tip(UNPAINTED_TIP),
         ],
      )
   }

   fn event_list(&self) -> Element {
      let document = self.map_document();
      let data = document.as_ref().map(|document| document.data());
      let listed = data.as_ref().map(|map| events::all(map)).unwrap_or_default();
      let row = |listed: &events::Listed| {
         let (kind, index) = (listed.kind, listed.index);
         let at = listed.event.entries("at");
         let part = |place: usize| at.get(place).map_or("?".to_string(), plain);
         Row::new(
            format!("{} {index}", kind.word()),
            [
               format!("{} {index}", kind.word()),
               format!("{},{}", part(0), part(1)),
               events::describe(kind, listed.event),
            ],
         )
      };
      let rows = listed.iter().map(row).collect();
      let chosen = self
         .event()
         .map(|(kind, index, _)| format!("{} {index}", kind.word()))
         .unwrap_or_default();
      let columns = ["Event", "Cell", "What"].map(|title| (title, Default::default()));
      Element::table("events", chosen, columns, rows).growing()
   }

   fn event_buttons(&self) -> Element {
      let add = |kind: Kind| {
         let word = kind.word();
         Element::button(
            format!("{ADD_PREFIX}{word}"),
            format!("Add {word}"),
            format!("A new {word} at the cell in the form (or use the Events map tool to click one)"),
         )
      };
      let mut row: Vec<Element> = Kind::ALL.map(add).to_vec();
      row.push(Element::button(
         "remove",
         "Remove",
         "Remove the chosen event (warps after it are renumbered everywhere)",
      ));
      Element::group(Control::Row, "event_buttons", row)
   }

   /// The fields of the chosen event; each kind has its own.
   fn event_form(&self) -> Element {
      let Some((kind, _, event)) = self.event() else {
         return Element::section("event_form", "Chosen event", true, Vec::new());
      };
      let text = |key: &str| event.get(key).map(plain).unwrap_or_default();
      let or = |key: &str, without: &str| event.get(key).map_or(without.to_string(), plain);
      let number = |key: &str| event.integer(key).unwrap_or_default();
      let (x, y) = self.at;
      let mut fields = vec![
         Element::group(
            Control::Row,
            "cell",
            vec![
               Element::number("x", "Cell x", x, MIN_CELL, MAX_CELL),
               Element::number("y", "y", y, MIN_CELL, MAX_CELL),
            ],
         ),
         Element::number("elevation", "Level", number("elevation"), 0, MAX_ELEVATION).lowest_as("any level"),
      ];
      let script = || {
         let names = self.names.as_ref().ok().and_then(|names| names.scripts.as_ref());
         let scripts = names.map(script_names::in_order).unwrap_or_default();
         Element::line("script", "Script", text("script")).suggesting(scripts)
      };

      match kind {
         Kind::Warp => {
            let trigger = or("trigger", STEP);
            let is_directed = events::is_directed(&trigger);
            let maps = self.desk.world.map_names();
            let targets = maps.into_iter().chain([DYNAMIC_TO.to_string()]);
            let transitions = [DEFAULT_TRANSITION].into_iter().chain(TRANSITIONS);
            fields.extend([
               choice_of("to", "To map", &text("to"), targets).with_tip(format!(
                  "The map it lands on; '{DYNAMIC_TO}': the game decides when the warp fires (the exit of a shared \
                   interior back to where the player came from)"
               )),
               Element::number("warp", "Its warp", number("warp"), 0, MAX_WARP),
               choice_of("trigger", "Fires on", &trigger, WARP_TRIGGERS).with_tip(TRIGGER_TIP),
               choice_of("direction", "Direction", &or("direction", DIRECTIONS[0]), DIRECTIONS)
                  .when(is_directed),
               choice_of(
                  "transition",
                  "Transition",
                  &or("transition", DEFAULT_TRANSITION),
                  transitions,
               )
               .with_tip(
                  "How the screen changes on this warp; the world's default when not set (the Locations tab sets it)",
               ),
               Element::line("door", "Door", text("door"))
                  .suggesting(self.doors.iter().cloned())
                  .with_tip(DOOR_TIP),
            ]);
         }
         Kind::Trigger => {
            let names = self.names.as_ref().ok();
            let variables = names.map(script_names::variables_in_order);
            let variables = [String::new()].into_iter().chain(variables.unwrap_or_default());
            let waiting = names.map(|names| names.waiting.clone()).unwrap_or_default();
            fields.extend([
               script(),
               choice_of("var", "While variable", &text("var"), variables),
               Element::number("value", "Holds", number("value"), MIN_VALUE, MAX_VALUE)
                  .when(event.has("var")),
               choice_of("run", "Runs", &or("run", STEP), TRIGGER_RUNS).with_tip(RUN_TIP),
            ]);
            fields.extend(
               events::immediate_problem(&event, &waiting).map(|text| Element::problem("run_problem", text)),
            );
         }
         Kind::Sign => {
            let flags = self.names.as_ref().ok();
            let flags = flags
               .map(|names| script_names::in_order(&names.flags))
               .unwrap_or_default();
            let flags = [String::new()].into_iter().chain(flags);
            let facings = [ANY].into_iter().chain(DIRECTIONS);
            fields.extend([
               script(),
               choice_of("facing", "Read facing", &or("facing", ANY), facings),
               choice_of("flag", "Gone once", &text("flag"), flags)
                  .with_tip("Once this flag is set the sign is gone (hidden items: the script sets it)"),
            ]);
         }
      }

      let fields = fields
         .into_iter()
         .map(|field| field.prefixed(FIELD_PREFIX))
         .collect();
      Element::section("event_form", "Chosen event", true, fields)
   }

   fn world_pane(&self) -> Element {
      let world = self.desk.world.file().data();
      let named = world.get("scripts").filter(|path| path.is_true()).map(plain);
      let scripts = match (named, &self.names) {
         (None, _) => "Scripts: none (events that run scripts need one)".to_string(),
         (Some(path), Err(problem)) => format!("Scripts: {path}\n{}", problem.message()),
         (Some(path), Ok(names)) => format!(
            "Scripts: {path}\n{} scripts, {} flags, {} variables",
            names.scripts.as_ref().map_or(0, |scripts| scripts.len()),
            names.flags.len(),
            names.variables.len()
         ),
      };
      let row = |(place, hook): (usize, &Json)| {
         let text = |key: &str| plain(hook.get(key).unwrap_or(&Json::Null));
         let phase = match hook.has("phase") {
            true => format!(", phase {}", text("phase")),
            false => String::new(),
         };
         let line = format!("{}: every {} steps{phase}", text("name"), text("period"));
         Row::new(place.to_string(), [line])
      };
      let hooks = events::step_hooks(&world).iter().enumerate().map(row).collect();
      let hook = self.hook.map(|hook| hook.to_string()).unwrap_or_default();
      Element::group(
         Control::Column,
         "world_pane",
         vec![
            Element::heading("world_title", "World"),
            Element::text("scripts", scripts),
            Element::button(
               SCRIPTS,
               "Scripts manifest...",
               "The scripts manifest (capsule.scripts/1) events take scripts, flags and variables from; the game's \
                project.json must name the same file",
            ),
            Element::text("hooks_title", "Step hooks (game code runs every period-th step)"),
            Element::rows("hooks", hook, hooks),
            buttons(
               "hook_buttons",
               [
                  (ADD_HOOK, "Add", ""),
                  ("remove_hook", "Remove", "Hook IDs after it shift down"),
               ],
            ),
         ],
      )
      .wide(WORLD_WIDTH)
   }

   /// Looks for what is wrong with the shown map, once for every change of the world.
   fn look(&mut self) {
      let key = format!("{:?}|{}", self.map.name, self.desk.world.revisions());

      if self.seen == key {
         return;
      }

      self.seen = key;
      self.doors = door_bindings::door_keys(&self.desk.world);
      let found = events::diagnostics(&self.desk.world, self.map.name.as_deref());
      self.problems = match found {
         Ok(found) => found
            .iter()
            .map(|finding| format!("{}: {}", finding.severity.text(), finding.message))
            .collect::<Vec<_>>()
            .join("\n"),
         Err(problem) => format!("error: {}", problem.message()),
      };
   }
}

impl Panel for EventsPanel {
   fn id(&self) -> &'static str {
      "events"
   }

   fn title(&self) -> &'static str {
      "Events"
   }

   fn desk(&self) -> &Desk {
      &self.desk
   }

   fn desk_mut(&mut self) -> &mut Desk {
      &mut self.desk
   }

   fn document(&self) -> Option<DocumentRef> {
      self.desk.last_edited().or_else(|| self.map_document())
   }

   fn shown(&mut self) {
      self.map.follow(&self.desk.game);
      self.refresh();
   }

   fn refresh(&mut self) {
      self.map.refresh(&self.desk.world);
      self.names = script_names::of(&self.desk.world);
      let cell = self.event().map(|(_, _, event)| {
         let at = event.entries("at");
         let part = |place: usize| at.get(place).and_then(Json::as_integer).unwrap_or_default();
         (part(0), part(1))
      });
      self.at = cell.unwrap_or(self.at);
      let hooks = events::step_hooks(&self.desk.world.file().data()).len();
      self.hook.take_if(|hook| *hook >= hooks);
      self.look();
   }

   fn form(&self) -> Element {
      let has_problems = !self.problems.is_empty();
      let problems = match has_problems {
         true => Element::problem("problems", &self.problems),
         false => Element::note("problems", "No event problems."),
      };
      let left = Element::group(
         Control::Column,
         "events_pane",
         vec![
            self.map_row(),
            self.event_list(),
            self.event_buttons(),
            self.event_form(),
            problems,
         ],
      )
      .growing();
      Element::group(Control::Split, "events_page", vec![left, self.world_pane()])
   }

   fn input(&mut self, id: &str, input: Input) {
      let text = input.text().unwrap_or_default();

      match id {
         "map" if !text.is_empty() && self.map.name.as_deref() != Some(text) => {
            self.map.choose(text, &self.desk.game);
            self.map.follows = false;
            self.chosen.clear();
         }
         FOLLOW => {
            self.map.follow_changed(&input, &self.desk.game);
         }
         "area" => self.change_area(text),
         "unpainted" => {
            let is_allowed = input.flag();
            self.change("Unpainted events", |map| {
               events::set_unpainted(map, is_allowed);
               Ok(())
            });
         }
         "events" => {
            let place = text.split_once(' ');
            let chosen = place.and_then(|(kind, index)| Some((Kind::named(kind)?, index.parse().ok()?)));

            if let (Some((kind, index)), Some(document)) = (chosen, self.map_document()) {
               let data = document.data();
               let event: Option<&Json> = events::events(&data, kind).get::<usize>(index);
               let at = event.and_then(|event| event.get("at")).cloned();
               self.chosen.choose(&self.map_name(), kind, index, at);
            }
         }
         "remove" => self.remove(),
         SCRIPTS => {
            let patterns = ["scripts.json", "*.json", "*"];
            self.desk.ask_file(SCRIPTS, "Scripts manifest", &patterns);
         }
         "hooks" => self.hook = text.parse().ok(),
         ADD_HOOK => self.desk.ask(Ask::form(
            ADD_HOOK,
            "Step hook",
            "OK",
            vec![
               Element::line("name", "Name (an identifier, e.g. step_counter):", ""),
               Element::number(
                  "period",
                  "Every how many steps (a power of two)?",
                  NEW_PERIOD,
                  1,
                  MAX_HOOK_PERIOD,
               ),
            ],
         )),
         "remove_hook" => {
            let hook = self.hook.and_then(|place| {
               let world = self.desk.world.file().data();
               let hook = events::step_hooks(&world).get(place)?;
               Some(hook.text("name")?.to_string())
            });
            match hook {
               Some(name) => {
                  self
                     .desk
                     .edit("Remove step hook", |world| events::remove_hook(world, &name));
               }
               None => self.desk.explain("Remove step hook", "step hook"),
            }
         }
         _ => {
            if let Some(kind) = id.strip_prefix(ADD_PREFIX).and_then(Kind::named) {
               self.add(kind);
            } else if let Some(field) = id.strip_prefix(FIELD_PREFIX) {
               self.field_input(field, &input);
            }
         }
      }
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      let file = self.desk.world.file().clone();

      match id {
         SCRIPTS => {
            if let Some(path) = answer.value("path").filter(|path| !path.is_empty()) {
               let world = Rc::clone(&self.desk.world);
               self.desk.step("Set scripts manifest", &file, || {
                  events::set_scripts(&world, Some(path))
               });
            }
         }
         ADD_HOOK => {
            let period = answer.value("period").and_then(|period| period.parse().ok());

            if let (Some(name), Some(period)) = (answer.name("name"), period) {
               self.desk.edit("Add step hook", |world| {
                  events::add_hook(world, name, period, None)
               });
            }
         }
         _ => {}
      }
   }
}

//! `capsule-studio events ...`: what the Events tab and the Events map tool do. An event is given by its map, its kind
//! and its number, as `show` lists them. A change is compiled before anything is saved.

use studio_core::compilers::event_compiler::EventKind;
use studio_core::documents::DocumentRef;
use studio_core::json::{Json, plain, repr_text};
use studio_core::map_contents::events;
use studio_core::worlds::{Severity, World, script_names};
use studio_core::{Outcome, refuse};

use super::common::{map_of, told_by, unless_left_out};
use super::world::{open, save_checked};
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a check that found errors.
const REFUSED: u8 = 1;

/// The fields events can have, in the order of their options, and whether each is a whole number.
const FIELDS: [(&str, bool); 13] = [
   ("elevation", true),
   ("to", false),
   ("warp", true),
   ("trigger", false),
   ("direction", false),
   ("transition", false),
   ("script", false),
   ("var", false),
   ("value", true),
   ("facing", false),
   ("flag", false),
   ("door", false),
   ("run", false),
];

/// A command without arguments of its own: its name, its help and what it does.
type Report = (&'static str, &'static str, fn(&Arguments) -> Outcome<u8>);

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("events", "Map events editor (extension studio.events)");
   group.commands_named("ACTION");
   let reports: [Report; 2] = [
      (
         "show",
         "list the world's scripts manifest, step hooks and every map's events",
         show,
      ),
      ("check", "report event problems; status 1 on errors", check),
   ];

   for (name, help, action) in reports {
      command(group, name, help, action)
         .argument("--map")
         .help("only this map");
   }

   register_changes(group);
   let area = command(
      group,
      "area",
      "show or set a map's area root (B-2; '-' for its own area)",
      area,
   );
   area.argument("map");
   area.argument("root").optional();
   command(
      group,
      "scripts",
      "show or set the world's scripts manifest ('-' removes it), with its names",
      scripts,
   )
   .argument("path")
   .optional()
   .help("relative to the world file");
   let add = command(group, "hook-add", "add a step hook", |given| {
      let (name, period) = (given.text("name"), given.whole("period"));
      edit_world(given, "Add step hook", |world| {
         events::add_hook(world, name, period, given.maybe_whole("phase"))
      })?;
      println!("step hook {name}: every {period} steps");
      Ok(DONE)
   });
   add.argument("name");
   add.argument("period").whole();
   add.argument("--phase").whole();
   command(group, "hook-remove", "remove a step hook", |given| {
      let name = given.text("name");
      edit_world(given, "Remove step hook", |world| {
         events::remove_hook(world, name)
      })?;
      println!("removed step hook {name}");
      Ok(DONE)
   })
   .argument("name");
   let unpainted = command(
      group,
      "unpainted",
      "show or set whether a map's events and objects may stand on unpainted cells",
      unpainted,
   );
   unpainted.argument("map");
   unpainted.argument("value").optional().help("on or off");
}

fn register_changes(group: &mut Parser) {
   let add = command(group, "add", "add a warp, trigger or sign on a cell", add);
   event_arguments(add, &["x", "y"]);
   field_options(add);
   let set = command(group, "set", "change an event's fields", set);
   event_arguments(set, &["index"]);
   field_options(set);
   let shift = command(group, "move", "move an event to another cell", shift);
   event_arguments(shift, &["index", "x", "y"]);
   let remove = command(
      group,
      "remove",
      "remove an event (warps after it are renumbered everywhere)",
      remove,
   );
   event_arguments(remove, &["index"]);
}

/// Adds a command about a world.
fn command<'p>(
   group: &'p mut Parser,
   name: &str,
   help: &str,
   action: impl Fn(&Arguments) -> Outcome<u8> + 'static,
) -> &'p mut Parser {
   let command = group.command(name, help);
   command.argument("world").help("world.json");
   command.run(told_by("events", action));
   command
}

fn event_arguments(command: &mut Parser, numbers: &[&str]) {
   command.argument("map");
   command
      .argument("kind")
      .choices(EventKind::ALL.map(EventKind::word));

   for number in numbers {
      command.argument(number).whole();
   }
}

fn field_options(command: &mut Parser) {
   for (field, _) in FIELDS {
      let option = command.argument(&format!("--{field}"));
      option.help(format!("{field} ('-' removes it)"));

      // The help calls the word of this one by the name the Python editor has for it.
      if field == "run" {
         option.dest("run_mode");
      }
   }
}

fn kind_of(given: &Arguments) -> Outcome<EventKind> {
   match EventKind::named(given.text("kind")) {
      Some(kind) => Ok(kind),
      None => refuse!("unknown event kind {}", repr_text(given.text("kind"))),
   }
}

/// The fields given; "-" takes one off.
fn fields_of(given: &Arguments, kind: EventKind) -> Outcome<Vec<(&'static str, Option<Json>)>> {
   let mut fields = Vec::new();

   for (field, is_number) in FIELDS {
      let name = if field == "run" { "run_mode" } else { field };
      let Some(text) = given.maybe(name) else {
         continue;
      };

      if !kind.fields().contains(&field) {
         refuse!("a {} has no --{field}", kind.word());
      }

      let value = match unless_left_out(text) {
         None => None,
         Some(text) if !is_number => Some(text.into()),
         Some(text) => match whole_number(text) {
            Some(number) => Some(number.into()),
            None => refuse!("--{field} needs a number, got {}", repr_text(text)),
         },
      };
      fields.push((field, value));
   }

   Ok(fields)
}

/// Changes a map and saves the world.
fn edit_map<T>(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json, EventKind) -> Outcome<T>,
) -> Outcome<(DocumentRef, T)> {
   let world = open(given)?;
   let document = map_of(&world, given.text("map"))?;
   let kind = kind_of(given)?;
   let result = document.edit(label, |map| change(map, kind))?;
   save_checked(&world)?;
   Ok((document, result))
}

/// Changes the world file and saves the world.
fn edit_world(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<()> {
   let world = open(given)?;
   world.file().edit(label, change)?;
   save_checked(&world)
}

/// The world's own line about its scripts manifest.
fn scripts_line(world: &World) -> String {
   let named = world.file().data().get("scripts").map(plain);
   format!("scripts: {}", named.unwrap_or("(none)".to_string()))
}

// -- commands ---------------------------------------------------------------------------------------------------------

fn show(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   println!("{}", scripts_line(&world));

   for hook in events::step_hooks(&world.file().data()) {
      let text = |key: &str| plain(hook.get(key).unwrap_or(&Json::Null));
      let phase = match hook.get("phase") {
         Some(phase) => format!(", phase {}", plain(phase)),
         None => String::new(),
      };
      println!(
         "step hook {}: every {} steps{phase}",
         text("name"),
         text("period")
      );
   }

   let only = given.maybe("map").filter(|map| !map.is_empty());
   let maps = only.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);

   for name in maps {
      let document = map_of(&world, &name)?;
      let data = document.data();
      let area = events::area(&data, &name);
      let of_area = match area == name {
         true => String::new(),
         false => format!(" (area {area})"),
      };
      println!("{name}{of_area}");

      for listed in events::all(&data) {
         let at = listed.event.entries("at");
         let part = |place: usize| at.get(place).map_or("?".to_string(), plain);
         println!(
            "  {} {} at {},{}: {}",
            listed.kind.word(),
            listed.index,
            part(0),
            part(1),
            events::describe(listed.kind, listed.event)
         );
      }
   }

   Ok(DONE)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let only = given.maybe("map").filter(|map| !map.is_empty());
   let mut status = DONE;

   for finding in events::diagnostics(&world, only)? {
      println!("{}: {}", finding.severity.text(), finding.message);

      if finding.severity == Severity::Error {
         status = REFUSED;
      }
   }

   if status == DONE {
      println!("events compile");
   }

   Ok(status)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let (x, y) = (given.whole("x"), given.whole("y"));
   let (_, index) = edit_map(given, "Add event", |map, kind| {
      events::add(map, kind, x, y, &fields_of(given, kind)?)
   })?;
   println!("{}: {} {index} at {x},{y}", given.text("map"), given.text("kind"));
   Ok(DONE)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let index = given.whole("index");
   let (document, kind) = edit_map(given, "Change event", |map, kind| {
      events::set(map, kind, index, &fields_of(given, kind)?)?;
      Ok(kind)
   })?;
   let data = document.data();
   let event = usize::try_from(index)
      .ok()
      .and_then(|index| events::events(&data, kind).get(index));
   println!(
      "{}: {} {index}: {}",
      given.text("map"),
      kind.word(),
      event.map_or(String::new(), |event| events::describe(kind, event))
   );
   Ok(DONE)
}

fn shift(given: &Arguments) -> Outcome<u8> {
   let (index, x, y) = (given.whole("index"), given.whole("x"), given.whole("y"));
   edit_map(given, "Move event", |map, kind| {
      events::shift(map, kind, index, x, y)
   })?;
   println!(
      "{}: {} {index} now at {x},{y}",
      given.text("map"),
      given.text("kind")
   );
   Ok(DONE)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let (map, index) = (given.text("map"), given.whole("index"));
   map_of(&world, map)?;
   events::remove(&world, map, kind_of(given)?, index)?;
   save_checked(&world)?;
   println!("{map}: removed {} {index}", given.text("kind"));
   Ok(DONE)
}

fn area(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let map = given.text("map");
   let document = map_of(&world, map)?;

   if let Some(root) = given.maybe("root") {
      document.edit("Set area", |data| {
         events::set_area(data, map, unless_left_out(root));
         Ok(())
      })?;
      save_checked(&world)?;
   }

   println!("{map}: area {}", events::area(&document.data(), map));
   Ok(DONE)
}

fn scripts(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;

   if let Some(path) = given.maybe("path") {
      events::set_scripts(&world, unless_left_out(path))?;
      save_checked(&world)?;
   }

   println!("{}", scripts_line(&world));

   match script_names::of(&world) {
      Err(problem) => println!("  {}", problem.message()),
      Ok(names) => {
         let or_none = |names: Vec<String>| match names.is_empty() {
            true => "-".to_string(),
            false => names.join(", "),
         };
         let scripts = names
            .scripts
            .as_ref()
            .map(script_names::in_order)
            .unwrap_or_default();
         println!("  scripts: {}", or_none(scripts));
         println!("  flags: {}", or_none(script_names::in_order(&names.flags)));
         let mut variables: Vec<_> = names.variables.iter().collect();
         variables.sort_by_key(|(_, variable)| variable.id);
         let ranges = variables
            .iter()
            .map(|(name, variable)| format!("{name} {}..{}", variable.lowest, variable.highest));
         println!("  variables: {}", or_none(ranges.collect()));
      }
   }

   Ok(DONE)
}

fn unpainted(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let map = given.text("map");
   let document = map_of(&world, map)?;

   if let Some(value) = given.maybe("value") {
      if !["on", "off"].contains(&value) {
         refuse!("unpainted needs on or off, got {}", repr_text(value));
      }

      document.edit("Unpainted events", |data| {
         events::set_unpainted(data, value == "on");
         Ok(())
      })?;
      save_checked(&world)?;
   }

   let data = document.data();
   let is_allowed = data.get("unpainted_events").is_some_and(Json::is_true);
   println!(
      "{map}: events and objects {} stand on unpainted cells",
      if is_allowed { "may" } else { "may not" }
   );
   Ok(DONE)
}

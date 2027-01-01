//! `capsule-studio objects ...`: what the Objects tab and the Objects map tool do. An object is given by its map and
//! its local ID or name, a page by its number, as `show` lists them. A change is compiled before anything is saved.

use studio_core::documents::DocumentRef;
use studio_core::json::{self, Json, plain, repr_text};
use studio_core::map_contents::{events, objects};
use studio_core::python_text::{lines, plain_line_ends};
use studio_core::worlds::{Severity, World};
use studio_core::{Outcome, refuse};

use super::common::{map_of, told_by, unless_left_out};
use super::world::{open, save_checked};
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a check that found errors.
const REFUSED: u8 = 1;

/// How an option's text is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
   Whole,
   Text,
   /// "X,Y".
   Range,
   /// On or off.
   Switch,
   /// Self switches: "A,B".
   Letters,
   /// A movement's settings.
   Object,
}

/// An option: its name, the field it sets and how its text is read.
type FieldOption = (&'static str, &'static str, Form);

const OBJECT_OPTIONS: [FieldOption; 15] = [
   ("--elevation", "elevation", Form::Whole),
   ("--sprite", "sprite", Form::Text),
   ("--facing", "facing", Form::Text),
   ("--movement", "movement", Form::Text),
   ("--range", "range", Form::Range),
   ("--speed", "speed", Form::Whole),
   ("--frequency", "frequency", Form::Whole),
   ("--script", "script", Form::Text),
   ("--trigger", "trigger", Form::Text),
   ("--flag", "flag", Form::Text),
   ("--self-switches", "self_switches", Form::Switch),
   ("--sight", "sight", Form::Whole),
   ("--until", "until", Form::Text),
   ("--kind", "kind", Form::Text),
   ("--args", "movement_args", Form::Object),
];

const PAGE_OPTIONS: [FieldOption; 10] = [
   ("--sprite", "sprite", Form::Text),
   ("--facing", "facing", Form::Text),
   ("--movement", "movement", Form::Text),
   ("--range", "range", Form::Range),
   ("--speed", "speed", Form::Whole),
   ("--frequency", "frequency", Form::Whole),
   ("--script", "script", Form::Text),
   ("--trigger", "trigger", Form::Text),
   ("--hidden", "hidden", Form::Switch),
   ("--args", "movement_args", Form::Object),
];

/// The options for a page's conditions.
const WHEN_OPTIONS: [FieldOption; 5] = [
   ("--when-flag", "flag", Form::Text),
   ("--when-var", "var", Form::Text),
   ("--when-value", "value", Form::Whole),
   ("--when-equal", "equal", Form::Switch),
   ("--when-self", "self", Form::Letters),
];

/// Stands before the conditions' names where the command reads them.
const WHEN_PREFIX: &str = "when_";

/// Fields with their new values; nothing takes one off.
type Fields = Vec<(&'static str, Option<Json>)>;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("objects", "Map objects editor (extension studio.objects)");
   group.commands_named("ACTION");
   register_maps(group);
   register_objects(group);
   register_pages(group);
   register_movement(group);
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
   command.run(told_by("objects", action));
   command
}

fn register_maps(group: &mut Parser) {
   let view = command(
      group,
      "view",
      "show or set a map's object view: LEFT RIGHT UP DOWN cells around the player (- removes it)",
      view,
   );
   view.argument("map");
   view.argument("sides").any();
   let stacked = command(
      group,
      "stacked",
      "show or set whether a map's objects may share a cell",
      stacked,
   );
   stacked.argument("map");
   stacked.argument("value").optional().help("on or off");
   command(
      group,
      "show",
      "list every map's objects, their routes and pages",
      show,
   )
   .argument("--map")
   .help("only this map");
   command(
      group,
      "check",
      "report object problems; status 1 on errors",
      check,
   )
   .argument("--map")
   .help("only this map");
}

/// The arguments that give an object.
fn object_arguments(command: &mut Parser) {
   command.argument("map");
   command.argument("object").help("local ID or name");
}

fn whole_arguments(command: &mut Parser, names: &[&str]) {
   for name in names {
      command.argument(name).whole();
   }
}

fn field_options(command: &mut Parser, options: &[FieldOption]) {
   for (option, field, form) in options {
      let hint = match form {
         Form::Range => "; X,Y",
         Form::Switch => "; on or off",
         _ => "",
      };
      command
         .argument(option)
         .dest(field)
         .help(format!("{field} ('-' removes it{hint})"));
   }
}

fn condition_options(command: &mut Parser) {
   for (option, field, form) in WHEN_OPTIONS {
      let hint = match form {
         Form::Switch => "; on or off",
         Form::Letters => "; e.g. A or A,B",
         _ => "",
      };
      command
         .argument(option)
         .dest(&format!("{WHEN_PREFIX}{field}"))
         .help(format!("condition {field} ('-' removes it{hint})"));
   }
}

fn page_option(command: &mut Parser) {
   command
      .argument("--page")
      .whole()
      .help("a page of the object instead of the object itself");
}

fn register_objects(group: &mut Parser) {
   let add = command(group, "add", "add an object on a cell", add);
   add.argument("map");
   whole_arguments(add, &["x", "y"]);
   add.argument("--name");
   field_options(add, &OBJECT_OPTIONS);
   let set = command(
      group,
      "set",
      "change an object's fields (--sight 0 or - makes it no spotter; --until FLAG ends its watch)",
      |given| {
         let changed = Change::run(given, "Change object", |map, index| {
            objects::set(map, index, &fields_of(given, &OBJECT_OPTIONS, "")?)
         })?;
         let data = changed.document.data();
         let line = objects::describe(objects::object(&data, changed.index)?);
         println!("{}: object {}: {line}", given.text("map"), changed.index);
         Ok(DONE)
      },
   );
   object_arguments(set);
   field_options(set, &OBJECT_OPTIONS);
   let shift = command(group, "move", "move an object to another cell", |given| {
      let (x, y) = (given.whole("x"), given.whole("y"));
      let changed = Change::run(given, "Move object", |map, index| {
         objects::shift(map, index, x, y)
      })?;
      println!("{}: object {} now at {x},{y}", given.text("map"), changed.index);
      Ok(DONE)
   });
   object_arguments(shift);
   whole_arguments(shift, &["x", "y"]);
   let rename = command(
      group,
      "rename",
      "rename an object (its world_ids.h name follows)",
      |given| {
         let name = given.text("name");
         let changed = Change::run(given, "Rename object", |map, index| {
            objects::rename(map, index, name)
         })?;
         println!("{}: object {} is now {name}", given.text("map"), changed.index);
         Ok(DONE)
      },
   );
   object_arguments(rename);
   rename.argument("name");
   object_arguments(command(
      group,
      "remove",
      "remove an object (the local IDs after it move down)",
      |given| {
         let changed = Change::run(given, "Remove object", objects::remove)?;
         let (index, moved) = (changed.index, changed.result);
         println!("{}: removed object {index}", given.text("map"));

         if !moved.is_empty() {
            println!(
               "  local IDs {}-{} moved down by one ({}); scripts naming them by number must follow",
               index + 1,
               index + moved.len() as i64,
               moved.join(", ")
            );
         }

         Ok(DONE)
      },
   ));
}

fn register_pages(group: &mut Parser) {
   let add = command(
      group,
      "page-add",
      "add an event page (conditions --when-*; the last page that holds applies)",
      |given| {
         let mut conditions = fields_of(given, &WHEN_OPTIONS, WHEN_PREFIX)?;
         conditions.retain(|(_, value)| value.is_some());
         let changed = Change::run(given, "Add page", |map, index| {
            objects::add_page(map, index, &conditions, &fields_of(given, &PAGE_OPTIONS, "")?)
         })?;
         changed.tell_page(given, changed.result as i64)
      },
   );
   object_arguments(add);
   condition_options(add);
   field_options(add, &PAGE_OPTIONS);
   let set = command(
      group,
      "page-set",
      "change a page's conditions and fields ('-' removes one: the object's value applies)",
      |given| {
         let page = given.whole("index");
         let conditions = fields_of(given, &WHEN_OPTIONS, WHEN_PREFIX)?;
         let conditions = (!conditions.is_empty()).then_some(conditions.as_slice());
         let changed = Change::run(given, "Change page", |map, index| {
            objects::set_page(
               map,
               index,
               page,
               conditions,
               &fields_of(given, &PAGE_OPTIONS, "")?,
            )
         })?;
         changed.tell_page(given, page)
      },
   );
   object_arguments(set);
   whole_arguments(set, &["index"]);
   condition_options(set);
   field_options(set, &PAGE_OPTIONS);
   let shift = command(
      group,
      "page-move",
      "move a page to another place (later pages win)",
      |given| {
         let (page, to) = (given.whole("index"), given.whole("to"));
         let changed = Change::run(given, "Move page", |map, index| {
            objects::move_page(map, index, page, to)
         })?;
         changed.tell_page(given, to)
      },
   );
   object_arguments(shift);
   whole_arguments(shift, &["index", "to"]);
   let remove = command(group, "page-remove", "remove a page", |given| {
      let page = given.whole("index");
      let changed = Change::run(given, "Remove page", |map, index| {
         objects::remove_page(map, index, page)
      })?;
      println!(
         "{}: object {}: removed page {page}",
         given.text("map"),
         changed.index
      );
      Ok(DONE)
   });
   object_arguments(remove);
   whole_arguments(remove, &["index"]);
}

fn register_movement(group: &mut Parser) {
   let set = command(
      group,
      "route-set",
      "give an object (or --page) a move route; its movement becomes custom",
      set_route,
   );
   object_arguments(set);
   set.argument("steps")
      .any()
      .help("steps, one argument each ('left 2')");
   set.argument("--file").help("a text file of steps, one per line");
   page_option(set);
   let switches = [
      ("--once", "repeat", false, "do not start over at the end"),
      ("--repeat", "repeat", true, "start over at the end"),
      ("--skip", "skip", true, "skip blocked steps"),
      ("--wait", "skip", false, "wait at blocked steps"),
   ];

   for (option, dest, sets, help) in switches {
      set.argument(option).maybe_flag(sets).dest(dest).help(help);
   }

   let clear = command(
      group,
      "route-clear",
      "remove a move route (a custom movement becomes static)",
      |given| {
         let page = given.maybe_whole("page");
         let changed = Change::run(given, "Remove route", |map, index| {
            objects::set_route(map, index, page, None)
         })?;
         println!("{}: {}: no route", given.text("map"), changed.place(page));
         Ok(DONE)
      },
   );
   object_arguments(clear);
   page_option(clear);
   let option = command(
      group,
      "option",
      "set a movement option on or off ('-': the default)",
      set_option,
   );
   object_arguments(option);
   option
      .argument("option")
      .choices(objects::OPTIONS.map(|(option, _)| option));
   option.argument("value").help("on, off or -");
   page_option(option);
}

// -- reading arguments ------------------------------------------------------------------------------------------------

/// One option's value.
fn value_of(option: &str, form: Form, text: &str) -> Outcome<Json> {
   match form {
      Form::Text => Ok(text.into()),
      Form::Whole => match whole_number(text) {
         Some(number) => Ok(number.into()),
         None => refuse!("{option} needs a number, got {}", repr_text(text)),
      },
      Form::Range => {
         let pair = text.split_once(',');
         let pair = pair.and_then(|(x, y)| Some([whole_number(x)?, whole_number(y)?]));
         match pair {
            Some(pair) => Ok(Json::array(pair)),
            None => refuse!("{option} needs X,Y, got {}", repr_text(text)),
         }
      }
      Form::Switch => switch_of(option, text).map(Json::from),
      Form::Letters => {
         let letters = text
            .split(',')
            .map(|letter| studio_core::python_text::stripped(letter).to_uppercase());
         Ok(Json::array(letters.filter(|letter| !letter.is_empty())))
      }
      Form::Object => match json::parse(text) {
         Ok(value) => Ok(value),
         Err(_) => refuse!(
            "{option} needs a JSON object, e.g. '{{\"pace\": \"jog\"}}', got {}",
            repr_text(text)
         ),
      },
   }
}

fn switch_of(option: &str, text: &str) -> Outcome<bool> {
   match text.to_lowercase().as_str() {
      "on" | "yes" | "true" | "1" => Ok(true),
      "off" | "no" | "false" | "0" => Ok(false),
      _ => refuse!("{option} needs on or off, got {}", repr_text(text)),
   }
}

/// The fields given; "-" takes one off.
fn fields_of(given: &Arguments, options: &[FieldOption], prefix: &str) -> Outcome<Fields> {
   let given = options.iter().filter_map(|(option, field, form)| {
      Some((option, *field, *form, given.maybe(&format!("{prefix}{field}"))?))
   });
   given
      .map(|(option, field, form, text)| {
         let value = unless_left_out(text).map(|text| value_of(option, form, text));
         Ok((field, value.transpose()?))
      })
      .collect()
}

/// The local ID a command gives, by a number or a name.
fn index_of(map: &Json, given: &str) -> Outcome<i64> {
   let is_number = !given.is_empty() && given.chars().all(char::is_numeric);
   let Some(index) = whole_number(given).filter(|_| is_number) else {
      return Ok(objects::index_of(map, given)? as i64);
   };
   let count = objects::objects(map).len();

   if index >= count as i64 {
      refuse!("no object {index} (the map has {count})");
   }

   Ok(index)
}

/// A change of an object that was made and saved.
struct Change<T> {
   _world: World,
   document: DocumentRef,
   index: i64,
   result: T,
}

impl<T> Change<T> {
   /// Changes the object a command gives, and saves the world.
   fn run(
      given: &Arguments,
      label: &str,
      change: impl FnOnce(&mut Json, i64) -> Outcome<T>,
   ) -> Outcome<Self> {
      let world = open(given)?;
      let document = map_of(&world, given.text("map"))?;
      let index = index_of(&document.data(), given.text("object"))?;
      let result = document.edit(label, |map| change(map, index))?;
      save_checked(&world)?;
      Ok(Self {
         _world: world,
         document,
         index,
         result,
      })
   }

   /// The object, or its page, in messages.
   fn place(&self, page: Option<i64>) -> String {
      match page {
         Some(page) => format!("object {} page {page}", self.index),
         None => format!("object {}", self.index),
      }
   }

   fn tell_page(&self, given: &Arguments, page: i64) -> Outcome<u8> {
      let data = self.document.data();
      let line = objects::describe_page(objects::target(&data, self.index, Some(page))?);
      println!("{}: {}: {line}", given.text("map"), self.place(Some(page)));
      Ok(DONE)
   }
}

// -- commands ---------------------------------------------------------------------------------------------------------

/// A route's steps in one line.
fn route_text(target: &Json) -> String {
   let Some(route) = target.get("route").filter(|route| route.as_object().is_some()) else {
      return String::new();
   };
   let steps: Vec<String> = route.entries("steps").iter().map(plain).collect();
   let mut words = Vec::new();

   if route.get("repeat").and_then(Json::as_bool) == Some(false) {
      words.push("once");
   }

   if route.get("skip").is_some_and(Json::is_true) {
      words.push("skip blocked");
   }

   match words.is_empty() {
      true => steps.join("; "),
      false => format!("{} ({})", steps.join("; "), words.join(", ")),
   }
}

fn show(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let only = given.maybe("map").filter(|map| !map.is_empty());
   let maps = only.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);

   for name in maps {
      let document = map_of(&world, &name)?;
      let data = document.data();

      if objects::objects(&data).is_empty() && only.is_none() {
         continue;
      }

      println!("{name}");

      for (index, object) in objects::objects(&data).iter().enumerate() {
         let at = object.entries("at");
         let part = |place: usize| at.get(place).map_or("?".to_string(), plain);
         println!(
            "  object {index} {} at {},{}: {}",
            plain(object.get("name").unwrap_or(&Json::Null)),
            part(0),
            part(1),
            objects::describe(object)
         );
         tell_route("    ", object);

         for (number, page) in object.entries("pages").iter().enumerate() {
            let is_page = page.as_object().is_some();
            let line = if is_page {
               objects::describe_page(page)
            } else {
               "?".to_string()
            };
            println!("    page {number}: {line}");
            tell_route("      ", page);
         }
      }
   }

   Ok(DONE)
}

fn tell_route(margin: &str, target: &Json) {
   let route = route_text(target);

   if !route.is_empty() {
      println!("{margin}route: {route}");
   }
}

fn check(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let only = given.maybe("map").filter(|map| !map.is_empty());
   let result = events::check(&world);

   if let Err(problem) = &result {
      println!("error: {}", problem.message());
   }

   for finding in objects::diagnostics(&world, only)? {
      if finding.severity != Severity::Error {
         println!("{}: {}", finding.severity.text(), finding.message);
      }
   }

   if result.is_err() {
      return Ok(REFUSED);
   }

   println!("objects compile");
   Ok(DONE)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let document = map_of(&world, given.text("map"))?;
   let (x, y) = (given.whole("x"), given.whole("y"));
   let index = document.edit("Add object", |map| {
      let fields = fields_of(given, &OBJECT_OPTIONS, "")?;
      objects::add(map, x, y, given.maybe("name"), &fields)
   })?;
   save_checked(&world)?;
   let data = document.data();
   let name = objects::object(&data, index as i64)?.get("name").map(plain);
   println!(
      "{}: object {index} {} at {x},{y}",
      given.text("map"),
      name.unwrap_or_default()
   );
   Ok(DONE)
}

fn set_route(given: &Arguments) -> Outcome<u8> {
   let page = given.maybe_whole("page");
   let mut steps = given.list("steps");
   let world = open(given)?;
   index_of(&map_of(&world, given.text("map"))?.data(), given.text("object"))?;

   if let Some(file) = given.maybe("file").filter(|file| !file.is_empty()) {
      let text = match super::common::read_file(file) {
         Ok(text) => text,
         Err(problem) => refuse!("cannot read {file}: {}", problem.message()),
      };
      steps.extend(lines(&plain_line_ends(&text)).into_iter().map(str::to_string));
      steps = objects::route_steps(&Json::array(steps))?;
   }

   if steps.is_empty() {
      refuse!("give the route's steps (one argument each, e.g. 'left 2' 'wait 30'), or --file");
   }

   let route = objects::RouteChange {
      steps,
      repeats: given.maybe_flag("repeat"),
      skips: given.maybe_flag("skip"),
   };
   let changed = Change::run(given, "Set route", |map, index| {
      objects::set_route(map, index, page, Some(&route))
   })?;
   let data = changed.document.data();
   println!(
      "{}: {} route: {}",
      given.text("map"),
      changed.place(page),
      route_text(objects::target(&data, changed.index, page)?)
   );
   Ok(DONE)
}

fn set_option(given: &Arguments) -> Outcome<u8> {
   let page = given.maybe_whole("page");
   let changed = Change::run(given, "Change option", |map, index| {
      let value = unless_left_out(given.text("value"));
      let value = value.map(|value| switch_of("value", value)).transpose()?;
      objects::set_option(map, index, page, given.text("option"), value)
   })?;
   let data = changed.document.data();
   let options = objects::target(&data, changed.index, page)?.get("options");
   let options = options.and_then(Json::as_object).into_iter().flatten();
   let shown: Vec<String> = options
      .map(|(option, value)| format!("{option} {}", if value.is_true() { "on" } else { "off" }))
      .collect();
   let shown = match shown.is_empty() {
      true => "defaults".to_string(),
      false => shown.join(", "),
   };
   println!("{}: {} options: {shown}", given.text("map"), changed.place(page));
   Ok(DONE)
}

fn view(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let document = map_of(&world, given.text("map"))?;
   let sides = given.list("sides");

   if !sides.is_empty() {
      let view = match sides.as_slice() {
         [none] if none == "-" => None,
         sides => Some(
            sides
               .iter()
               .map(|side| Ok(value_of("view", Form::Whole, side)?.as_integer().unwrap_or(-1)))
               .collect::<Outcome<Vec<i64>>>()?,
         ),
      };
      document.edit("Object view", |map| objects::set_view(map, view.as_deref()))?;
      save_checked(&world)?;
   }

   let data = document.data();
   let shown = match data.list("object_view") {
      None => "every object spawns at entry".to_string(),
      Some(view) => {
         let sides = view.iter().zip(objects::VIEW_SIDES);
         let sides = sides.map(|(cells, side)| format!("{} {side}", plain(cells)));
         format!("objects spawn within {}", sides.collect::<Vec<_>>().join(", "))
      }
   };
   println!(
      "{}: {shown} (at most {} objects)",
      given.text("map"),
      objects::most_objects(&data)
   );
   Ok(DONE)
}

fn stacked(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let document = map_of(&world, given.text("map"))?;

   if let Some(value) = given.maybe("value") {
      document.edit("Stacked objects", |map| {
         objects::set_stacked(map, switch_of("stacked", value)?);
         Ok(())
      })?;
      save_checked(&world)?;
   }

   let is_allowed = document.data().get("stacked_objects").is_some_and(Json::is_true);
   println!(
      "{}: objects {} share a cell",
      given.text("map"),
      if is_allowed { "may" } else { "may not" }
   );
   Ok(DONE)
}

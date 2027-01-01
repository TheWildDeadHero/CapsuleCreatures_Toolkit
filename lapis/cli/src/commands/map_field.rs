//! `capsule-studio map-field ...`: the names, darkness, fades and flights of a world, and what its maps say to them.

use studio_core::compilers::event_compiler::DIRECTIONS;
use studio_core::compilers::world::rules::FlightPoint;
use studio_core::json::{Json, repr_text};
use studio_core::python_text::whole_number;
use studio_core::worlds::World;
use studio_core::worlds::field::names::{self, NameList};
use studio_core::worlds::field::{darkness, fade_rules, field_lines, flight_points, map_traits};
use studio_core::{Outcome, refuse};

use super::field_rules::{self, finish, step};
use super::world::open;
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// The base command line numbers are written in.
const DECIMAL: u32 = 10;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "map-field",
      "a world's object kinds, map tags, map kinds, flight points; maps' darkness / tags / escape points / kinds",
   );
   group.argument("world").help("world.json");
   group.commands_named("ACTION");
   group.command("list", "everything").run(|given| {
      field_lines(&open(given)?)
         .iter()
         .for_each(|line| println!("{line}"));
      Ok(DONE)
   });
   register_names(group);
   register_flights(group);
   register_darkness(group);
   register_rules(group);

   let command = group.command("map", "a map's darkness, tags, escape point or kind");
   command.argument("map");
   command
      .argument("key")
      .choices(["darkness", "tags", "escape", "kind"]);
   command.argument("value").optional().default("");
   command.run(set_map);
}

fn register_names(group: &mut Parser) {
   let words = [
      ("kind", NameList::ObjectKinds),
      ("tag", NameList::MapTags),
      ("map-kind", NameList::MapKinds),
   ];

   for (word, list) in words {
      let command = group.command(word, format!("the world's {}", list.key()));
      command.argument("op").choices(["add", "remove", "rename"]);
      command.argument("name");
      command.argument("new").optional();
      command.run(move |given| change_names(given, list));
   }
}

fn change_names(given: &Arguments, list: NameList) -> Outcome<u8> {
   let (operation, name) = (given.text("op"), given.text("name"));
   let new = given.maybe("new").filter(|new| !new.is_empty());

   if operation == "rename" && new.is_none() {
      refuse!("rename OLD NEW");
   }

   edit(
      given,
      &format!("{operation} {}", list.key()),
      |world| match operation {
         "add" => world
            .file()
            .edit("Add", |data| names::add(data, list, name))
            .map(|()| Vec::new()),
         "remove" => names::remove(world, list, name).map(|()| Vec::new()),
         _ => names::rename(world, list, name, new.unwrap_or_default()),
      },
   )
}

fn register_flights(group: &mut Parser) {
   let flights = group.command("flight", "the world's flight points");
   flights.commands_named("OP");
   let command = flights.command("add", "");
   command.argument("name");
   command.argument("map");
   command.argument("x").whole();
   command.argument("y").whole();
   command.argument("--label");
   command
      .argument("--facing")
      .choices(DIRECTIONS)
      .default(flight_points::DEFAULT_FACING);
   command.run(|given| {
      let facing = given.text("facing");
      let point = FlightPoint {
         name: given.text("name").to_string(),
         label: given.maybe("label").unwrap_or_default().to_string(),
         map: given.text("map").to_string(),
         x: given.whole("x"),
         y: given.whole("y"),
         facing: DIRECTIONS.iter().position(|known| *known == facing).unwrap_or(0),
      };
      edit_file(given, "Add flight point", |data| flight_points::add(data, &point))
   });

   let command = flights.command("set", "");
   command.argument("name");
   command.argument("key").choices(flight_points::FIELDS);
   command.argument("value");
   command.run(|given| {
      let (key, text) = (given.text("key"), given.text("value"));
      let value: Json = match key {
         "x" | "y" => {
            let number = whole_number(text, DECIMAL).and_then(|number| i64::try_from(number).ok());
            let Some(number) = number else {
               refuse!("{key}: a number (got {})", repr_text(text));
            };
            number.into()
         }
         _ => text.into(),
      };
      edit_file(given, "Flight point", |data| {
         flight_points::set(data, given.text("name"), key, value)
      })
   });

   let command = flights.command("remove", "");
   command.argument("name");
   command.run(|given| {
      edit_file(given, "Remove flight point", |data| {
         flight_points::remove(data, given.text("name"))
      })
   });
}

fn register_darkness(group: &mut Parser) {
   let levels = group.command("darkness", "the world's darkness levels");
   levels.commands_named("OP");
   levels.command("list", "").run(|given| {
      let world = open(given)?;
      let data = world.file().data();

      for (i, level) in darkness::levels(&data).iter().enumerate() {
         println!("{}: lit {} brightness {}", i + 1, level.lit, level.brightness);
      }

      if darkness::are_default(&data) {
         println!("(the engine's defaults: the world states none)");
      }

      Ok(DONE)
   });

   let command = levels.command("add", "a darkest level after the others");
   command
      .argument("lit")
      .whole()
      .help("the lit box's half size, pixels");
   command
      .argument("brightness")
      .whole()
      .help("how dark the rest goes (0-16)");
   command.run(|given| {
      edit_file(given, "Add darkness level", |data| {
         darkness::add(data, given.whole("lit"), given.whole("brightness"))
      })
   });
   levels
      .command("remove", "the darkest level (refused while a map is that dark)")
      .run(|given| {
         edit(given, "Remove darkness level", |world| {
            darkness::remove_darkest(world).map(|()| Vec::new())
         })
      });

   let command = levels.command("set", "");
   command.argument("level").whole();
   command.argument("key").choices(darkness::FIELDS);
   command.argument("value").whole();
   command.run(|given| {
      edit_file(given, "Darkness level", |data| {
         darkness::set(
            data,
            given.whole("level"),
            given.text("key"),
            given.whole("value"),
         )
      })
   });
}

fn register_rules(group: &mut Parser) {
   let rules = group.command("rule", "the world's fade rules (D-36 §3.2 F2)");
   rules.commands_named("OP");
   rules
      .command("add", "any kind to any kind, white out and in")
      .run(|given| edit_file(given, "Add fade rule", |data| fade_rules::add(data).map(drop)));

   let command = rules.command("set", "");
   command.argument("number").whole();
   command
      .argument("key")
      .choices(fade_rules::SIDES.into_iter().chain(fade_rules::COLORS));
   command.argument("value").optional().default("");
   command.run(|given| {
      let value = Some(given.text("value")).filter(|value| !value.is_empty());
      edit_file(given, "Set fade rule", |data| {
         fade_rules::set(data, rule(given), given.text("key"), value)
      })
   });

   let command = rules.command("remove", "");
   command.argument("number").whole();
   command.run(|given| {
      edit_file(given, "Remove fade rule", |data| {
         fade_rules::remove(data, rule(given))
      })
   });

   let command = rules.command("move", "");
   command.argument("number").whole();
   command.argument("direction").choices(field_rules::DIRECTIONS);
   command.run(|given| {
      edit_file(given, "Move fade rule", |data| {
         fade_rules::shift(data, rule(given), step(given)).map(drop)
      })
   });
}

/// The place of the rule a command names, which counts from 1.
fn rule(given: &Arguments) -> i64 {
   given.whole("number").saturating_sub(1)
}

/// Prints what the battle data followed after a save.
fn save(world: &World, followed: &[String]) -> Outcome<u8> {
   let status = finish(world, followed)?;
   let battle = world.followed_battle();

   if status == DONE && !battle.is_empty() {
      println!("battle: {}", battle.join(", "));
   }

   Ok(status)
}

fn edit(given: &Arguments, label: &str, change: impl FnOnce(&World) -> Outcome<Vec<String>>) -> Outcome<u8> {
   let world = open(given)?;
   let followed = world.file().step(label, || change(&world))?;
   save(&world, &followed)
}

fn edit_file(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   edit(given, label, |world| {
      world.file().edit(label, change)?;
      Ok(Vec::new())
   })
}

fn set_map(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let (name, key, value) = (given.text("map"), given.text("key"), given.text("value"));

   if !world.map_names().iter().any(|known| known == name) {
      refuse!("no map {}", repr_text(name));
   }

   world.map(name)?.edit(&format!("Map {key}"), |map| {
      let file = world.file().data();

      match key {
         "darkness" => {
            let is_number = !value.is_empty() && value.chars().all(|c| c.is_ascii_digit());
            let level = value.parse::<i64>().ok().filter(|_| is_number);
            let Some(level) = level else {
               refuse!(
                  "darkness: 0 to {} (got {})",
                  darkness::darkest(&file),
                  repr_text(value)
               );
            };
            map_traits::set_darkness(map, &file, level)
         }
         "tags" => {
            let tags: Vec<String> = value
               .split(',')
               .filter(|tag| !tag.is_empty())
               .map(str::to_string)
               .collect();
            map_traits::set_tags(map, &file, &tags)
         }
         "kind" => map_traits::set_kind(map, &file, Some(value)),
         _ => match value {
            "on" | "off" => map_traits::set_escape_point(map, &file, value == "on"),
            _ => refuse!("escape: on or off (got {})", repr_text(value)),
         },
      }
   })?;
   save(&world, &[])
}

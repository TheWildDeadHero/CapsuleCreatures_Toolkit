//! `capsule-studio levels ...` and `modes ...`: a world's elevation levels and movement modes.

use studio_core::json::{self, Json, repr_text};
use studio_core::worlds::World;
use studio_core::worlds::field::{levels, modes, rule_lines};
use studio_core::{Outcome, refuse};

use super::world::open;
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a command whose change does not compile.
const NOT_SAVED: u8 = 1;

/// The directions `move` takes; the first is up.
pub const DIRECTIONS: [&str; 2] = ["up", "down"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   register_levels(top);
   register_modes(top);
}

fn register_levels(top: &mut Parser) {
   let group = top.command("levels", "a world's 16 elevation levels");
   group.argument("world");
   group.commands_named("ACTION");
   group.command("list", "the levels and whom they meet").run(list);

   let command = group.command("set", "meets / on_arrive / priority of a level (VALUE JSON)");
   command.argument("level").whole();
   command.argument("key").choices(levels::FIELDS);
   command.argument("value");
   command.run(|given| {
      edit(given, "Level", |world| {
         let value = value(given.text("value"));
         levels::set(world, given.whole("level"), given.text("key"), value).map(|()| Vec::new())
      })
   });

   let command = group.command("rename", "rename a level (meets lists follow)");
   command.argument("level").whole();
   command.argument("name");
   command.run(|given| {
      edit(given, "Rename level", |world| {
         levels::rename(world, given.whole("level"), given.text("name")).map(|()| Vec::new())
      })
   });
   group.command("reset", "the engine's default rule").run(|given| {
      edit(given, "Default levels", |world| {
         levels::reset(world);
         Ok(Vec::new())
      })
   });
}

fn register_modes(top: &mut Parser) {
   let group = top.command(
      "modes",
      "a world's movement modes (vehicle classes; class 0 is on foot)",
   );
   group.argument("world");
   group.commands_named("ACTION");
   group.command("list", "the modes with what they enter").run(list);

   let command = group.command("add", "add a mode (on-foot defaults)");
   command.argument("name");
   command.run(|given| {
      edit(given, "Add mode", |world| {
         println!("class {}", modes::add(world, given.text("name"))?);
         Ok(Vec::new())
      })
   });

   let force_help = "even when scripts name it";
   let command = group.command(
      "remove",
      "remove a mode (behaviors and encounter methods drop it)",
   );
   command.argument("name");
   command.argument("--force").flag().help(force_help);
   command.run(|given| {
      check_users(given, given.text("name"))?;
      edit(given, "Remove mode", |world| {
         modes::remove(world, given.text("name"))
      })
   });

   let command = group.command("rename", "rename a mode (behaviors and encounter methods follow)");
   command.argument("old");
   command.argument("new");
   command.argument("--force").flag().help(force_help);
   command.run(|given| {
      check_users(given, given.text("old"))?;
      edit(given, "Rename mode", |world| {
         modes::rename(world, given.text("old"), given.text("new"))
      })
   });

   let command = group.command("move", "move a mode (its class number; class 0 stays)");
   command.argument("name");
   command.argument("direction").choices(DIRECTIONS);
   command.run(|given| {
      edit(given, "Move mode", |world| {
         modes::shift(world, given.text("name"), step(given)).map(|_| Vec::new())
      })
   });

   let command = group.command("set", "one field of a mode (VALUE JSON; null: the default)");
   command.argument("name");
   command.argument("key").choices(modes::FIELDS);
   command.argument("value");
   command.run(|given| {
      edit(given, "Mode", |world| {
         let value = Some(value(given.text("value"))).filter(|value| !value.is_null());
         modes::set(world, given.text("name"), given.text("key"), value).map(|()| Vec::new())
      })
   });
}

/// Which way a `move` goes.
pub fn step(given: &Arguments) -> isize {
   if given.text("direction") == DIRECTIONS[0] {
      -1
   } else {
      1
   }
}

/// A value written as JSON; bare words are texts.
pub fn value(text: &str) -> Json {
   json::parse(text).unwrap_or_else(|_| text.into())
}

/// Prints what followed a change, then saves the world when it compiles.
pub fn finish(world: &World, followed: &[String]) -> Outcome<u8> {
   if !followed.is_empty() {
      println!("followed: {}", followed.join(", "));
   }

   if let Err(problem) = world.validate() {
      println!("not saved: {problem}");
      return Ok(NOT_SAVED);
   }

   world.save_all()?;
   Ok(DONE)
}

fn edit(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json) -> Outcome<Vec<String>>,
) -> Outcome<u8> {
   let world = open(given)?;
   let followed = world.file().edit(label, change)?;
   finish(&world, &followed)
}

/// Refuses what the game's scripts would notice, unless it is forced.
fn check_users(given: &Arguments, name: &str) -> Outcome<()> {
   let users = modes::users(&open(given)?, name);

   if !users.is_empty() && !given.flag("force") {
      refuse!(
         "the game's scripts name {} ({}); give --force to go ahead",
         repr_text(name),
         users.join("; ")
      );
   }

   Ok(())
}

fn list(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   rule_lines(&world.file().data())
      .iter()
      .for_each(|line| println!("{line}"));
   Ok(DONE)
}

//! `capsule-studio behaviors ...`: what a world's kinds of terrain do.

use studio_core::json::{Json, repr_text};
use studio_core::worlds::behaviors;
use studio_core::{Outcome, refuse};

use super::world::{edit_file, open};
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// The word for a behavior without walls.
const NO_WALLS: &str = "none";

/// The word for a behavior that every movement mode enters.
const EVERY_MODE: &str = "every";

/// Words for on and off.
pub const ON_WORDS: [&str; 3] = ["on", "yes", "true"];
pub const OFF_WORDS: [&str; 3] = ["off", "no", "false"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "behaviors",
      "a world's behaviors (terrain classes): solid, passable, kind, walls",
   );
   group.argument("world");
   group.commands_named("ACTION");
   group.command("list", "the behaviors").run(|given| {
      let world = open(given)?;
      behaviors::lines(&world.file().data())
         .iter()
         .for_each(|line| println!("{line}"));
      Ok(DONE)
   });

   let command = group.command("add", "add a behavior");
   command.argument("name");
   command.run(|given| {
      edit(given, "Add behavior", |world| {
         behaviors::add(world, given.text("name")).map(drop)
      })
   });

   let command = group.command("set", "change a behavior");
   command.argument("name");
   let options = [
      ("--kind", "none, slide, ledge, push or counter"),
      ("--direction", "a ledge's or push's direction"),
      ("--walls", "sides that are walls, comma-separated, or none"),
      ("--solid", "on or off"),
      (
         "--passable",
         "movement modes that enter it, comma-separated, or every",
      ),
   ];

   for (name, help) in options {
      command.argument(name).help(help);
   }

   command.run(set);
}

/// Changes the world's behaviors, and prints the one that was named as it is now.
fn edit(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   let world = edit_file(given, label, |_, file| file.edit(label, change))?;
   let data = world.file().data();
   let name = given.text("name");
   behaviors::rows(&data)
      .iter()
      .zip(behaviors::lines(&data))
      .filter(|(row, _)| row.name.as_ref().and_then(Json::as_text) == Some(name))
      .for_each(|(_, line)| println!("{line}"));
   Ok(DONE)
}

fn listed(text: &str) -> Vec<String> {
   text
      .split(',')
      .map(studio_core::python_text::stripped)
      .filter(|word| !word.is_empty())
      .map(str::to_string)
      .collect()
}

fn set(given: &Arguments) -> Outcome<u8> {
   let changes = ["kind", "walls", "solid", "passable"];

   if changes.iter().all(|key| given.maybe(key).is_none()) {
      refuse!("give --kind, --walls, --solid and/or --passable");
   }

   let solid = given.maybe("solid");

   if let Some(word) = solid.filter(|word| !ON_WORDS.contains(word) && !OFF_WORDS.contains(word)) {
      refuse!("--solid needs on or off, got {}", repr_text(word));
   }

   let name = given.text("name");
   edit(given, "Behavior", |world| {
      if let Some(kind) = given.maybe("kind") {
         behaviors::set_kind(world, name, kind, given.maybe("direction"))?;
      }

      if let Some(walls) = given.maybe("walls") {
         let sides = if walls == NO_WALLS {
            Vec::new()
         } else {
            listed(walls)
         };
         behaviors::set_walls(world, name, &sides)?;
      }

      if let Some(word) = solid {
         behaviors::set_solid(world, name, ON_WORDS.contains(&word))?;
      }

      if let Some(modes) = given.maybe("passable") {
         let modes = (modes != EVERY_MODE).then(|| listed(modes));
         behaviors::set_passable(world, name, modes.as_deref())?;
      }

      Ok(())
   })
}

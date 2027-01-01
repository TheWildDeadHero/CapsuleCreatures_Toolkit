//! `capsule-studio door-binding ...`: which doors open on the cells of a world that show a metatile.

use studio_core::compilers::world::rules::plain_text;
use studio_core::json::{Json, repr_text};
use studio_core::worlds::door_bindings;
use studio_core::{Outcome, refuse};

use super::world::{edit_file, open};
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("door-binding", "the world's door bindings by metatile");
   group.argument("world");
   group.commands_named("ACTION");
   group
      .command(
         "list",
         "the bindings, and the door keys the game's asset manifests offer",
      )
      .run(list);

   let command = group.command("add", "bind a door to every cell showing a metatile");
   command
      .argument("tileset")
      .help("the metatile's tileset, or \"*\" for any");
   command.argument("metatile");
   command.argument("door").help("door:NAME");
   command.run(|given| {
      let (tileset, metatile, door) = (given.text("tileset"), given.text("metatile"), given.text("door"));
      let mut place = 0;
      edit(given, "Add door binding", |world| {
         place = door_bindings::add(world, tileset, metatile, door)?;
         Ok(())
      })?;
      println!("door binding {place}: {tileset}/{metatile} -> {door}");
      Ok(DONE)
   });

   let command = group.command("set", "change a binding");
   command.argument("index").whole();
   ["--tileset", "--metatile", "--door"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(|given| {
      let fields: Vec<(&str, &str)> = door_bindings::FIELDS
         .into_iter()
         .filter_map(|key| Some((key, given.maybe(key)?)))
         .collect();

      if fields.is_empty() {
         refuse!("give --tileset, --metatile or --door");
      }

      let index = given.whole("index");
      edit(given, "Door binding", |world| {
         door_bindings::set(world, index, &fields)
      })?;
      println!("door binding {index} changed");
      Ok(DONE)
   });

   let command = group.command("remove", "remove a binding");
   command.argument("index").whole();
   command.run(|given| {
      let index = given.whole("index");
      edit(given, "Remove door binding", |world| {
         door_bindings::remove(world, index)
      })?;
      println!("door binding {index} removed");
      Ok(DONE)
   });

   let command = group.command(
      "cells",
      "a map's door anchors (warps first, then bound metatiles)",
   );
   command.argument("map");
   command.argument("--door").help("only this door");
   command.run(cells);
}

fn edit(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<()> {
   edit_file(given, label, |_, file| file.edit(label, change)).map(drop)
}

fn list(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let data = world.file().data();
   let bindings = door_bindings::of(&data);

   for (i, binding) in bindings.iter().enumerate() {
      let [tileset, metatile, door] =
         door_bindings::FIELDS.map(|key| binding.get(key).map_or("None".to_string(), plain_text));
      println!("{i}: {tileset}/{metatile} -> {door}");
   }

   if bindings.is_empty() {
      println!("no door bindings by metatile");
   }

   let keys = door_bindings::door_keys(&world);
   let keys = if keys.is_empty() {
      "none found".to_string()
   } else {
      keys.join(", ")
   };
   println!("door keys: {keys}");
   Ok(DONE)
}

fn cells(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let map = given.text("map");

   if !world.map_names().iter().any(|known| known == map) {
      refuse!("the world has no map {}", repr_text(map));
   }

   let cells = door_bindings::cells(&world, map, given.maybe("door"))?;

   if cells.is_empty() {
      println!("no door anchors");
   }

   for found in cells {
      println!(
         "{},{}: {} ({})",
         found.cell.x, found.cell.y, found.door, found.source
      );
   }

   Ok(DONE)
}

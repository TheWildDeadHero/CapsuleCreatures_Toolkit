//! `capsule-studio overrides ...`: what the Override sets tab and map tool do. A change is compiled before anything is
//! saved.

use std::path::Path;

use studio_core::compilers::png_file;
use studio_core::documents::DocumentRef;
use studio_core::json::repr_text;
use studio_core::map_contents::override_sets::{self, LASTING, Look};
use studio_core::python_text::{self, BY_PREFIX};
use studio_core::worlds::World;
use studio_core::{Outcome, StudioError, refuse};

use super::common::{told_by, unless_left_out};
use super::world::open;
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// A layer that shows nothing.
const NOTHING: &str = "-";

/// Between the numbers of a cell and between raw entries.
const SEPARATOR: char = ',';

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "overrides",
      "Cell override sets editor (extension studio.overrides)",
   );
   group.commands_named("ACTION");
   command(
      group,
      "list",
      "every map's override sets (or one map's) with their cells",
      list,
   )
   .argument("--map")
   .help("only this map");
   let add = command(group, "add", "add a set with its first cell", add);
   set_arguments(add);
   add.argument("cell").help("X,Y");
   add.argument("--layer").whole().default(0);
   add.argument("--metatile")
      .default(NOTHING)
      .help("tileset/name it shows (- nothing)");
   let rename = command(
      group,
      "rename",
      "rename a set; `override apply|clear OLD` in the scripts follows (saved at once)",
      rename,
   );
   rename.argument("map");
   rename.argument("old");
   rename.argument("new");
   rename
      .argument("--keep-scripts")
      .flag()
      .help("leave the scripts as they are");
   let remove = command(
      group,
      "remove",
      "remove a set (refused while scripts name it, unless --force)",
      remove,
   );
   set_arguments(remove);
   remove.argument("--force").flag();
   let persist = command(
      group,
      "persist",
      "how a set lasts: map (until the map is left), flag NAME, or var NAME --value N",
      persist,
   );
   set_arguments(persist);
   persist.argument("kind").choices(LASTING);
   persist.argument("which").optional().help("the flag or variable");
   persist
      .argument("--value")
      .whole()
      .help("the variable's value (not 0)");
   let paint = command(
      group,
      "paint",
      "cells of a set on a layer show a metatile (- nothing) or four raw entries",
      paint,
   );
   cell_arguments(paint);
   paint
      .argument("--metatile")
      .default(NOTHING)
      .help("tileset/name (- nothing)");
   paint
      .argument("--entries")
      .help("E0,E1,E2,E3 raw map entries instead");
   cell_arguments(command(
      group,
      "erase",
      "take cells out of a set on a layer",
      erase,
   ));
   let render = command(
      group,
      "render",
      "write the set's cells and their surroundings, applied (or --cleared), to a PNG",
      render,
   );
   set_arguments(render);
   render.argument("out");
   render.argument("--cleared").flag();
   render
      .argument("--margin")
      .whole()
      .default(1)
      .help("cells around the set");
   set_arguments(command(group, "uses", "the script lines naming a set", uses));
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
   command.run(told_by("overrides", action));
   command
}

/// The arguments that give a set.
fn set_arguments(command: &mut Parser) {
   command.argument("map");
   command.argument("name").help("the override set");
}

/// The arguments that give cells of a set's layer.
fn cell_arguments(command: &mut Parser) {
   set_arguments(command);
   command.argument("layer").whole();
   command.argument("cells").some().help("X,Y ...");
}

/// The world, with the map a command names.
fn open_map(given: &Arguments) -> Outcome<(World, DocumentRef)> {
   let world = open(given)?;
   let map = given.text("map");

   if !world.map_names().iter().any(|known| known == map) {
      refuse!("no map {}", repr_text(map));
   }

   let document = world.map(map)?;
   Ok((world, document))
}

/// Saves a changed map when it compiles and the scripts have what its sets last through.
fn save(world: &World, map: &str) -> Outcome<()> {
   override_sets::check(world, map)?;

   match override_sets::lasting_problems(world, map)?.first() {
      Some(problem) => Err(StudioError::new(problem)),
      None => world.save_all(),
   }
}

fn cells_of(words: &[String]) -> Outcome<Vec<(i64, i64)>> {
   let cell = |word: &String| {
      let pair = word.split_once(SEPARATOR);
      let pair = pair.and_then(|(x, y)| Some((whole_number(x)?, whole_number(y)?)));
      pair.ok_or_else(|| StudioError::new(format!("a cell is X,Y, got {}", repr_text(word))))
   };
   words.iter().map(cell).collect()
}

/// Raw map entries; nothing when one is no number. One that is too large for a number is refused as an entry later.
fn entries_of(text: &str) -> Option<Vec<i64>> {
   let entry =
      |word| python_text::whole_number(word, BY_PREFIX).map(|entry| i64::try_from(entry).unwrap_or(-1));
   text.split(SEPARATOR).map(entry).collect()
}

fn list(given: &Arguments) -> Outcome<u8> {
   let world = match given.maybe("map") {
      Some(_) => open_map(given)?.0,
      None => open(given)?,
   };
   let mut lines = Vec::new();

   let only = given.maybe("map").filter(|map| !map.is_empty());
   let maps = match only {
      Some(map) => vec![map.to_string()],
      None => {
         let mut maps = world.map_names();
         maps.retain(|map| !world.map_head(map).override_sets.is_empty());
         maps
      }
   };

   for map in maps {
      lines.extend(override_sets::lines(&world.map(&map)?.data(), &map));
   }

   match lines.is_empty() {
      true => println!("no override sets"),
      false => println!("{}", lines.join("\n")),
   }

   Ok(DONE)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let (world, document) = open_map(given)?;
   let cell = cells_of(&[given.text("cell").to_string()])?[0];
   let map = given.text("map");
   override_sets::add(
      &world,
      map,
      given.text("name"),
      cell,
      given.whole("layer"),
      unless_left_out(given.text("metatile")),
   )?;
   save(&world, map)?;
   println!("{}", override_sets::lines(&document.data(), map).join("\n"));
   Ok(DONE)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let (world, _) = open_map(given)?;
   let (map, old, new) = (given.text("map"), given.text("old"), given.text("new"));
   let written = override_sets::rename(&world, map, old, new, !given.flag("keep_scripts"))?;
   save(&world, map)?;
   let written: Vec<String> = written.iter().map(|file| file.display().to_string()).collect();
   let written = match written.is_empty() {
      true => String::new(),
      false => format!("; rewrote {}", written.join(", ")),
   };
   println!("override set {old} is {new}{written}");
   Ok(DONE)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let (world, _) = open_map(given)?;
   let (map, name) = (given.text("map"), given.text("name"));
   override_sets::remove(&world, map, name, given.flag("force"))?;
   save(&world, map)?;
   println!("removed override set {name}");
   Ok(DONE)
}

fn persist(given: &Arguments) -> Outcome<u8> {
   let (world, document) = open_map(given)?;
   let map = given.text("map");
   document.edit("Override set persistence", |map| {
      override_sets::set_lasting(
         map,
         given.text("name"),
         given.text("kind"),
         given.maybe("which"),
         given.maybe_whole("value"),
      )
   })?;
   save(&world, map)?;
   println!("{}", override_sets::lines(&document.data(), map).join("\n"));
   Ok(DONE)
}

fn paint(given: &Arguments) -> Outcome<u8> {
   let (world, document) = open_map(given)?;
   let cells = cells_of(&given.list("cells"))?;
   let raw = given.maybe("entries").filter(|entries| !entries.is_empty());
   let entries: Option<Vec<i64>> = match raw {
      Some(raw) => match entries_of(raw) {
         Some(entries) => Some(entries),
         None => refuse!(
            "--entries are four map entries E0,E1,E2,E3, got {}",
            repr_text(raw)
         ),
      },
      None => None,
   };
   let look = match &entries {
      Some(entries) => Look::Entries(entries),
      None => Look::Metatile(unless_left_out(given.text("metatile"))),
   };
   let (name, layer) = (given.text("name"), given.whole("layer"));
   document.edit("Paint override cells", |map| {
      override_sets::paint(map, name, &cells, layer, look)
   })?;
   save(&world, given.text("map"))?;
   println!(
      "override set {name}: {} cell(s) painted on layer {layer}",
      cells.len()
   );
   Ok(DONE)
}

fn erase(given: &Arguments) -> Outcome<u8> {
   let (world, document) = open_map(given)?;
   let name = given.text("name");
   let gone = document.edit("Erase override cells", |map| {
      let cells = cells_of(&given.list("cells"))?;
      override_sets::erase(map, name, &cells, given.whole("layer"))
   })?;
   save(&world, given.text("map"))?;
   println!("override set {name}: {gone} cell(s) taken out");
   Ok(DONE)
}

fn render(given: &Arguments) -> Outcome<u8> {
   let (world, _) = open_map(given)?;
   let is_cleared = given.flag("cleared");
   let out = given.text("out");
   let image = override_sets::picture(
      &world,
      given.text("map"),
      given.text("name"),
      !is_cleared,
      given.whole("margin"),
   )?;
   png_file::write(Path::new(out), &image)?;
   let state = if is_cleared { "cleared" } else { "applied" };
   println!("wrote {out} ({}x{}, {state})", image.w, image.h);
   Ok(DONE)
}

fn uses(given: &Arguments) -> Outcome<u8> {
   let (world, _) = open_map(given)?;
   let name = given.text("name");
   let uses = override_sets::script_uses(&world, name)?;

   for (file, line) in &uses {
      println!("{}:{line}", file.display());
   }

   if uses.is_empty() {
      println!("no script names override set {name}");
   }

   Ok(DONE)
}

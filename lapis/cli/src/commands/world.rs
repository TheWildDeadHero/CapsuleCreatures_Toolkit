//! `capsule-studio world ...`: worlds with their tilesets and maps.

use std::path::Path;

use studio_core::compilers::png_file;
use studio_core::compilers::world::rules::plain_text;
use studio_core::documents::DocumentRef;
use studio_core::drawing::{self, CollisionKind, MapLook};
use studio_core::json::Json;
use studio_core::worlds::format::{CellArea, MAX_TILES};
use studio_core::worlds::map_groups::{self, MapNode};
use studio_core::worlds::{Cell, Severity, World, importer, map_cells, map_dictionary, map_layers};
use studio_core::worlds::{tile_animations, tileset_place};
use studio_core::{Outcome, refuse};

use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a check that found problems.
const FOUND_PROBLEMS: u8 = 1;

/// Border cells `world render` draws around a map when no number is given.
const RENDER_MARGIN: i64 = 2;

/// The group path of a map in no group.
const NO_GROUP: &str = "-";

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("world", "worlds (capsule.world/1) with their tilesets and maps");
   group.commands_named("ACTION");

   let mut add = |name: &str, help: &str, run: fn(&Arguments) -> Outcome<u8>| {
      let command = group.command(name, help);
      command.argument("world");
      command.run(run);
   };
   add(
      "validate",
      "compile the world with the engine's map compiler",
      validate,
   );
   add("info", "list maps and tilesets with their sizes", info);
   add("new", "create an empty world file", create);
   add("groups", "show the map group tree", show_groups);

   let command = group.command(
      "import",
      "import maps and tilesets from another world (with the tilesets, images and behaviors they need)",
   );
   command.argument("world");
   command.argument("source").help("the other world's world.json");
   command.argument("--maps").some().metavar("MAP");
   command.argument("--tilesets").some().metavar("TILESET");
   command
      .argument("--dry-run")
      .flag()
      .help("only report what would be imported");
   command.run(import);

   let command = group.command("group-add", "add a map group (a path like Outside/Towns)");
   command.argument("world");
   command.argument("group").help("group path, \"/\"-separated");
   command.run(|given| {
      let path = group_path(given.text("group"));
      let Some((name, parent)) = path.split_last() else {
         refuse!("give a group path");
      };
      edit_world(given, "Add group", |world| map_groups::add(world, parent, name))
   });

   let command = group.command("group-rename", "rename a map group");
   ["world", "group", "name"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(|given| {
      let path = group_path(given.text("group"));
      edit_world(given, "Rename group", |world| {
         map_groups::rename(world, &path, given.text("name"))
      })
   });

   let command = group.command(
      "group-remove",
      "remove a map group (its maps and subgroups move up)",
   );
   command.argument("world");
   command.argument("group");
   command.run(|given| {
      let path = group_path(given.text("group"));
      edit_world(given, "Remove group", |world| map_groups::remove(world, &path))
   });

   let command = group.command("group-move", "put a map into a group (- for ungrouped)");
   command.argument("world");
   command.argument("map");
   command.argument("group").help("group path, or \"-\"");
   command.run(|given| {
      let path = match given.text("group") {
         NO_GROUP => Vec::new(),
         text => group_path(text),
      };
      edit_world(given, "Move map", |world| {
         map_groups::move_map(world, given.text("map"), &path, None)
      })
   });

   let command = group.command("render", "draw a map (its chunks plus a border margin) to a PNG");
   ["world", "map", "output"].iter().for_each(|name| {
      command.argument(name);
   });
   command
      .argument("--collision")
      .flag()
      .help("tint cells like the sandbox's collision view");
   command
      .argument("--margin")
      .whole()
      .default(RENDER_MARGIN)
      .help("border metatiles around the chunks");
   command.run(render);
   group.in_order("validate info new import groups group-add group-rename group-remove group-move render");
}

/// Opens the world a command names.
pub fn open(given: &Arguments) -> Outcome<World> {
   World::open(Path::new(given.text("world")))
}

/// Compiles a world as it is now, and saves it when it compiles.
pub fn save_checked(world: &World) -> Outcome<()> {
   world.validate()?;
   world.save_all()
}

/// Changes the world file and saves the world.
pub fn edit_file(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&World, &DocumentRef) -> Outcome<()>,
) -> Outcome<World> {
   let world = open(given)?;
   let file = world.file().clone();
   file.step(label, || change(&world, &file))?;
   save_checked(&world)?;
   Ok(world)
}

fn edit_world(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   edit_file(given, label, |_, file| file.edit(label, change))?;
   Ok(DONE)
}

/// A map group's path from its text, like "Outside/Towns".
pub fn group_path(text: &str) -> Vec<String> {
   text
      .split('/')
      .filter(|part| !part.is_empty())
      .map(str::to_string)
      .collect()
}

fn validate(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let compiled = match world.compile() {
      Ok(compiled) => compiled,
      Err(problem) => {
         println!("error: {problem}");
         return Ok(FOUND_PROBLEMS);
      }
   };

   for (name, map) in &compiled.maps {
      println!(
         "ok: map {name}: {} chunks, {} metatiles, {}/{MAX_TILES} tiles, {} palettes",
         map.chunks.len(),
         map.metatiles.len(),
         map.tiles.len(),
         map.palettes.len()
      );
   }

   let mut status = DONE;

   for found in world.diagnose(None) {
      let place = found
         .at
         .map(|cell| format!(" at {},{}", cell.x, cell.y))
         .unwrap_or_default();
      println!(
         "{}: {}{place} [{}]",
         found.severity.text(),
         found.message,
         found.source
      );

      if found.severity == Severity::Error {
         status = FOUND_PROBLEMS;
      }
   }

   Ok(status)
}

fn info(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let shown = |value: Option<&Json>| value.map_or("?".to_string(), plain_text);
   println!(
      "world {} in {}",
      shown(world.file().data().get("id")),
      world.file().folder().display()
   );
   println!("behaviors: {}", world.behavior_names().join(", "));

   for name in world.tileset_names() {
      let document = world.tileset(&name)?;
      let tileset = document.data();
      let place = tileset_place::of(&tileset).map(|place| {
         let part = |key: &str| place.get(key).map_or("None".to_string(), plain_text);
         format!(", fixed at tile {} bank {}", part("tile"), part("palette"))
      });
      println!(
         "tileset {name}: {} sheets, {} metatiles, {} animations{}",
         tileset.entries("sheets").len(),
         tileset.entries("metatiles").len(),
         tile_animations::of(&tileset).len(),
         place.unwrap_or_default()
      );
   }

   for name in world.map_names() {
      println!("{}", describe_map(&name, &world.map(&name)?.data()));
   }

   Ok(DONE)
}

fn describe_map(name: &str, map: &Json) -> String {
   let span = map_cells::bounds(map).map_or("empty".to_string(), |area| {
      format!("{}x{} metatiles", area.w, area.h)
   });
   let layers: Vec<String> = map_layers::draw_order(map)
      .into_iter()
      .map(|layer| {
         let bg = map_layers::of(map)[layer].get("bg");
         format!("BG{}", bg.map_or("None".to_string(), plain_text))
      })
      .collect();
   let layers = if layers.is_empty() {
      "no layers".to_string()
   } else {
      layers.join(", ")
   };
   let every = if map_dictionary::uses_all(map) {
      ", dictionary: every metatile of its tilesets"
   } else {
      ""
   };
   format!(
      "map {name}: {} chunks, {span}, tile layers {layers} (back to front){every}",
      map_cells::chunks(map).len()
   )
}

fn create(given: &Arguments) -> Outcome<u8> {
   let path = Path::new(given.text("world"));
   let folder = studio_core::compilers::manifest_paths::resolved(path);
   let id = folder.parent().and_then(Path::file_name).unwrap_or_default();
   World::create(path, &id.to_string_lossy())?;
   println!("created {}", path.display());
   Ok(DONE)
}

fn import(given: &Arguments) -> Outcome<u8> {
   let (maps, tilesets) = (given.list("maps"), given.list("tilesets"));

   if maps.is_empty() && tilesets.is_empty() {
      refuse!("give --maps and/or --tilesets");
   }

   let world = open(given)?;
   let source = World::open(Path::new(given.text("source")))?;

   if given.flag("dry_run") {
      let plan = importer::plan(&world, &source, &maps, &tilesets)?;
      plan.lines().iter().for_each(|line| println!("{line}"));
      println!("(dry run: nothing written)");
      return Ok(DONE);
   }

   let report = importer::run(&world, &source, &maps, &tilesets)?;
   save_checked(&world)?;
   report.iter().for_each(|line| println!("{line}"));
   Ok(DONE)
}

fn show_groups(given: &Arguments) -> Outcome<u8> {
   fn show(nodes: &[MapNode], depth: usize) {
      const INDENT: &str = "  ";

      for node in nodes {
         let mark = if node.is_group() { "/" } else { "" };
         println!("{}{}{mark}", INDENT.repeat(depth), node.name);
         show(&node.children, depth + 1);
      }
   }

   let world = open(given)?;
   show(&map_groups::tree(&world.file().data(), &world.map_names()), 0);
   Ok(DONE)
}

fn render(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let name = given.text("map");
   let output = given.text("output");
   // The collision view needs the world's behaviors, and so a compile of the world.
   let compiled = if given.flag("collision") {
      Some(world.compile_maps(&[name.to_string()])?)
   } else {
      None
   };
   let map = world.compiled_map(name)?;
   let margin = i32::try_from(given.whole("margin").max(0)).unwrap_or(i32::MAX);
   let area = map.cell_area();
   let shown = CellArea::new(
      area.x - margin,
      area.y - margin,
      area.w + margin + margin,
      area.h + margin + margin,
   );
   let tint = |cell: Cell| {
      let behaviors = &compiled.as_ref()?.behaviors;
      CollisionKind::of(behaviors, map.attribute_at(cell)).map(CollisionKind::tint)
   };
   let look = MapLook {
      tint: Some(&tint),
      ..MapLook::default()
   };
   let image = drawing::render_with(&map, shown, &look);
   png_file::write(Path::new(output), &image)?;
   println!("wrote {output} ({}x{})", image.w, image.h);
   Ok(DONE)
}

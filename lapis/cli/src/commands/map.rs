//! `capsule-studio map ...`: painting maps, their tile layers and their attribute layer.

use studio_core::json::{Json, repr_text};
use studio_core::worlds::format::{
   DEFAULT_CELL, DEFAULT_LAYERS, LayerSpec, MAX_BG, MAX_METATILES, MAX_PRIORITY, PURPOSES,
};
use studio_core::worlds::{
   AttributeField, Cell, CellArea, NewMap, Stamp, World, map_border, map_cells, map_dictionary, map_layers,
};
use studio_core::{Outcome, StudioError, refuse};

use super::world::{group_path, open, save_checked};
use crate::parser::{Arguments, Parser, whole_number};

/// Status of a command that went through.
const DONE: u8 = 0;

/// A border cell that shows nothing.
const BLANK: &str = "blank";

/// Help of the option naming a layer.
const LAYER_HELP: &str = "the layer's BG (default: the back layer)";

/// The fields `map cells` checks, in the order the engine packs them.
const NUMBER_FIELDS: [AttributeField; 4] = [
   AttributeField::Env,
   AttributeField::Collision,
   AttributeField::Elevation,
   AttributeField::Slot,
];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("map", "paint maps (tile layers and the attribute layer)");
   group.argument("world");
   group.argument("map");
   group.commands_named("ACTION");
   register_map(group);
   register_layers(group);
   register_painting(group);
}

fn register_map(group: &mut Parser) {
   let command = group.command(
      "new",
      "add a blank map (or one chunk and border of one metatile on its back layer)",
   );
   command
      .argument("metatile")
      .optional()
      .help("\"tileset/metatile\" to fill with; leave out for a blank map");
   command
      .argument("--tilesets")
      .some()
      .metavar("TILESET")
      .help("tilesets the map draws from");
   command
      .argument("--group")
      .metavar("PATH")
      .help("map group to put it in, like \"Outside/Towns\"");
   command
      .argument("--subregion")
      .metavar("NAME")
      .help("the worlds tree's subregion to put it in (default: the start map's)");
   command
      .argument("--layers")
      .some()
      .metavar("BG:PRIORITY[:PURPOSE]")
      .help("tile layers (default 3:3:terrain 2:2:terrain 1:1:canopy)");
   command.run(create);

   let command = group.command("tilesets", "set the tilesets the map draws from");
   command.argument("tilesets").any().metavar("TILESET");
   command.run(|given| {
      edit(given, "Map tilesets", |world, map| {
         let names = |tileset: &str| world.metatile_names(tileset);
         map_dictionary::set_tilesets(map, &given.list("tilesets"), &world.tileset_names(), &names)?;
         let used = map_dictionary::tilesets(map, &[]);
         println!("tilesets: {}", or_none(&used));
         Ok(())
      })
   });

   let command = group.command(
      "dictionary",
      "show the metatile dictionary, or make it every metatile of the map's tilesets (all) or the metatiles \
       painted (list); the cells are renumbered",
   );
   command.argument("form").optional().choices(["all", "list"]);
   command.run(dictionary);
}

fn register_layers(group: &mut Parser) {
   let command = group.command("layers", "list the tile layers, back to front");
   command.run(|given| {
      let document = open(given)?.map(given.text("map"))?;
      let map = document.data();
      let order = map_layers::draw_order(&map);

      if order.is_empty() {
         println!("no tile layers");
      }

      for layer in order {
         println!("{}", map_layers::label(&map_layers::of(&map)[layer]));
      }

      Ok(DONE)
   });

   let command = group.command("layer-add", "add an empty tile layer on a free BG");
   command.argument("bg").whole().choices(0..=MAX_BG);
   command
      .argument("--priority")
      .whole()
      .choices(0..=MAX_PRIORITY)
      .help("draw priority, 0 = front (default: the BG number)");
   command
      .argument("--purpose")
      .choices(PURPOSES)
      .default(PURPOSES[0]);
   command.run(|given| {
      edit(given, "Add layer", |_, map| {
         let bg = given.whole("bg");
         let layer = map_layers::add(map, bg)?;
         let priority = given.maybe_whole("priority").unwrap_or(bg);
         map_layers::set(map, layer, bg, priority, given.text("purpose"))
      })
   });

   let command = group.command("layer-remove", "remove a tile layer and everything painted on it");
   command.argument("bg").whole().choices(0..=MAX_BG);
   command.run(|given| {
      edit(given, "Remove layer", |_, map| {
         let layer = layer_of(map, Some(given.whole("bg")))?;
         map_layers::remove(map, layer)
      })
   });

   let command = group.command("layer-set", "change a tile layer's BG, priority or purpose");
   command.argument("bg").whole().choices(0..=MAX_BG);
   command
      .argument("--to-bg")
      .whole()
      .choices(0..=MAX_BG)
      .help("move the layer to another free BG");
   command.argument("--priority").whole().choices(0..=MAX_PRIORITY);
   command.argument("--purpose").choices(PURPOSES);
   command.run(|given| {
      edit(given, "Layer", |_, map| {
         let layer = layer_of(map, Some(given.whole("bg")))?;
         map_layers::change(
            map,
            layer,
            given.maybe_whole("to_bg"),
            given.maybe_whole("priority"),
            given.maybe("purpose"),
         )
      })
   });
}

fn register_painting(group: &mut Parser) {
   let command = group.command("paint", "paint a rectangle on a tile layer");
   command.argument("metatile").help("\"tileset/metatile\"");
   rectangle(command, true);
   command
      .argument("--bg")
      .whole()
      .choices(0..=MAX_BG)
      .help(LAYER_HELP);
   command.run(|given| {
      edit(given, "Paint", |world, map| {
         let layer = layer_of(map, given.maybe_whole("bg"))?;
         let names = |tileset: &str| world.metatile_names(tileset);
         let tile = map_dictionary::index_of(map, given.text("metatile"), &names)?;
         paint(map, layer, area_of(given)?, Some(tile))
      })
   });

   let command = group.command("fill", "flood-fill a tile layer");
   command.argument("metatile").help("\"tileset/metatile\"");
   ["x", "y"].iter().for_each(|name| {
      command.argument(name).whole();
   });
   command
      .argument("--bg")
      .whole()
      .choices(0..=MAX_BG)
      .help(LAYER_HELP);
   command.run(|given| {
      edit(given, "Fill", |world, map| {
         let layer = layer_of(map, given.maybe_whole("bg"))?;
         let names = |tileset: &str| world.metatile_names(tileset);
         let tile = map_dictionary::index_of(map, given.text("metatile"), &names)?;
         let start = Cell::new(coordinate(given, "x")?, coordinate(given, "y")?);
         let count = map_cells::fill(map, layer, start, |_| Some(tile), true)?;
         map_dictionary::compact(map)?;
         println!("{count} cells");
         Ok(())
      })
   });

   let command = group.command(
      "clear",
      "clear a rectangle of a tile layer (the cells stay painted)",
   );
   rectangle(command, true);
   command
      .argument("--bg")
      .whole()
      .choices(0..=MAX_BG)
      .help(LAYER_HELP);
   command.run(|given| {
      edit(given, "Clear", |_, map| {
         let layer = layer_of(map, given.maybe_whole("bg"))?;
         let area = area_of(given)?;

         for cell in area.cells() {
            map_cells::paint(map, layer, cell, None)?;
         }

         map_dictionary::compact(map)?;
         println!("{} cells", area.count());
         Ok(())
      })
   });

   let command = group.command("cells", "set attributes of a rectangle of painted cells");
   rectangle(command, false);
   command.argument("--collision").whole();
   command.argument("--elevation").whole();
   command
      .argument("--behavior")
      .metavar("NAME")
      .help("world behavior name");
   command.argument("--encounter").choices(["yes", "no"]);
   command
      .argument("--slot")
      .whole()
      .metavar("0-15")
      .help("encounter slot: which of the map's encounter tables the cells use");
   command.argument("--env").whole().metavar("0-255");
   command.run(attributes);

   let command = group.command(
      "erase",
      "unpaint a rectangle: attributes and every layer (the border shows there)",
   );
   rectangle(command, false);
   command.run(|given| {
      edit(given, "Erase", |_, map| {
         for cell in area_of(given)?.cells() {
            map_cells::erase(map, cell);
         }

         map_cells::trim(map);
         map_dictionary::compact(map)?;
         map_dictionary::compact_behaviors(map)
      })
   });

   let command = group.command("border", "set the border size and one tile layer's pattern");
   command.argument("width").whole();
   command.argument("height").whole();
   command
      .argument("metatiles")
      .some()
      .help("\"tileset/metatile\" (or blank) per border cell, rows first");
   command
      .argument("--bg")
      .whole()
      .choices(0..=MAX_BG)
      .help(LAYER_HELP);
   command.run(border);
}

/// Adds the corners of a rectangle; the second one may be left out where one cell is enough.
fn rectangle(command: &mut Parser, one_is_enough: bool) {
   for name in ["x", "y", "x2", "y2"] {
      let argument = command.argument(name).whole();

      if one_is_enough && name.ends_with('2') {
         argument.optional();
      }
   }
}

/// Changes the map as one step and saves the world.
fn edit(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&World, &mut Json) -> Outcome<()>,
) -> Outcome<u8> {
   let world = open(given)?;
   world
      .map(given.text("map"))?
      .edit(label, |map| change(&world, map))?;
   save_checked(&world)?;
   Ok(DONE)
}

fn or_none(names: &[String]) -> String {
   if names.is_empty() {
      "none".to_string()
   } else {
      names.join(", ")
   }
}

fn coordinate(given: &Arguments, name: &str) -> Outcome<i32> {
   let value = given.whole(name);
   i32::try_from(value).map_err(|_| StudioError::new(format!("{name} is too far from the map: {value}")))
}

/// The rectangle a command names; without its second corner it is one cell.
fn area_of(given: &Arguments) -> Outcome<CellArea> {
   let second = |name: &str, first: &str| {
      let is_given = given.maybe_whole(name).is_some();
      coordinate(given, if is_given { name } else { first })
   };
   let first = Cell::new(coordinate(given, "x")?, coordinate(given, "y")?);
   Ok(CellArea::between(
      first,
      Cell::new(second("x2", "x")?, second("y2", "y")?),
   ))
}

/// The layer on a background, or without one the back layer.
fn layer_of(map: &Json, bg: Option<i64>) -> Outcome<usize> {
   let layers = map_layers::of(map);

   if layers.is_empty() {
      refuse!("the map has no tile layers (add one with layer-add)");
   }

   let Some(bg) = bg else {
      return Ok(map_layers::draw_order(map)[0]);
   };

   if let Some(found) = layers.iter().position(|layer| layer.integer("bg") == Some(bg)) {
      return Ok(found);
   }

   let known: Vec<String> = layers
      .iter()
      .map(|layer| format!("BG{}", map_layers::bg(layer)))
      .collect();
   refuse!("the map has no layer on BG{bg} (it has {})", known.join(", "));
}

fn create(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let layers = match given.maybe_list("layers") {
      Some(texts) => texts
         .iter()
         .map(|text| layer_spec(text))
         .collect::<Outcome<Vec<_>>>()?,
      None => DEFAULT_LAYERS.to_vec(),
   };
   let start = NewMap {
      tilesets: given.list("tilesets"),
      layers,
      fill: given.maybe("metatile").map(str::to_string),
      group: group_path(given.text("group")),
      subregion: given.maybe("subregion").map(str::to_string),
   };
   world.add_map(given.text("map"), start)?;
   save_checked(&world)?;
   Ok(DONE)
}

/// Reads a layer written as "BG:PRIORITY[:PURPOSE]".
fn layer_spec(text: &str) -> Outcome<LayerSpec> {
   let mut parts = text.split(':');
   let mut number = || whole_number(parts.next()?);
   let (Some(bg), Some(priority)) = (number(), number()) else {
      refuse!("a layer looks like 2:2 or 1:1:canopy, not {}", repr_text(text));
   };
   let wanted = parts.next().unwrap_or(PURPOSES[0]);
   let purpose = PURPOSES.into_iter().find(|purpose| *purpose == wanted);

   match purpose {
      Some(purpose) if (0..=MAX_BG).contains(&bg) && (0..=MAX_PRIORITY).contains(&priority) => {
         Ok(LayerSpec {
            bg,
            priority,
            purpose,
         })
      }
      _ => refuse!(
         "{}: BG and priority are 0-3; purposes are {}",
         repr_text(text),
         PURPOSES.join(", ")
      ),
   }
}

fn dictionary(given: &Arguments) -> Outcome<u8> {
   let show = |world: &World, map: &Json| {
      let form = if map_dictionary::uses_all(map) {
         "every metatile of its tilesets (all)"
      } else {
         "the metatiles painted (list)"
      };
      let count = map_dictionary::names(map, &|tileset| world.metatile_names(tileset)).len();
      println!("dictionary: {form}, {count} of {MAX_METATILES} entries");
   };

   let Some(form) = given.maybe("form") else {
      let world = open(given)?;
      show(&world, &world.map(given.text("map"))?.data());
      return Ok(DONE);
   };

   edit(given, "Dictionary", |world, map| {
      map_dictionary::set_uses_all(map, form == "all", &|tileset| world.metatile_names(tileset))?;
      show(world, map);
      Ok(())
   })
}

fn paint(map: &mut Json, layer: usize, area: CellArea, tile: Option<usize>) -> Outcome<()> {
   for cell in area.cells() {
      map_cells::paint(map, layer, cell, tile)?;
   }

   println!("{} cells", area.count());
   Ok(())
}

fn attributes(given: &Arguments) -> Outcome<u8> {
   let numbers: Vec<(AttributeField, i64)> = NUMBER_FIELDS
      .into_iter()
      .filter_map(|field| Some((field, given.maybe_whole(field.name())?)))
      .collect();
   let (behavior, encounter) = (given.maybe("behavior"), given.maybe("encounter"));

   if numbers.is_empty() && behavior.is_none() && encounter.is_none() {
      refuse!("give --collision, --elevation, --behavior, --encounter, --slot and/or --env");
   }

   edit(given, "Cells", |world, map| {
      let mut values = numbers;

      if let Some(name) = behavior {
         let index = map_dictionary::behavior_index(map, name, &world.behavior_names())?;
         values.push((AttributeField::Behavior, index));
      }

      if let Some(answer) = encounter {
         values.push((AttributeField::Encounter, i64::from(answer == "yes")));
      }

      // The values fit their fields, whether or not a cell takes them.
      for &(field, value) in &values {
         field.with(DEFAULT_CELL, value)?;
      }

      let mut count = 0;

      for cell in area_of(given)?.cells() {
         if map_cells::is_painted(map, cell) {
            count += 1;

            for &(field, value) in &values {
               map_cells::set_attribute(map, cell, field, value)?;
            }
         }
      }

      map_dictionary::compact_behaviors(map)?;
      println!("{count} cells");
      Ok(())
   })
}

fn border(given: &Arguments) -> Outcome<u8> {
   let (w, h) = (given.whole("width"), given.whole("height"));
   let metatiles = given.list("metatiles");
   let wanted = w.saturating_mul(h);

   if metatiles.len() as i64 != wanted {
      refuse!("a {w}x{h} border takes {wanted} metatiles");
   }

   edit(given, "Border", |world, map| {
      let layer = layer_of(map, given.maybe_whole("bg"))?;
      let names = |tileset: &str| world.metatile_names(tileset);
      map_border::resize(map, w, h)?;
      let cells = CellArea::new(0, 0, w as i32, h as i32).cells();

      for (cell, metatile) in cells.zip(&metatiles) {
         match metatile.as_str() {
            BLANK => map_border::clear(map, layer, &[cell])?,
            name => map_border::paint(map, layer, &[cell], &Stamp::single(name), cell, &names)?,
         }
      }

      Ok(())
   })
}

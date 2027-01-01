//! `capsule-studio tileset ...`: a world's tilesets, their sheets, metatiles and places.

use std::path::Path;

use studio_core::compilers::png_file;
use studio_core::compilers::tile::TILE_SIZE;
use studio_core::compilers::world::rules::plain_text;
use studio_core::documents::DocumentRef;
use studio_core::drawing;
use studio_core::json::{Json, repr_text};
use studio_core::worlds::tileset_place::{self, EntryParts};
use studio_core::worlds::{World, tilesets};
use studio_core::{Outcome, refuse};

use super::common::stem;
use super::world::{open, save_checked};
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Metatiles in a row of `tileset render` when no number is given.
const RENDER_COLUMNS: i64 = 8;

/// How much `tileset render` enlarges its picture.
const RENDER_SCALE: usize = 2;

/// The word that takes the transparent color away.
const NO_COLOR: &str = "none";

/// The parts of a fixed tileset's place that are texts; the others are numbers.
const PLACE_TEXT: &str = "sheet";

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("tileset", "tilesets");
   group.argument("world");
   group.argument("tileset");
   group.commands_named("ACTION");
   group
      .command("new", "add an empty tileset to the world")
      .run(|given| {
         let world = open(given)?;
         world.add_tileset(given.text("tileset"))?;
         save_checked(&world)?;
         Ok(DONE)
      });
   register_sheets(group);

   let command = group.command("render", "draw every metatile of the tileset to a PNG");
   command.argument("output");
   command.argument("--columns").whole().default(RENDER_COLUMNS);
   command.run(render);

   register_places(group);
   register_metatiles(group);
   super::tile_animation::register(group);
}

fn register_sheets(group: &mut Parser) {
   let command = group.command(
      "import-sheet",
      "add a PNG tile sheet (palette chosen from its colors)",
   );
   command.argument("image");
   command
      .argument("--name")
      .help("sheet name (default: the file name)");
   command
      .argument("--metatiles")
      .flag()
      .help("also add one metatile per non-empty 16x16 block");
   command
      .argument("--transparent")
      .metavar("COLOR")
      .help("color that becomes transparent, like \"#ff00ff\"");
   command.run(import_sheet);

   let command = group.command("transparent", "set (or clear) an image sheet's transparent color");
   command.argument("sheet");
   command.argument("color").help("like \"#ff00ff\", or none");
   command.run(|given| {
      let world = open(given)?;
      let color = given.text("color").to_lowercase();
      let sheet = given.text("sheet");
      let wanted = (color != NO_COLOR).then_some(given.text("color"));
      world
         .tileset(given.text("tileset"))?
         .edit("Transparent color", |data| {
            tilesets::set_transparent(data, sheet, wanted)
         })?;
      save_compiled(&world, given.text("tileset"))?;
      println!("sheet {sheet}: transparent {color}");
      Ok(DONE)
   });
}

fn register_places(group: &mut Parser) {
   let command = group.command(
      "place",
      "show or set a fixed tileset's placement (a tileset without one becomes fixed)",
   );

   for &key in tileset_place::KEYS {
      let argument = command.argument(&format!("--{key}"));

      if key != PLACE_TEXT {
         argument.whole();
      }
   }

   command.run(place);

   let command = group.command(
      "indexed-sheet",
      "add an indexed sheet: a palette PNG used as its indices",
   );
   command.argument("image");
   command
      .argument("--name")
      .help("sheet name (default: the file name)");
   command.run(|given| {
      let image = Path::new(given.text("image"));
      let name = sheet_name(given, image);
      let mut added = String::new();
      change(given, "Import indexed sheet", |document| {
         added = tilesets::add_indexed_sheet(document, &name, image)?;
         Ok(())
      })?;
      println!("sheet {added}");
      Ok(DONE)
   });

   let command = group.command(
      "bank",
      "set one color of a fixed tileset's palette bank (banks up to it are added)",
   );
   command
      .argument("bank")
      .whole()
      .help("the tileset's bank, 0 up (VRAM bank: the placement's palette + it)");
   command.argument("entry").whole().help("0-15");
   command.argument("color").help("like \"#208020\"");
   command.run(|given| {
      let (bank, entry, color) = (given.whole("bank"), given.whole("entry"), given.text("color"));
      edit(given, "Bank color", |data| {
         tileset_place::set_bank_color(data, bank, entry, color)
      })?;
      println!("bank {bank} entry {entry}: {}", color.to_lowercase());
      Ok(DONE)
   });

   let command = group.command("bank-remove", "remove a fixed tileset's last palette bank");
   command.run(|given| {
      let world = edit(given, "Remove bank", tileset_place::remove_last_bank)?;
      let document = world.tileset(given.text("tileset"))?;
      println!(
         "{} bank(s) listed",
         tileset_place::bank_colors(&document.data()).len()
      );
      Ok(DONE)
   });
}

fn register_metatiles(group: &mut Parser) {
   let command = group.command(
      "metatile-add",
      "add a fixed tileset's metatile of four raw tilemap entries",
   );
   command.argument("name");
   command
      .argument("--entries")
      .exactly(studio_core::worlds::format::METATILE_TILES)
      .prefixed()
      .metavar("ENTRY")
      .help("top-left top-right bottom-left bottom-right (numbers; 0x... too)");
   command.run(|given| {
      let mut added = String::new();
      edit(given, "New metatile", |data| {
         let entries = given.maybe_wholes("entries");
         added = tileset_place::add_metatile(data, given.text("name"), entries.as_deref())?;
         Ok(())
      })?;
      println!("metatile {added}");
      Ok(DONE)
   });

   let command = group.command("entry", "set one raw entry of a fixed tileset's metatile");
   command.argument("metatile");
   command
      .argument("slot")
      .whole()
      .help("0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right");
   command.argument("tile").whole().help("VRAM tile");
   command.argument("--bank").whole().default(0);
   command.argument("--hflip").flag();
   command.argument("--vflip").flag();
   command.run(|given| {
      let (metatile, slot) = (given.text("metatile"), given.whole("slot"));
      let parts = EntryParts {
         tile: given.whole("tile"),
         is_mirrored: given.flag("hflip"),
         is_upturned: given.flag("vflip"),
         bank: given.whole("bank"),
      };
      let entry = parts.entry()?;
      edit(given, "Set entry", |data| {
         tileset_place::set_entry(data, metatile, slot, entry)
      })?;
      println!("{metatile} slot {slot}: entry 0x{entry:04X}");
      Ok(DONE)
   });

   let command = group.command(
      "metatile-remove",
      "remove a metatile (maps with an \"all\" dictionary are renumbered)",
   );
   command.argument("metatile");
   command.run(|given| {
      let metatile = given.text("metatile");
      edit(given, "Delete metatile", |data| {
         tilesets::remove_metatile(data, metatile)
      })?;
      println!("removed {metatile}");
      Ok(DONE)
   });
}

/// Runs a change of the tileset; the maps that show all its metatiles follow. The world is saved when it compiles.
pub fn change(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&DocumentRef) -> Outcome<()>,
) -> Outcome<World> {
   let world = open(given)?;
   world.edit_tileset(given.text("tileset"), label, change)?;
   save_checked(&world)?;
   Ok(world)
}

/// A [`change`] of the tileset's manifest.
pub fn edit(given: &Arguments, label: &str, edit: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<World> {
   change(given, label, |document| document.edit(label, edit))
}

/// The name a new sheet should have.
fn sheet_name(given: &Arguments, image: &Path) -> String {
   match given.maybe("name").filter(|name| !name.is_empty()) {
      Some(name) => name.to_string(),
      None => stem(image),
   }
}

/// Saves the world when the tileset compiles, with a picture of its metatiles.
fn save_compiled(world: &World, tileset: &str) -> Outcome<()> {
   let compiled = world.compiled_tileset(tileset)?;

   if !compiled.metatiles.is_empty() {
      world.compiled_preview(tileset, &world.companions(tileset))?;
   }

   world.save_all()
}

fn import_sheet(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let tileset = given.text("tileset");
   let document = world.tileset(tileset)?;
   let file = Path::new(given.text("image"));
   let image = png_file::read(file)?;
   let (columns, rows) = (image.w / TILE_SIZE, image.h / TILE_SIZE);
   let name = document.step("Import sheet", || {
      let name = tilesets::add_image_sheet(&document, &sheet_name(given, file), image)?;

      if let Some(color) = given.maybe("transparent").filter(|color| !color.is_empty()) {
         document.edit("Transparent color", |data| {
            tilesets::set_transparent(data, &name, Some(color))
         })?;
      }

      Ok(name)
   })?;
   let mut added = 0;

   if given.flag("metatiles") {
      let compiled = world.compiled_tileset(tileset)?;
      let Some(sheet) = compiled.sheets.get(&name) else {
         refuse!("no sheet {}", repr_text(&name));
      };
      added = document
         .edit("Metatiles from sheet", |data| {
            tilesets::metatiles_from_sheet(data, sheet)
         })?
         .len();
   }

   save_compiled(&world, tileset)?;
   println!("sheet {name}: {columns}x{rows} tiles, {added} metatiles added");
   Ok(DONE)
}

fn render(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let tileset = given.text("tileset");
   let output = given.text("output");

   if world.compiled_tileset(tileset)?.metatiles.is_empty() {
      refuse!("the tileset has no metatiles");
   }

   let companions = world.companions(tileset);
   let preview = world.compiled_preview(tileset, &companions)?;
   let columns = usize::try_from(given.whole("columns")).unwrap_or_default();
   let picture = drawing::metatile_table(&preview, columns).enlarged(RENDER_SCALE);

   // A fixed tileset's entries may draw tiles of the tilesets that maps load with it.
   if tileset_place::is_fixed(&world.tileset(tileset)?.data()) {
      println!("drawn with {}", companions.join(", "));
   }

   png_file::write(Path::new(output), &picture)?;
   println!("wrote {output} ({} metatiles)", preview.metatiles.len());
   Ok(DONE)
}

fn place(given: &Arguments) -> Outcome<u8> {
   let part = |key: &str| -> Option<Json> {
      match key {
         PLACE_TEXT => given.maybe(key).map(Json::from),
         _ => given.maybe_whole(key).map(Json::from),
      }
   };
   let parts: Vec<(&str, Json)> = tileset_place::KEYS
      .iter()
      .copied()
      .filter_map(|key| Some((key, part(key)?)))
      .collect();
   let world = if parts.is_empty() {
      open(given)?
   } else {
      edit(given, "Placement", |data| tileset_place::set(data, &parts))?
   };
   let document = world.tileset(given.text("tileset"))?;
   let data = document.data();
   let Some(place) = tileset_place::of(&data) else {
      println!("not fixed");
      return Ok(DONE);
   };
   let shown = |key: &&str| {
      let value = place.get(key).map_or("None".to_string(), plain_text);
      format!("{key} {value}")
   };
   let shown: Vec<String> = tileset_place::KEYS.iter().map(shown).collect();
   println!("{}", shown.join(", "));
   Ok(DONE)
}

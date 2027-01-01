//! `capsule-studio door ...`: door animations, their frames, cells, timing, sounds and exit.

use std::path::Path;

use studio_core::assets::doors::{self, CLOSED_WORD, EntryPlace, LOAD_END_WORD, MOVES, REVERSE_WORD, SHOWS};
use studio_core::assets::{AssetFiles, door_pictures, manifest};
use studio_core::compilers::png_file;
use studio_core::documents::DocumentRef;
use studio_core::json::{Json, repr_text};
use studio_core::python_text::{BY_PREFIX, whole_number};
use studio_core::worlds::World;
use studio_core::worlds::format::Cell;
use studio_core::{Outcome, StudioError, refuse};

use super::common::{edit_and_save, unless_left_out};
use super::text_box::open;
use crate::parser::{self, Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// What parts a width from a height.
const SIZE_SEPARATOR: char = 'x';

/// What parts a cell's places.
const CELL_SEPARATOR: char = ',';

/// What parts a step's frame from its ticks.
const STEP_SEPARATOR: char = ':';

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "door",
      "door animation assets: frames, cells, timing, sounds, exit",
   );
   group
      .argument("manifest")
      .help("asset manifest (capsule.assets/1)");
   group.commands_named("ACTION");
   group.command("list", "the manifest's doors").run(list);

   let command = group.command("show", "one door: timing, sounds, sheet and every cell's entries");
   command.argument("key");
   command.run(|given| {
      let document = open_door(given)?;
      show(&document, given.text("key"))
   });

   let command = group.command(
      "new",
      "add a door that compiles (tiles: an empty shapes sheet of frames)",
   );
   command.argument("key").help("door:NAME");
   command
      .argument("--cells")
      .default("1x1")
      .help("WIDTHxHEIGHT metatiles (default 1x1)");
   command.argument("--show").choices(SHOWS).default(SHOWS[0]);
   command.run(new);

   let command = group.command("remove", "remove a door");
   command.argument("key");
   command.run(remove);

   let command = group.command(
      "cells",
      "a door's size (cells keep their place from the bottom-left anchor)",
   );
   command.argument("key");
   command.argument("size").help("WIDTHxHEIGHT");
   command.run(|given| {
      let document = open_door(given)?;
      let size = pair(given.text("size"), SIZE_SEPARATOR, "the size")?;
      change(given, &document, "Door cells", |data, key, files| {
         doors::set_cells(data, key, size, files)
      })
   });

   let command = group.command("layers", "how many map layers a door draws (1-4)");
   command.argument("key");
   command.argument("count").whole();
   command.run(|given| {
      let document = open_door(given)?;
      change(given, &document, "Door layers", |data, key, files| {
         doors::set_layers(data, key, given.whole("count"), files)
      })
   });

   let command = group.command(
      "show-as",
      "frames as tiles loaded into the map's tile area, or as cell overrides",
   );
   command.argument("key");
   command.argument("show").choices(SHOWS);
   command.run(|given| {
      let document = open_door(given)?;
      change(given, &document, "Door frames", |data, key, files| {
         doors::set_show(data, key, given.text("show"), files)
      })
   });

   register_details(group);
}

/// Adds the commands of a door's fields, entries, steps and pictures.
fn register_details(group: &mut Parser) {
   let command = group.command("set", "exit, load_at, frame_tiles and sounds (- removes one)");
   command.argument("key");
   command
      .argument("--exit")
      .help("the direction a walker arriving on it walks out");
   command
      .argument("--load-at")
      .help("end, or the map tile a tiles door's frames load at");
   command
      .argument("--frame-tiles")
      .whole()
      .help("tiles of one frame of the sheet");
   command
      .argument("--open-sound")
      .help("sound key played when it opens");
   command
      .argument("--close-sound")
      .help("sound key played when it closes");
   command.run(set);

   let command = group.command(
      "entry",
      "one entry of a cell: tK [pB] [h|v|hv] (a frame tile) or a raw map entry",
   );
   command.argument("key");
   command.argument("cell").whole().help("cell index, top row first");
   command.argument("layer").whole();
   command
      .argument("slot")
      .whole()
      .help("0 top-left, 1 top-right, 2 bottom-left, 3 bottom-right");
   command.argument("value").help("e.g. \"t3 p1 h\" or 0x1004");
   command
      .argument("--frame")
      .whole()
      .default("0")
      .help("an override door's frame");
   command.run(|given| {
      let document = open_door(given)?;
      let place = EntryPlace {
         frame: given.whole("frame"),
         cell: given.whole("cell"),
         layer: given.whole("layer"),
         slot: given.whole("slot"),
      };
      let entry = doors::parse_entry(given.text("value"))?;
      change(given, &document, "Door entry", |data, key, files| {
         doors::set_entry(data, key, place, entry, files)
      })
   });

   let command = group.command(
      "steps",
      "opening or closing steps FRAME:TICKS ... (FRAME a number or closed); close reverse: the open steps \
       backwards",
   );
   command.argument("key");
   command.argument("which").choices(MOVES);
   command.argument("steps").some();
   command.run(|given| {
      let document = open_door(given)?;
      let steps = steps(&given.list("steps"))?;
      change(given, &document, "Door steps", |data, key, files| {
         doors::set_steps(data, key, given.text("which"), steps.as_deref(), files)
      })
   });

   let command = group.command(
      "sheet",
      "a tiles door's sheet from an indexed palette PNG (copied beside the manifest)",
   );
   command.argument("key");
   command.argument("image");
   command.run(|given| {
      let document = open_door(given)?;
      let mut copied = String::new();
      change(given, &document, "Door sheet", |data, key, files| {
         copied = doors::set_sheet_image(data, key, Path::new(given.text("image")), files)?;
         Ok(())
      })?;
      println!("copied to {copied}");
      Ok(DONE)
   });

   let command = group.command(
      "render",
      "write a frame to a PNG, alone (gray) or on a map cell (the map's palettes)",
   );
   command.argument("key");
   command.argument("out");
   command
      .argument("--frame")
      .default("0")
      .help("frame index or closed (default 0)");
   command.argument("--world").help("world.json to draw it on");
   command.argument("--map").help("the map");
   command
      .argument("--at")
      .help("X,Y anchor cell (default: the map's first cell bound to the door)");
   command.run(render);
}

/// Opens the manifest and looks for the door.
fn open_door(given: &Arguments) -> Outcome<DocumentRef> {
   let document = open(given)?;
   doors::get(&document.data(), given.text("key"))?;
   Ok(document)
}

/// Prints everything of a door.
fn show(document: &DocumentRef, key: &str) -> Outcome<u8> {
   println!("{}", doors::detailed_lines(document, key)?.join("\n"));
   Ok(DONE)
}

/// Changes the door, saves the manifest and prints the door.
fn change(
   given: &Arguments,
   document: &DocumentRef,
   label: &str,
   change: impl FnOnce(&mut Json, &str, &AssetFiles) -> Outcome<()>,
) -> Outcome<u8> {
   let key = given.text("key");
   let files = AssetFiles::of(document);
   edit_and_save(document, label, |data| change(data, key, &files))?;
   show(document, key)
}

/// Two whole numbers with something between them.
fn pair(text: &str, separator: char, what: &str) -> Outcome<(i64, i64)> {
   let read = || {
      let (first, second) = text.split_once(separator)?;
      Some((parser::whole_number(first)?, parser::whole_number(second)?))
   };
   read().ok_or_else(|| {
      StudioError::new(format!(
         "{what} looks like 1{separator}2, got {}",
         repr_text(text)
      ))
   })
}

/// A whole number of any base.
fn number(text: &str, what: &str) -> Outcome<i64> {
   whole_number(text, BY_PREFIX)
      .map(|number| i64::try_from(number).unwrap_or(i64::MAX))
      .ok_or_else(|| StudioError::new(format!("{what} needs a number, got {}", repr_text(text))))
}

fn list(given: &Arguments) -> Outcome<u8> {
   let lines = doors::lines(&*open(given)?);

   if lines.is_empty() {
      println!("no doors");
   } else {
      println!("{}", lines.join("\n"));
   }

   Ok(DONE)
}

fn new(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let size = pair(given.text("cells"), SIZE_SEPARATOR, "--cells")?;
   change(given, &document, "New door", |data, key, files| {
      doors::new_door(data, key, size, given.text("show"), None, files)
   })
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let document = open_door(given)?;
   let key = given.text("key");
   edit_and_save(&document, "Remove door", |data| manifest::remove(data, key))?;
   println!("removed {key}");
   Ok(DONE)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let document = open_door(given)?;
   let mut fields: Vec<(&str, Option<Json>)> = Vec::new();

   if let Some(exit) = given.maybe("exit") {
      fields.push(("exit", unless_left_out(exit).map(Json::from)));
   }

   if let Some(place) = given.maybe("load_at") {
      let place = match unless_left_out(place) {
         None => None,
         Some(LOAD_END_WORD) => Some(LOAD_END_WORD.into()),
         Some(place) => Some(number(place, "--load-at")?.into()),
      };
      fields.push(("load_at", place));
   }

   if let Some(tiles) = given.maybe_whole("frame_tiles") {
      fields.push(("frame_tiles", Some(tiles.into())));
   }

   let sounds = [("open", "open_sound"), ("close", "close_sound")]
      .map(|(which, argument)| (which, given.maybe(argument)));

   if sounds.iter().any(|(_, sound)| sound.is_some()) {
      let data = document.data();
      let door = doors::get(&data, given.text("key"))?;
      let mut changed = door.get("sounds").cloned().unwrap_or_else(|| Json::object([]));

      for (which, sound) in sounds {
         if let Some(sound) = sound {
            changed.set(which, unless_left_out(sound).map_or(Json::Null, Json::from));
         }
      }

      fields.push(("sounds", Some(changed)));
   }

   if fields.is_empty() {
      refuse!("give --exit, --load-at, --frame-tiles, --open-sound or --close-sound");
   }

   change(given, &document, "Door", |data, key, files| {
      doors::set_fields(data, key, fields, files)
   })
}

/// The steps given on the command line; nothing for "reverse".
fn steps(words: &[String]) -> Outcome<Option<Vec<(Json, i64)>>> {
   if words == [REVERSE_WORD] {
      return Ok(None);
   }

   let steps = words.iter().map(|word| {
      let (frame, ticks) = word.split_once(STEP_SEPARATOR).unwrap_or((word, ""));

      if ticks.is_empty() || !ticks.bytes().all(|digit| digit.is_ascii_digit()) {
         refuse!(
            "a step is FRAME:TICKS (FRAME a number or {CLOSED_WORD}), got {}",
            repr_text(word)
         );
      }

      let frame = if frame == CLOSED_WORD {
         CLOSED_WORD.into()
      } else {
         number(frame, "a step's frame")?.into()
      };
      Ok((frame, ticks.parse().unwrap_or(i64::MAX)))
   });
   steps.collect::<Outcome<_>>().map(Some)
}

fn render(given: &Arguments) -> Outcome<u8> {
   let document = open_door(given)?;
   let (key, out) = (given.text("key"), given.text("out"));
   let data = document.data();
   let files = AssetFiles::of(&document);
   let door = doors::compiled(&data, doors::get(&data, key)?, &files)?;
   let frame = match given.text("frame") {
      CLOSED_WORD => None,
      frame => Some(number(frame, "--frame")?),
   };
   let image = match given.maybe("world").filter(|world| !world.is_empty()) {
      Some(world) => {
         let world = World::open(Path::new(world))?;
         let map = given.maybe("map");
         let Some(map) = map.filter(|map| world.map_names().iter().any(|name| name == map)) else {
            refuse!(
               "--map: the world has no map {}",
               map.map_or("None".to_string(), repr_text)
            );
         };
         let anchor = match given.maybe("at").filter(|at| !at.is_empty()) {
            Some(at) => {
               let (x, y) = pair(at, CELL_SEPARATOR, "--at")?;
               let place = |value: i64| i32::try_from(value).unwrap_or(i32::MAX / 2);
               Cell {
                  x: place(x),
                  y: place(y),
               }
            }
            None => match door_pictures::bound_cell(&world, map, key)? {
               Some(cell) => cell,
               None => refuse!("no cell of {map} is bound to {key}; give --at X,Y"),
            },
         };
         door_pictures::on_map(&world, map, anchor, &door, frame, door_pictures::MARGIN)?
      }
      None => door_pictures::alone(&door, frame, &door_pictures::gray_palettes(), None),
   };
   png_file::write(Path::new(out), &image)?;
   println!("wrote {out} ({}x{})", image.w, image.h);
   Ok(DONE)
}

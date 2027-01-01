//! The commands of `capsule-studio tileset` for tile animations and their targets.

use studio_core::compilers::tileset_compiler::DEFAULT_ANIMATION_PERIOD;
use studio_core::compilers::world::rules::{is_truthy, plain_text};
use studio_core::json::{Json, repr_text};
use studio_core::python_text::{BY_PREFIX, whole_number};
use studio_core::worlds::{tile_animations, tileset_place};
use studio_core::{Outcome, refuse};

use super::tileset::edit;
use super::world::open;
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// The word that takes a field away, so it has its default.
const REMOVE: &str = "-";

/// Words for on and off.
const ON_WORDS: [&str; 3] = ["on", "yes", "true"];
const OFF_WORDS: [&str; 3] = ["off", "no", "false"];

/// Adds the commands to the tileset group.
pub fn register(group: &mut Parser) {
   group
      .command("animations", "list the tileset's tile animations")
      .run(list);

   let command = group.command("animation-add", "add a tile animation");
   command.argument("name");
   command.argument("frames").help("the frame sheet");
   field_arguments(command);
   command.run(add);

   let command = group.command(
      "animation-set",
      "change a tile animation (- removes a field: its default)",
   );
   command.argument("index").whole();
   command.argument("--name");
   command.argument("--frames");
   field_arguments(command);
   command.run(|given| {
      let fields = fields(given)?;

      if fields.is_empty() {
         refuse!("give the fields to change (--phase, --on-shift, ...)");
      }

      edit(given, "Animation", |data| {
         tile_animations::set(data, index(given)?, &fields)
      })
      .and_then(|world| {
         println!(
            "{}",
            describe(&world.tileset(given.text("tileset"))?.data(), index(given)?)
         );
         Ok(DONE)
      })
   });

   let command = group.command("animation-remove", "remove a tile animation");
   command.argument("index").whole();
   command.run(|given| {
      edit(given, "Remove animation", |data| {
         tile_animations::remove(data, index(given)?)
      })?;
      println!("removed animation {}", given.whole("index"));
      Ok(DONE)
   });
   register_targets(group);
}

fn field_arguments(command: &mut Parser) {
   let arguments = [
      (
         "--tiles",
         "first tile, \"sheet:index\" (a tileset that is not fixed)",
      ),
      (
         "--at",
         "first tile counted from the placement's (a fixed tileset)",
      ),
      ("--count", "tiles replaced"),
      ("--period", "display frames per frame"),
      (
         "--phase",
         "frames into the period at map entry (- lets the compiler spread it)",
      ),
      ("--from-sheet", "on: no frame at entry"),
      ("--on-shift", "keep, reload or restart"),
   ];

   for (name, help) in arguments {
      command.argument(name).help(help);
   }
}

fn register_targets(group: &mut Parser) {
   let command = group.command(
      "targets",
      "list an animation's targets (tile, offset, phase) and the ROM they save",
   );
   command.argument("index").whole();
   command
      .argument("--at-frame")
      .whole()
      .help("also say which frame each target shows on this display frame");
   command.run(list_targets);

   let command = group.command(
      "target-add",
      "add a target: the same frames on other tiles, from a frame offset",
   );
   command.argument("index").whole();
   command
      .argument("first")
      .help("its first tile: \"sheet:index\", or a fixed tileset's tile of the placement");
   command
      .argument("--offset")
      .whole()
      .default(0)
      .help("the frame it shows while target 0 shows frame 0");
   command
      .argument("--phase")
      .whole()
      .help("frames into the period at map entry (default: the animation's)");
   command.run(|given| {
      edit(given, "Add target", |data| {
         let first = first_tile(data, given.text("first"))?;
         let (offset, phase) = (given.whole("offset"), given.maybe_whole("phase"));
         tile_animations::add_target(data, index(given)?, first, offset, phase).map(drop)
      })?;
      println!("animation {}: target added", given.whole("index"));
      Ok(DONE)
   });

   let command = group.command(
      "target-set",
      "change a target's tile, offset or phase (- removes the phase)",
   );
   command.argument("index").whole();
   command.argument("target").whole();
   command.argument("--first").help("its first tile");
   command.argument("--offset").whole();
   command.argument("--phase");
   command.run(|given| {
      edit(given, "Change target", |data| {
         let fields = target_fields(given, data)?;
         tile_animations::set_target(data, index(given)?, target(given)?, &fields)
      })?;
      let (animation, target) = (given.whole("index"), given.whole("target"));
      println!("animation {animation}: target {target} changed");
      Ok(DONE)
   });

   let command = group.command(
      "target-remove",
      "remove a target (the last one at offset 0: the one-target form)",
   );
   command.argument("index").whole();
   command.argument("target").whole();
   command.run(|given| {
      edit(given, "Remove target", |data| {
         tile_animations::remove_target(data, index(given)?, target(given)?)
      })?;
      let (animation, target) = (given.whole("index"), given.whole("target"));
      println!("animation {animation}: target {target} removed");
      Ok(DONE)
   });
}

/// The animation a command names.
fn index(given: &Arguments) -> Outcome<usize> {
   let number = given.whole("index");
   usize::try_from(number).or_else(|_| refuse!("no animation {number}"))
}

/// The target a command names.
fn target(given: &Arguments) -> Outcome<usize> {
   let number = given.whole("target");
   usize::try_from(number).or_else(|_| refuse!("no target {number}"))
}

fn number(option: &str, text: &str) -> Outcome<Json> {
   match whole_number(text, BY_PREFIX).and_then(|number| i64::try_from(number).ok()) {
      Some(number) => Ok(number.into()),
      None => refuse!("{option} needs a number, got {}", repr_text(text)),
   }
}

/// A target's first tile: a number in a fixed tileset, "sheet:index" in another one.
fn first_tile(tileset: &Json, text: &str) -> Outcome<Json> {
   if tileset_place::is_fixed(tileset) {
      number("first", text)
   } else {
      Ok(text.into())
   }
}

/// The animation's fields a command gives; null takes one away.
fn fields(given: &Arguments) -> Outcome<Vec<(&'static str, Json)>> {
   let mut fields = Vec::new();

   for key in ["name", "frames", "tiles"] {
      if let Some(text) = given.maybe(key) {
         fields.push((key, if text == REMOVE { Json::Null } else { text.into() }));
      }
   }

   for key in ["at", "count", "period", "phase"] {
      match given.maybe(key) {
         Some(REMOVE) => fields.push((key, Json::Null)),
         Some(text) => fields.push((key, number(&format!("--{key}"), text)?)),
         None => {}
      }
   }

   if let Some(word) = given.maybe("from_sheet") {
      if !ON_WORDS.contains(&word) && !OFF_WORDS.contains(&word) {
         refuse!("--from-sheet needs on or off, got {}", repr_text(word));
      }

      fields.push(("from_sheet", ON_WORDS.contains(&word).into()));
   }

   if let Some(word) = given.maybe("on_shift") {
      fields.push(("on_shift", if word == REMOVE { Json::Null } else { word.into() }));
   }

   Ok(fields)
}

fn target_fields(given: &Arguments, tileset: &Json) -> Outcome<Vec<(&'static str, Json)>> {
   let mut fields = Vec::new();

   if let Some(first) = given.maybe("first") {
      fields.push((tile_animations::first_key(tileset), first_tile(tileset, first)?));
   }

   if let Some(offset) = given.maybe_whole("offset") {
      fields.push(("offset", offset.into()));
   }

   match given.maybe("phase") {
      Some(REMOVE) => fields.push(("phase", Json::Null)),
      Some(text) => fields.push(("phase", number("--phase", text)?)),
      None => {}
   }

   if fields.is_empty() {
      refuse!("give --first, --offset or --phase");
   }

   Ok(fields)
}

fn text_or(from: &Json, key: &str, missing: &str) -> String {
   from.get(key).map_or(missing.to_string(), plain_text)
}

/// An animation as a line of text.
fn describe(tileset: &Json, index: usize) -> String {
   let Some(animation) = tile_animations::of(tileset).get(index) else {
      return String::new();
   };
   let targets = tile_animations::targets(animation).len();
   let first = if targets > 0 {
      format!("{targets} targets")
   } else if tileset_place::is_fixed(tileset) {
      format!("at {}", text_or(animation, "at", "0"))
   } else {
      format!("tiles {}", text_or(animation, "tiles", "None"))
   };
   let from_sheet = if is_truthy(animation.get("from_sheet")) {
      ", from sheet"
   } else {
      ""
   };
   let on_shift = animation
      .get("on_shift")
      .filter(|word| is_truthy(Some(word)))
      .map(|word| format!(", on shift {}", plain_text(word)))
      .unwrap_or_default();
   format!(
      "{index} {}: {first}, {} tile(s), frames {}, period {}, phase {}{from_sheet}{on_shift}",
      text_or(animation, "name", "?"),
      text_or(animation, "count", "1"),
      text_or(animation, "frames", "None"),
      text_or(animation, "period", &DEFAULT_ANIMATION_PERIOD.to_string()),
      text_or(animation, "phase", "auto"),
   )
}

fn list(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?.tileset(given.text("tileset"))?;
   let tileset = document.data();
   let count = tile_animations::of(&tileset).len();

   if count == 0 {
      println!("no animations");
   }

   (0..count).for_each(|index| println!("{}", describe(&tileset, index)));
   Ok(DONE)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let mut fields = fields(given)?;
   fields.retain(|(key, value)| !value.is_null() && !matches!(*key, "name" | "frames"));
   let mut added = 0;
   let world = edit(given, "Add animation", |data| {
      added = tile_animations::add(data, given.text("name"), given.text("frames"), &fields)?;
      Ok(())
   })?;
   let document = world.tileset(given.text("tileset"))?;
   println!("{}", describe(&document.data(), added));
   Ok(DONE)
}

fn list_targets(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let document = world.tileset(given.text("tileset"))?;
   let tileset = document.data();
   let index = index(given)?;
   let Some(animation) = tile_animations::of(&tileset).get(index) else {
      refuse!("no animation {index}");
   };
   let key = tile_animations::first_key(&tileset);
   let compiled = world.compiled_tileset(given.text("tileset"));
   let frames = match (&compiled, given.maybe_whole("at_frame")) {
      (Ok(compiled), Some(time)) => compiled
         .animations
         .get(index)
         .map(|animation| tile_animations::frames_at(animation, time))
         .unwrap_or_default(),
      _ => Vec::new(),
   };
   let own = [Json::object([
      (key, animation.get(key).cloned().unwrap_or_default()),
      ("phase", animation.get("phase").cloned().unwrap_or_default()),
   ])];
   let targets = match tile_animations::targets(animation) {
      [] => &own[..],
      targets => targets,
   };

   for (i, target) in targets.iter().enumerate() {
      let phase = target.get("phase").or(animation.get("phase"));
      let phase = phase
         .filter(|phase| !phase.is_null())
         .map_or("auto".to_string(), plain_text);
      let shows = frames
         .get(i)
         .map(|frame| format!(", shows frame {frame}"))
         .unwrap_or_default();
      println!(
         "target {i}: {key} {}, offset {}, phase {phase}{shows}",
         text_or(target, key, "None"),
         text_or(target, "offset", "0")
      );
   }

   match compiled {
      Ok(compiled) => println!(
         "frames stored once: the tileset's targets save {} bytes",
         tile_animations::bytes_saved(&compiled)
      ),
      Err(problem) => println!("error: {problem}"),
   }

   Ok(DONE)
}

//! `capsule-studio sprite ...`: sprite frames, steps and animations.

use std::path::Path;

use studio_core::assets::manifest::{self, AssetFiles};
use studio_core::assets::pictures::{self, Fit, Transparency};
use studio_core::assets::sprites::{self, NewImage, NewSteps};
use studio_core::compilers::{PixelImage, png_file};
use studio_core::documents::{ASSETS_SCHEMA, Document, DocumentRef};
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, refuse};

use super::common;
use crate::commands::assets::report;
use crate::parser::{Arguments, Parser, whole_number};

/// The words for a step's flips, in the order of their numbers.
const FLIP_WORDS: [&str; 4] = ["none", "h", "v", "hv"];
/// What the user reads for them.
const FLIP_NAMES: [&str; 4] = ["none", "horizontally", "vertically", "both ways"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("sprite", "sprite frames, durations and animations");
   group.commands_named("ACTION");

   let command = group.command("new", "add an empty sprite");
   command.argument("manifest");
   command.argument("key").help("e.g. \"sprite:HERO WALK\"");
   command
      .argument("--size")
      .default("32x32")
      .help("OBJ size, e.g. 32x32 (default)");
   command.run(new);

   let command = group.command("import", "add PNG frames, one step each");
   command.argument("manifest");
   command.argument("key");
   command.argument("images").some().help("PNG files, in order");
   command.argument("--create").metavar("SIZE").help(
      "create the sprite first; SIZE like 32x32, or 'auto' for the smallest OBJ size the first image fits",
   );
   command
      .argument("--duration")
      .whole()
      .default(sprites::DEFAULT_DURATION)
      .help("display frames per step");
   command
      .argument("--fit")
      .choices(Fit::WORDS.map(|(word, _)| word))
      .default("center")
      .help("how other sizes are fitted");
   command
      .argument("--transparent")
      .default("alpha")
      .metavar("MODE")
      .help("'alpha' (default), 'corner' (top-left pixel's color) or a color like #ff00ff");
   command
      .argument("--anim")
      .whole()
      .default(0)
      .help("animation index");
   command
      .argument("--at")
      .whole()
      .help("insert before this step (default: append)");
   command.run(import);

   let command = group.command("duration", "set step durations");
   command.argument("manifest");
   command.argument("key");
   command.argument("frames").whole().help("display frames, 1-255");
   steps_and_animation(command);
   command.run(duration);

   let command = group.command("loop", "make an animation loop or hold its last step");
   command.argument("manifest");
   command.argument("key");
   command.argument("mode").choices(["on", "off"]);
   command.argument("--anim").whole().default(0);
   command.run(set_loop);

   let command = group.command("remove", "remove steps (frames no longer shown are dropped)");
   command.argument("manifest");
   command.argument("key");
   command.argument("steps").help("steps like \"0,2-4\"");
   command.argument("--anim").whole().default(0);
   command.run(remove);

   let command = group.command("show", "list frames and steps");
   command.argument("manifest");
   command.argument("key");
   command.run(show);

   let command = group.command(
      "sheet",
      "write the frames as the GBA will show them, side by side, to a PNG",
   );
   command.argument("manifest");
   command.argument("key");
   command.argument("output");
   command.argument("--scale").whole().default(1);
   command.run(sheet);

   let command = group.command("flips", "mirror steps: none, h, v or hv");
   command.argument("manifest");
   command.argument("key");
   command.argument("value").choices(FLIP_WORDS);
   steps_and_animation(command);
   command.run(flips);

   let command = group.command("stream", "keep only the shown frame in VRAM, on or off");
   command.argument("manifest");
   command.argument("key");
   command.argument("mode").choices(["on", "off"]);
   command.run(stream);

   let command = group.command(
      "step-table",
      "the walk animations' step table: FIRST_STAND SECOND_STAND AFTER_SECOND AFTER_FIRST, or - to remove it",
   );
   command.argument("manifest");
   command.argument("key");
   command.argument("entries").some();
   command.run(step_table);

   let command = group.command(
      "sheet-frames",
      "add every frame of an indexed sheet, its palette indices as they are",
   );
   command.argument("manifest");
   command.argument("key");
   command
      .argument("image")
      .help("a palette PNG of frames of the sprite's size (copied next to the manifest)");
   command.argument("--anim").whole().default(0);
   command
      .argument("--duration")
      .whole()
      .default(sprites::DEFAULT_DURATION);
   command.run(sheet_frames);

   super::grid::register(group);
}

fn steps_and_animation(command: &mut Parser) {
   command
      .argument("--steps")
      .default("all")
      .help("steps like \"0,2-4\" (default: all)");
   command.argument("--anim").whole().default(0);
}

/// Opens the manifest a command names; a new one when there is no file.
pub fn open(given: &Arguments) -> Outcome<DocumentRef> {
   common::open_or_new(Path::new(given.text("manifest")), ASSETS_SCHEMA)
}

fn sprite(document: &Document, key: &str) -> Outcome<Json> {
   let asset = manifest::get(&document.data(), key)?.clone();

   if asset.text("kind") != Some("sprite") {
      let kind = plain(asset.get("kind").unwrap_or(&Json::Null));
      refuse!("{} is a {kind}, not a sprite", repr_text(key));
   }

   Ok(asset)
}

fn rows(given: &Arguments, asset: &Json) -> Outcome<Vec<usize>> {
   let count = sprites::steps(asset, given.whole("anim"))?.len();
   common::steps(given.text("steps"), count)
}

fn new(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let (w, h) = common::size(given.text("size"))?;
   document.edit("New sprite", |data| sprites::new_sprite(data, key, w, h, None))?;
   document.save()?;
   println!("added {key} ({w}x{h})");
   Ok(0)
}

fn import(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let paths = given.list("images");
   let raw: Vec<PixelImage> = paths
      .iter()
      .map(|path| png_file::read(Path::new(path)))
      .collect::<Outcome<_>>()?;
   let transparency = match given.text("transparent") {
      "alpha" => Transparency::Alpha,
      "corner" => Transparency::Corner,
      color => Transparency::Color(common::color(color)?),
   };
   let way = Fit::of(given.text("fit")).unwrap_or_default();
   let files = AssetFiles::of(&document);
   let rows = document.edit("Import frames", |data| {
      if let Some(size) = given.maybe("create").filter(|size| !size.is_empty()) {
         let (w, h) = match (size, raw.first()) {
            ("auto", Some(first)) => {
               let (w, h) = sprites::smallest_size(first.w, first.h);
               (w as i64, h as i64)
            }
            _ => common::size(size)?,
         };
         sprites::new_sprite(data, key, w, h, None)?;
      }

      let asset = manifest::get(data, key)?;

      if asset.text("kind") != Some("sprite") {
         let kind = plain(asset.get("kind").unwrap_or(&Json::Null));
         refuse!("{} is a {kind}, not a sprite", repr_text(key));
      }

      let side = |name| {
         let side = asset.integer(name).and_then(|side| usize::try_from(side).ok());
         side.unwrap_or_default()
      };
      let (w, h) = (side("width"), side("height"));
      let images = raw.iter().zip(&paths).map(|(image, path)| NewImage {
         image: pictures::prepare(image, w, h, way, transparency),
         name: Some(common::stem(Path::new(path))),
      });
      let place = NewSteps {
         animation: given.whole("anim"),
         before: given.maybe_whole("at"),
         duration: given.whole("duration"),
      };
      sprites::add_images(data, &files, key, images.collect(), place)
   })?;
   let report = report(&document, key)?;
   document.save()?;
   print_added(key, &rows);

   if let Some(problem) = report.error {
      println!("warning: {problem}");
      return Ok(1);
   }

   let (used, limit) = sprites::tile_budget(manifest::get(&document.data(), key)?);
   println!("{used}/{limit} tiles");
   Ok(0)
}

fn print_added(key: &str, rows: &sprites::Rows) {
   if rows.is_empty() {
      println!("{key}: nothing added");
   } else {
      println!("{key}: added steps {}-{}", rows.start, rows.end - 1);
   }
}

fn duration(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let rows = rows(given, &sprite(&document, key)?)?;
   let frames = given.whole("frames");
   document.edit("Set duration", |data| {
      sprites::set_durations(data, key, &rows, frames, given.whole("anim"))
   })?;
   document.save()?;
   println!(
      "{} steps: {frames} frames ({} ms)",
      rows.len(),
      sprites::milliseconds(frames)
   );
   Ok(0)
}

fn set_loop(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   sprite(&document, key)?;
   document.edit("Loop", |data| {
      sprites::set_loop(data, key, given.text("mode") == "on", given.whole("anim"))
   })?;
   document.save()?;
   Ok(0)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let rows = rows(given, &sprite(&document, key)?)?;
   document.edit("Remove steps", |data| {
      sprites::remove_steps(data, key, &rows, given.whole("anim"))
   })?;
   document.save()?;
   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let asset = sprite(&document, key)?;
   let (used, limit) = sprites::tile_budget(&asset);
   let shown = |name| plain(asset.get(name).unwrap_or(&Json::Null));
   println!(
      "{key}: {}x{}, {} frames, {used}/{limit} tiles",
      shown("width"),
      shown("height"),
      asset.entries("frames").len()
   );

   for (number, frame) in asset.entries("frames").iter().enumerate() {
      let image = frame.get("image").map_or("shapes".to_string(), plain);
      println!("  frame {number}: {image}");
   }

   for (number, animation) in asset.entries("animations").iter().enumerate() {
      let number = number as i64;
      let end = if animation.get("loop").is_none_or(Json::is_true) {
         "loops"
      } else {
         "holds"
      };
      let total = sprites::total_duration(&asset, number)?;
      println!(
         "  animation {number} ({end}, {total} frames, {} ms):",
         sprites::milliseconds(total)
      );

      for (row, step) in sprites::steps(&asset, number)?.iter().enumerate() {
         let flip = step.flip.as_integer().and_then(|flip| usize::try_from(flip).ok());
         let flip = flip
            .and_then(|flip| FLIP_NAMES.get(flip))
            .filter(|_| step.flip.is_true());
         let flip = flip.map_or(String::new(), |name| format!(", mirrored {name}"));
         println!(
            "    step {row}: frame {}, {} frames ({} ms){flip}",
            plain(&step.frame),
            plain(&step.duration),
            sprites::milliseconds(step.duration.as_integer().unwrap_or_default())
         );
      }
   }

   if asset.get("stream").and_then(Json::as_bool) == Some(true) {
      println!("  streamed: only the shown frame is in VRAM");
   }

   if let Some(table) = asset.list("steps") {
      let entries: Vec<String> = table.iter().map(plain).collect();
      println!("  step table: {}", entries.join(", "));
   }

   if let Some(problem) = report(&document, key)?.error {
      println!("  error: {problem}");
      return Ok(1);
   }

   Ok(0)
}

fn sheet(given: &Arguments) -> Outcome<u8> {
   const CHECKER_SQUARE: usize = 4;
   const CHECKER_LIGHT: u8 = 160;
   const CHECKER_DARK: u8 = 110;
   let document = open(given)?;
   let key = given.text("key");
   let count = sprite(&document, key)?.entries("frames").len();
   let report = report(&document, key)?;
   let compiled = report.sprite_or_problem()?;
   let (w, h) = compiled.pixels;
   let scale = usize::try_from(given.whole("scale")).unwrap_or_default().max(1);
   let mut picture = PixelImage::new(w * count * scale, h * scale);

   for number in 0..count {
      let frame = sprites::frame_pixels(compiled, number);

      for y in 0..h * scale {
         for x in 0..w * scale {
            let index = frame.indices[y / scale * w + x / scale];
            let color = if index == 0 {
               let is_light = (x / CHECKER_SQUARE + y / CHECKER_SQUARE) % 2 == 1;
               [if is_light { CHECKER_LIGHT } else { CHECKER_DARK }; 3]
            } else {
               compiled.palette[usize::from(index)].expanded()
            };
            picture.set(number * w * scale + x, y, color);
         }
      }
   }

   let output = given.text("output");
   png_file::write(Path::new(output), &picture)?;
   println!("wrote {output} ({count} frames)");
   Ok(0)
}

/// Compiles a changed asset, saves the manifest whatever comes out, and says what is wrong.
fn save_and_check(document: &DocumentRef, key: &str) -> Outcome<u8> {
   let report = report(document, key)?;
   document.save()?;

   if let Some(problem) = report.error {
      println!("warning: {problem}");
      return Ok(1);
   }

   Ok(0)
}

fn flips(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let rows = rows(given, &sprite(&document, key)?)?;
   let flip = FLIP_WORDS
      .iter()
      .position(|word| *word == given.text("value"))
      .unwrap_or_default();
   document.edit("Mirror steps", |data| {
      sprites::set_flips(data, key, &rows, flip as i64, given.whole("anim"))
   })?;
   println!("{} steps mirrored {}", rows.len(), FLIP_NAMES[flip]);
   save_and_check(&document, key)
}

fn stream(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   sprite(&document, key)?;
   let is_streamed = given.text("mode") == "on";
   document.edit("Stream", |data| sprites::set_stream(data, key, is_streamed))?;
   let (used, limit) = sprites::tile_budget(manifest::get(&document.data(), key)?);
   let how = if is_streamed {
      "streamed"
   } else {
      "all frames in VRAM"
   };
   println!("{key}: {how}, {used}/{limit} tiles");
   save_and_check(&document, key)
}

fn step_table(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   sprite(&document, key)?;
   let entries = given.list("entries");
   let table: Option<Vec<i64>> = if entries == ["-"] {
      None
   } else {
      match entries.iter().map(|entry| whole_number(entry)).collect() {
         Some(table) => Some(table),
         None => refuse!("a step table is four numbers, got {}", entries.join(" ")),
      }
   };
   document.edit("Step table", |data| {
      sprites::set_step_table(data, key, table.as_deref())
   })?;
   let shown = table.map_or("none".to_string(), |table| {
      let entries: Vec<String> = table.iter().map(i64::to_string).collect();
      entries.join(", ")
   });
   println!("{key}: step table {shown}");
   save_and_check(&document, key)
}

fn sheet_frames(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   sprite(&document, key)?;
   let place = NewSteps {
      animation: given.whole("anim"),
      duration: given.whole("duration"),
      ..NewSteps::default()
   };
   let files = AssetFiles::of(&document);
   let rows = document.edit("Indexed sheet", |data| {
      sprites::add_sheet_frames(data, &files, key, Path::new(given.text("image")), place)
   })?;
   print_added(key, &rows);
   save_and_check(&document, key)
}

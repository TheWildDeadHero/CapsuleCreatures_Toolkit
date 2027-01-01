//! `capsule-studio sprite grid ...`: direction-grid sprites.

use std::path::Path;

use studio_core::assets::manifest::{self, AssetFiles};
use studio_core::assets::sprite_grid::{self, GridEdit, MIRRORED_FROM, NEW_PERIOD, NEW_ROWS};
use studio_core::assets::sprites;
use studio_core::compilers::assets::DIRECTIONS;
use studio_core::compilers::text_encoder;
use studio_core::compilers::{PixelImage, png_file};
use studio_core::documents::{Document, DocumentRef};
use studio_core::json::{Json, repr_text};
use studio_core::{Outcome, refuse};

use super::common;
use super::sprite::open;
use crate::commands::assets::report;
use crate::parser::{Arguments, Parser, whole_number};

/// Takes a setting away.
const REMOVE: &str = "-";

/// Adds the commands below `sprite`.
pub fn register(sprite: &mut Parser) {
   let group = sprite.command(
      "grid",
      "direction-grid sprites: columns down/up/left(/right), named rows",
   );
   group.argument("manifest");
   group.argument("key");
   group.commands_named("ACTION");

   let command = group.command(
      "show",
      "columns, rows, animations, frames stored and the ROM saved",
   );
   command.run(show);

   let command = group.command("new", "add a grid sprite of empty shape frames");
   command
      .argument("--size")
      .default("16x32")
      .help("frame size (an OBJ size, default 16x32)");
   command
      .argument("--rows")
      .default(NEW_ROWS.join(","))
      .help("row names, comma separated");
   command
      .argument("--four")
      .flag()
      .help("store a right column (default: right mirrors left)");
   command.run(new);

   let command = group.command(
      "mirror",
      "on: three columns, right is left mirrored; off: four (a sheet is rewritten)",
   );
   command.argument("value").choices(["on", "off"]);
   command.run(mirror);

   let command = group.command("row", "add / rename / remove / move a row (a sheet is rewritten)");
   command
      .argument("action")
      .choices(["add", "rename", "remove", "up", "down"]);
   command.argument("name");
   command
      .argument("other")
      .optional()
      .help("rename: the new name; add: the row copied (default the last)");
   command.run(row);

   let command = group.command("anim-add", "add an animation by rows");
   command
      .argument("rows")
      .help("row names in order, comma separated");
   timing(command);
   command.run(add_animation);

   let command = group.command("anim-set", "change an animation (- removes direction / loop)");
   command.argument("index").whole();
   command
      .argument("--rows")
      .help("row names in order, comma separated");
   timing(command);
   command.run(set_animation);

   let command = group.command("anim-remove", "remove an animation");
   command.argument("index").whole();
   command.run(remove_animation);

   let command = group.command(
      "walk",
      "what each direction shows, display frame by display frame",
   );
   command.argument("index").whole().help("grid animation");
   command
      .argument("--frames")
      .whole()
      .default(0)
      .help("display frames listed (default one pass)");
   command.run(walk);

   let command = group.command(
      "sheet",
      "write the grid as the GBA shows it (right column mirrored when not stored)",
   );
   command.argument("out");
   command.run(sheet);
}

fn timing(command: &mut Parser) {
   command
      .argument("--period")
      .whole()
      .help("display frames per row step");
   command
      .argument("--durations")
      .help("display frames per row step, comma separated");
   command.argument("--loop").choices(["on", "off", REMOVE]);
   command
      .argument("--direction")
      .help("one direction only (- : all four)");
}

fn names(text: &str) -> Vec<String> {
   let names = text.split(',').map(str::trim);
   names
      .filter(|name| !name.is_empty())
      .map(str::to_string)
      .collect()
}

fn grid(document: &Document, key: &str) -> Outcome<Json> {
   let asset = manifest::get(&document.data(), key)?.clone();

   if !sprite_grid::is_grid(&asset) {
      refuse!("{} is not a direction-grid sprite", repr_text(key));
   }

   Ok(asset)
}

fn print_lines(document: &Document, key: &str) -> Outcome<u8> {
   let page = text_encoder::default_page()?;
   let lines = sprite_grid::lines(&document.data(), key, &AssetFiles::of(document), &page)?;
   println!("{}", lines.join("\n"));
   Ok(0)
}

/// Changes the grid a command names, saves and shows it.
fn change<T>(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut GridEdit, &str) -> Outcome<T>,
) -> Outcome<(DocumentRef, T)> {
   let document = open(given)?;
   let key = given.text("key");
   grid(&document, key)?;
   change_open(document, key, label, change)
}

fn change_open<T>(
   document: DocumentRef,
   key: &str,
   label: &str,
   change: impl FnOnce(&mut GridEdit, &str) -> Outcome<T>,
) -> Outcome<(DocumentRef, T)> {
   let page = text_encoder::default_page()?;
   let result = document.edit(label, |data| {
      let mut edit = GridEdit {
         data,
         files: AssetFiles::of(&document),
         page: &page,
      };
      change(&mut edit, key)
   })?;
   Ok((document, result))
}

fn save(document: &DocumentRef, key: &str) -> Outcome<u8> {
   document.save()?;
   print_lines(document, key)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   grid(&document, given.text("key"))?;
   print_lines(&document, given.text("key"))
}

fn new(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let size = common::size(given.text("size"))?;
   let (document, ()) = change_open(document, given.text("key"), "New grid sprite", |edit, key| {
      edit.add_grid(key, size, &names(given.text("rows")), !given.flag("four"), None)
   })?;
   save(&document, given.text("key"))
}

fn mirror(given: &Arguments) -> Outcome<u8> {
   let (document, lost) = change(given, "Right mirrors left", |edit, key| {
      edit.set_right_mirrors_left(key, given.text("value") == "on")
   })?;

   if lost > 0 {
      println!("note: {lost} right frame(s) differed from the left ones mirrored; they are gone");
   }

   save(&document, given.text("key"))
}

fn row(given: &Arguments) -> Outcome<u8> {
   let name = given.text("name");
   let other = given.maybe("other");
   let (document, ()) = change(given, "Grid row", |edit, key| match given.text("action") {
      "add" => edit.add_row(key, name, other),
      "rename" => match other.filter(|other| !other.is_empty()) {
         Some(other) => edit.rename_row(key, name, other),
         None => refuse!("rename needs the new name"),
      },
      "remove" => edit.remove_row(key, name),
      "up" => edit.move_row(key, name, -1),
      _ => edit.move_row(key, name, 1),
   })?;
   save(&document, given.text("key"))
}

/// The settings a command gives an animation; one without a value is taken away.
fn animation_settings(given: &Arguments) -> Outcome<Vec<(&'static str, Option<Json>)>> {
   let mut settings = Vec::new();

   if let Some(rows) = given.maybe("rows").filter(|rows| !rows.is_empty()) {
      settings.push(("rows", Some(Json::array(names(rows)))));
   }

   if let Some(period) = given.maybe_whole("period") {
      settings.push(("period", Some(period.into())));
   }

   if let Some(durations) = given.maybe("durations") {
      let numbers: Option<Vec<i64>> = names(durations).iter().map(|word| whole_number(word)).collect();

      match numbers {
         Some(numbers) => settings.push(("durations", Some(Json::array(numbers)))),
         None => refuse!("--durations are numbers, got {}", repr_text(durations)),
      }
   }

   if let Some(word) = given.maybe("loop") {
      settings.push(("loop", (word != REMOVE).then(|| (word == "on").into())));
   }

   if let Some(direction) = given.maybe("direction") {
      settings.push(("direction", (direction != REMOVE).then(|| direction.into())));
   }

   Ok(settings)
}

fn add_animation(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   grid(&document, key)?;
   let settings = animation_settings(given)?;
   let setting = |wanted: &str| {
      let found = settings.iter().find(|(name, _)| *name == wanted);
      found.and_then(|(_, value)| value.clone())
   };
   let mut animation = Json::object([("rows", Json::array(names(given.text("rows"))))]);

   match setting("durations") {
      Some(durations) => animation.set("durations", durations),
      None => animation.set("period", setting("period").unwrap_or(NEW_PERIOD.into())),
   }

   for name in ["loop", "direction"] {
      if let Some(value) = setting(name) {
         animation.set(name, value);
      }
   }

   let (document, _) = change_open(document, key, "Grid animation", |edit, key| {
      edit.add_animation(key, animation)
   })?;
   save(&document, key)
}

fn set_animation(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   grid(&document, key)?;
   let settings = animation_settings(given)?;

   if settings.is_empty() {
      refuse!("give --rows, --period, --durations, --loop or --direction");
   }

   let (document, ()) = change_open(document, key, "Grid animation", |edit, key| {
      edit.set_animation(key, given.whole("index"), settings)
   })?;
   save(&document, key)
}

fn remove_animation(given: &Arguments) -> Outcome<u8> {
   let (document, ()) = change(given, "Remove grid animation", |edit, key| {
      edit.remove_animation(key, given.whole("index"))
   })?;
   save(&document, given.text("key"))
}

fn walk(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let asset = grid(&document, given.text("key"))?;
   let report = report(&document, given.text("key"))?;
   let compiled = report.sprite_or_problem()?;
   let frames = given.whole("frames");

   for direction in DIRECTIONS {
      let Some(index) = sprite_grid::compiled_index(&asset, given.whole("index"), direction) else {
         continue;
      };
      let pass = sprite_grid::timeline(compiled, index, 1);
      let shown: Vec<_> = match frames {
         0 => pass,
         _ if pass.is_empty() => pass,
         count if count > 0 => pass.iter().cycle().take(count as usize).copied().collect(),
         fewer => {
            // A count below 0 leaves that many off the end, as a slice does.
            let passes = usize::try_from(fewer.div_euclid(pass.len() as i64) + 1).unwrap_or_default();
            let all = pass.repeat(passes);
            let kept = all.len().saturating_sub(fewer.unsigned_abs() as usize);
            all[..kept].to_vec()
         }
      };
      let steps: Vec<String> = shown
         .iter()
         .map(|(frame, is_mirrored)| format!("{frame}{}", if *is_mirrored { "m" } else { "" }))
         .collect();
      println!(
         "{direction}: {}   (frame numbers of the stored frames; m: mirrored)",
         steps.join(" ")
      );
   }

   Ok(0)
}

fn sheet(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let asset = grid(&document, key)?;
   let page = text_encoder::default_page()?;
   let frames = sprite_grid::cell_frames(&document.data(), key, &AssetFiles::of(&document), &page)?;
   let columns = sprite_grid::columns(&asset);
   let rows = sprite_grid::rows(&asset).len();
   let (w, h) = frames.pixels;
   let mut picture = PixelImage::new(w * DIRECTIONS.len(), h * rows);

   for row in 0..rows {
      for column in 0..DIRECTIONS.len() {
         let is_mirrored = column >= columns;
         let source = if is_mirrored { MIRRORED_FROM } else { column };
         let cell = sprites::frame_picture(&frames, row * columns + source, is_mirrored);
         picture.place(&cell, column * w, row * h);
      }
   }

   let output = given.text("out");
   png_file::write(Path::new(output), &picture)?;
   println!(
      "wrote {output}: {rows} rows x {} columns (down, up, left, right)",
      DIRECTIONS.len()
   );
   Ok(0)
}

//! `capsule-studio font ...`: proportional fonts.

use std::path::Path;

use studio_core::Outcome;
use studio_core::compilers::text_encoder::Markup;
use studio_core::documents::DocumentRef;
use studio_core::json::{Json, plain, repr, repr_text};
use studio_core::texts::drawing::{Pens, render_text};
use studio_core::texts::fonts::{self, METRICS};

use super::common::{edit_and_save, with_line_ends, write_picture};
use super::text::DEFAULT_SCALE;
use super::text_table::{context, context_arguments};
use crate::parser::{Arguments, Parser};

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("font", "proportional fonts (capsule.font/2)");
   group.commands_named("ACTION");

   let command = group.command(
      "info",
      "metrics, glyphs, the compiler's verdict, the page's characters it lacks",
   );
   command.argument("font");
   context_arguments(command);
   command.run(info);

   let command = group.command("glyph", "a glyph's width and rows");
   command.argument("font");
   command.argument("glyph").help("its character (or #name)");
   command.run(glyph);

   let command = group.command("width", "set a glyph's advance width");
   command.argument("font");
   command.argument("glyph");
   command.argument("width").whole();
   command.run(|given| {
      edit(given, "Width", |data| {
         fonts::set_width(data, given.text("glyph"), given.whole("width"))
      })
   });

   let command = group.command(
      "pixel",
      "set a glyph pixel (0 transparent, 1 ink, 2 shadow, 3 fill)",
   );
   command.argument("font");
   command.argument("glyph");
   command.argument("x").whole();
   command.argument("y").whole();
   command.argument("value").whole();
   command.run(|given| {
      edit(given, "Pixel", |data| {
         let [x, y, value] = ["x", "y", "value"].map(|name| given.whole(name));
         fonts::set_pixel(data, given.text("glyph"), x, y, value)
      })
   });

   let command = group.command(
      "metric",
      "set line_height, letter_spacing or glyph_height (the rows a window draws of a glyph, 0: the whole cell)",
   );
   command.argument("font");
   command.argument("name").choices(METRICS);
   command.argument("value").whole();
   command.run(|given| {
      edit(given, "Metric", |data| {
         fonts::set_metric(data, given.text("name"), given.whole("value"))
      })
   });

   let command = group.command("add", "add a blank glyph");
   command.argument("font");
   command.argument("glyph");
   command.argument("--width").whole();
   command.run(|given| {
      edit(given, "Add glyph", |data| {
         fonts::add_glyph(data, given.text("glyph"), given.maybe_whole("width"))
      })
   });

   let command = group.command("remove", "remove a glyph");
   command.argument("font");
   command.argument("glyph");
   command.run(|given| {
      edit(given, "Remove glyph", |data| {
         fonts::remove_glyph(data, given.text("glyph"))
      })
   });

   let command = group.command("preview", "draw a text in the font to a PNG");
   command.argument("font");
   command.argument("text");
   command.argument("output");
   command.argument("--scale").whole().default(DEFAULT_SCALE);
   context_arguments(command);
   command.run(preview);
}

fn open(given: &Arguments) -> Outcome<DocumentRef> {
   fonts::open(Path::new(given.text("font")))
}

fn edit(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   edit_and_save(&open(given)?, label, change)?;
   Ok(0)
}

fn info(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let context = context(given.text("font"), given)?;
   let data = document.data();
   let (width, height) = fonts::cell(&data);
   let name = document.path().file_name().unwrap_or_default().to_string_lossy();
   let setting = |key: &str, missing: i64| data.get(key).map_or(missing.to_string(), plain);
   println!(
      "{name}: {}, cell {width}x{height}, line height {}, letter spacing {}, {} glyphs",
      repr(data.get("name").unwrap_or(&Json::Null)),
      setting("line_height", height),
      setting("letter_spacing", 0),
      fonts::glyph_rows(&data, &context.page).len()
   );

   match fonts::glyph_height(&data) {
      0 => println!("  glyph height: the whole cell ({height} rows)"),
      rows => println!(
         "  glyph height: {rows} (a window draws {} rows of each glyph)",
         fonts::drawn_rows(&data)
      ),
   }

   let problem = fonts::compile(&document, &context.page).err();
   let verdict = problem
      .as_ref()
      .map_or("yes".to_string(), |problem| format!("no: {problem}"));
   println!("  compiles: {verdict}");
   let missing = fonts::missing_characters(&data, &context.page).concat();
   println!(
      "  page characters without a glyph: {}",
      if missing.is_empty() { "none" } else { &missing }
   );
   Ok(u8::from(problem.is_some()))
}

fn glyph(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let data = document.data();
   let key = given.text("glyph");
   let glyph = fonts::glyph(&data, key)?;
   let width = glyph
      .get("width")
      .map_or_else(|| fonts::cell(&data).0.to_string(), plain);
   println!("{}: width {width}", repr_text(key));

   for row in glyph.entries("rows") {
      println!("  {}", plain(row));
   }

   Ok(0)
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let context = context(given.text("font"), given)?;
   let font = fonts::compile(&document, &context.page)?;
   let markup = Markup {
      controls: true,
      ..Markup::NONE
   };
   let codes = context
      .page
      .encode_text(&with_line_ends(given.text("text")), "preview", Some(&markup))?;
   let picture = render_text(&font, &codes, &Pens::for_font(), 1);
   write_picture(given.text("output"), &picture.image, given.whole("scale"))?;
   Ok(0)
}

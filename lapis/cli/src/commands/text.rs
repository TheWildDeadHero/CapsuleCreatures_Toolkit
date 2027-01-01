//! `capsule-studio text|credits ...`: the texts an asset manifest holds.

use std::path::Path;

use studio_core::assets::manifest;
use studio_core::compilers::text_encoder::CodePage;
use studio_core::documents::{ASSETS_SCHEMA, DocumentRef};
use studio_core::json::repr_text;
use studio_core::texts::code_pages;
use studio_core::texts::screen_text::{self, ScreenFont};
use studio_core::texts::text_assets::{
   self, CREDITS_NAMES_ROWS, CREDITS_PREFIX, ERROR_MARK, SCREEN_COLUMNS, check_text, credits_pages,
};
use studio_core::{Outcome, refuse};

use super::{code_page, common};
use crate::parser::{Arguments, Parser};

/// Pixels a preview's pixel is wide and high.
pub const DEFAULT_SCALE: i64 = 2;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("text", "text assets");
   group.commands_named("ACTION");

   let command = group.command("set", "set a text (creates it if needed)");
   command.argument("manifest");
   command.argument("key").help("e.g. \"text:INTRO LINE 1\"");
   let source = command.group(true);
   command
      .argument("--text")
      .within(source)
      .help("the string (use \\n for line breaks)");
   command
      .argument("--file")
      .within(source)
      .help("read the string from a UTF-8 file ('-' for stdin)");
   command.run(set);

   let command = group.command("check", "report characters and line lengths that won't fit");
   command.argument("manifest");
   command.argument("--columns").whole().default(SCREEN_COLUMNS);
   command.run(check);

   let command = group.command("preview", "draw a text on a 240x160 screen to a PNG");
   command.argument("manifest");
   command.argument("key");
   command.argument("output");
   command
      .argument("--box")
      .flag()
      .help("show it in the text box (cutscene layout)");
   command.argument("--scale").whole().default(DEFAULT_SCALE);
   command.run(preview);

   code_page::register(group);

   let group = top.command("credits", "credits pages (heading + names text pairs)");
   group
      .argument("--prefix")
      .default(CREDITS_PREFIX)
      .help("key prefix (default CREDITS)");
   group.commands_named("ACTION");

   let command = group.command(
      "import",
      "replace the credits from a text file (pages separated by blank lines, first line the heading)",
   );
   command.argument("manifest");
   command.argument("file").help("UTF-8 text file, '-' for stdin");
   command.run(import_credits);

   let command = group.command("export", "write the credits as a text file");
   command.argument("manifest");
   command.argument("-o --output").help("file (default: stdout)");
   command.run(export_credits);

   let command = group.command("preview", "draw one credits page to a PNG");
   command.argument("manifest");
   command.argument("page").whole().help("page number, from 1");
   command.argument("output");
   command.argument("--scale").whole().default(DEFAULT_SCALE);
   command.run(preview_credits);
}

fn open(given: &Arguments) -> Outcome<DocumentRef> {
   common::open_or_new(Path::new(given.text("manifest")), ASSETS_SCHEMA)
}

fn page_of(given: &Arguments) -> Outcome<std::rc::Rc<CodePage>> {
   code_pages::page_for(&folder_of(given))
}

/// The folder of the manifest a command names.
fn folder_of(given: &Arguments) -> std::path::PathBuf {
   let manifest = studio_core::compilers::manifest_paths::resolved(Path::new(given.text("manifest")));
   manifest.parent().unwrap_or(&manifest).to_path_buf()
}

/// Prints what is wrong with a text. Tells whether it cannot be compiled.
fn print_problems(label: &str, problems: &[String]) -> bool {
   let is_error = |problem: &String| problem.starts_with(ERROR_MARK);

   for problem in problems {
      let kind = if is_error(problem) { "" } else { "warning: " };
      println!("{label}: {kind}{problem}");
   }

   problems.iter().any(is_error)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let text = match given.maybe("text") {
      Some(text) => common::with_line_ends(text),
      None => common::read_text(given.text("file"))?
         .trim_end_matches('\n')
         .to_string(),
   };
   let document = open(given)?;
   let key = given.text("key");
   let columns = SCREEN_COLUMNS as i64;

   if print_problems(key, &check_text(&text, columns, None, &*page_of(given)?)) {
      refuse!("text not saved");
   }

   common::edit_and_save(&document, "Set text", |data| {
      text_assets::set_text(data, key, &text)
   })?;
   Ok(0)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let page = page_of(given)?;
   let mut is_bad = false;

   for asset in manifest::of_kind(&document.data(), "text") {
      let text = asset.text("text").unwrap_or_default();
      let problems = check_text(text, given.whole("columns"), None, &page);
      is_bad |= print_problems(&text_assets::key_of(asset), &problems);
   }

   Ok(u8::from(is_bad))
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let key = given.text("key");
   let data = document.data();
   let asset = manifest::get(&data, key)?;

   if asset.text("kind") != Some("text") {
      refuse!("{} is not a text", repr_text(key));
   }

   let text = asset.text("text").unwrap_or_default();
   let (page, glyphs) = code_pages::font_for(&folder_of(given))?;
   let font = ScreenFont {
      page: &page,
      glyphs: &glyphs,
   };
   let screen = if given.flag("box") {
      screen_text::text_box(font, text)
   } else {
      screen_text::text_layer(font, text, screen_text::LAYER_CORNER)
   };
   common::write_picture(given.text("output"), &screen.image, given.whole("scale"))?;
   Ok(0)
}

fn import_credits(given: &Arguments) -> Outcome<u8> {
   let pages = text_assets::parse_credits(&common::read_text(given.text("file"))?);
   let page = page_of(given)?;
   let columns = SCREEN_COLUMNS as i64;
   let mut is_bad = false;

   for (number, credits) in (1..).zip(&pages) {
      let heading = check_text(&credits.heading, columns, None, &page);
      is_bad |= print_problems(&format!("page {number} heading"), &heading);
      let names = check_text(&credits.names, columns, Some(CREDITS_NAMES_ROWS), &page);
      is_bad |= print_problems(&format!("page {number} names"), &names);
   }

   if is_bad {
      refuse!("credits not saved");
   }

   let document = open(given)?;
   common::edit_and_save(&document, "Credits", |data| {
      text_assets::set_credits_pages(data, &pages, given.text("prefix"))
   })?;
   println!("{} credits pages", pages.len());
   Ok(0)
}

fn export_credits(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let text = text_assets::format_credits(&credits_pages(&document.data(), given.text("prefix")));

   match given.maybe("output").filter(|output| !output.is_empty()) {
      Some(output) => common::write_text(output, &text)?,
      None => print!("{text}"),
   }

   Ok(0)
}

fn preview_credits(given: &Arguments) -> Outcome<u8> {
   let document = open(given)?;
   let pages = credits_pages(&document.data(), given.text("prefix"));
   let place = usize::try_from(given.whole("page") - 1).ok();
   let Some(credits) = place.and_then(|place| pages.get(place)) else {
      refuse!("there are {} pages", pages.len());
   };
   let (page, glyphs) = code_pages::font_for(&folder_of(given))?;
   let font = ScreenFont {
      page: &page,
      glyphs: &glyphs,
   };
   let screen = screen_text::credits_page(font, credits);
   common::write_picture(given.text("output"), &screen.image, given.whole("scale"))?;
   Ok(0)
}

//! `capsule-studio text codepage ...`: which code each character of a game's texts gets.

use std::path::Path;

use studio_core::Outcome;
use studio_core::documents::DocumentRef;
use studio_core::json::{Json, repr_text};
use studio_core::texts::code_pages::{self, PAGE_FOLDER, TextSettings, parse_code};
use studio_core::texts::game_texts;

use super::common;
use crate::parser::{Arguments, Parser};

/// What every command names the game by.
const GAME: &str = "the game: its reference/project.json, its folder or a file in it";

/// Places of a missing character a message names.
const PLACES_SHOWN: usize = 3;

/// Adds the commands to `text`.
pub fn register(texts: &mut Parser) {
   let group = texts.command("codepage", "the game's code page: which code each character gets");
   group.commands_named("ACTION");

   let command = group.command("show", "the page as a 16x16 grid, with its aliases");
   command.argument("project").help(GAME);
   command.run(show);

   let command = group.command("set", "give a code (0x00-0xF9) a character");
   command.argument("project").help(GAME);
   command.argument("code").help("e.g. 0x80 or 128");
   command
      .argument("char")
      .help("the character (one, with any combining marks)");
   command.run(|given| {
      edit_page(given, "Set code", |data| {
         code_pages::set_code(data, parse_code(given.text("code"))?, given.text("char"))
      })
   });

   let command = group.command("unset", "leave a code without a character");
   command.argument("project").help(GAME);
   command.argument("code");
   command.run(|given| {
      edit_page(given, "Unset code", |data| {
         code_pages::unset_code(data, parse_code(given.text("code"))?)
      })
   });

   let command = group.command(
      "alias",
      "fold a character the page lacks onto mapped text (no TARGET: remove it)",
   );
   command.argument("project").help(GAME);
   command.argument("text").help("e.g. a curly quote");
   command
      .argument("target")
      .optional()
      .help("mapped text it encodes as");
   command.run(|given| {
      edit_page(given, "Alias", |data| {
         code_pages::set_alias(data, given.text("text"), given.maybe("target"))
      })
   });

   let command = group.command(
      "check",
      "characters the game's texts use that the page lacks, and font glyphs it lacks; status 1 when there are any",
   );
   command.argument("project").help(GAME);
   command.run(check);

   let command = group.command(
      "import",
      format!(
         "give the game its own code page: copy a page (default: the engine's) into {PAGE_FOLDER}/ and name it \
          in project.json"
      ),
   );
   command.argument("project").help(GAME);
   command
      .argument("file")
      .optional()
      .help("a capsule.codepage/1 file");
   command
      .argument("--language")
      .help("language id (default: the page's id)");
   command
      .argument("--replace")
      .flag()
      .help("replace the page the game has for that language");
   command.run(import);
}

fn project(given: &Arguments) -> Outcome<DocumentRef> {
   code_pages::open_project(Path::new(given.text("project")))
}

fn show(given: &Arguments) -> Outcome<u8> {
   let settings = TextSettings::of(&*project(given)?)?;
   let page = settings.page()?;
   let place = settings.page_path()?.map_or_else(
      || "the engine's default page".to_string(),
      |path| path.display().to_string(),
   );
   println!(
      "{}: {} ({} characters; {place})",
      page.id,
      page.name,
      page.characters.len()
   );

   for line in code_pages::grid(&page) {
      println!("{line}");
   }

   for (text, target) in code_pages::aliases(&page) {
      println!("alias {} -> {}", repr_text(&text), repr_text(&target));
   }

   Ok(0)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let project = project(given)?;
   let settings = TextSettings::of(&project)?;
   let page = settings.page()?;
   let missing = game_texts::missing(&project, &page)?;

   for (character, places) in &missing {
      let shown = &places[..places.len().min(PLACES_SHOWN)];
      let more = match places.len() - shown.len() {
         0 => String::new(),
         more => format!(" and {more} more"),
      };
      println!(
         "missing {}: {}{more}",
         code_pages::character_label(character),
         shown.join("; ")
      );
   }

   let problem = settings.font_problem(&page);

   if let Some(problem) = &problem {
      println!("font: {problem}");
   }

   let fits = missing.is_empty() && problem.is_none();

   if fits {
      println!("every text fits the code page {}", repr_text(&page.id));
   }

   Ok(u8::from(!fits))
}

fn edit_page(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   let project = project(given)?;
   let page = code_pages::open_page(&project)?;
   common::edit_and_save(&page, label, change)?;
   let settings = TextSettings::of(&project)?;

   if let Some(problem) = settings.font_problem(&*settings.page()?) {
      println!("warning: {problem}");
   }

   Ok(0)
}

fn import(given: &Arguments) -> Outcome<u8> {
   let project = project(given)?;
   let path = common::edit_and_save(&project, "Code page", |data| {
      code_pages::import_page(
         data,
         project.path(),
         given.maybe("file").map(Path::new),
         given.maybe("language"),
         given.flag("replace"),
      )
   })?;
   let settings = TextSettings::of(&project)?;
   println!(
      "code page {} (language {})",
      path.display(),
      settings.language().unwrap_or("None")
   );
   Ok(0)
}

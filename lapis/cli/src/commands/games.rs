//! `new`, `template` and `sample`: new games, the templates they start from and copies of the engine's samples.

use std::path::{Path, PathBuf};

use studio_core::battle::data_templates::{self, PARTS};
use studio_core::compilers::manifest_paths::{plain_path, user_path};
use studio_core::json::{self, plain};
use studio_core::plugins::battle_templates;
use studio_core::project::{PROJECT_FILE, new_game, samples};
use studio_core::worlds::starter_world::START_MAP;
use studio_core::{Outcome, refuse};

use crate::parser::{Arguments, Parser};

/// Exit status when a game leads out of its folder.
const FAILED: u8 = 1;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let command = top.command(
      "new",
      "a new game folder from a battle data template (data/ with a starter world + reference/project.json)",
   );
   command
      .argument("game")
      .help("the new game's folder (new, or empty)");
   command
      .argument("--template")
      .required()
      .metavar("NAME")
      .help("template id or name (template list), e.g. starter or blank");
   command
      .argument("--name")
      .help("the game's name (default: the folder's name)");
   command.run(create);

   register_templates(top);
   register_samples(top);
}

fn register_templates(top: &mut Parser) {
   let group = top.command(
      "template",
      "battle data templates: list | show | apply | recorded",
   );
   group.commands_named("ACTION");
   let command = group.command("list", "every template found, in discovery order");
   command.run(list_templates);

   let command = group.command("show", "one template's description and files");
   command.argument("name");
   command.run(show_template);

   let command = group.command(
      "apply",
      "copy a template's files into a folder (nothing is overwritten)",
   );
   command.argument("name");
   command.argument("folder");
   command
      .argument("--part")
      .repeats()
      .choices(PARTS)
      .help("copy only this part (repeat for several; default: every part)");
   command.run(apply_template);

   let command = group.command(
      "recorded",
      "the template (id, version) a manifest was copied from",
   );
   command.argument("file");
   command.run(recorded);
}

fn register_samples(top: &mut Parser) {
   let group = top.command("sample", "the engine's sample projects: list | copy | check");
   group.commands_named("ACTION");
   let command = group.command("list", "every sample project, with one line on what it shows");
   command.run(list_samples);

   let command = group.command("copy", "copy a sample into a new folder as a game of your own");
   command
      .argument("name")
      .help("sample id or name (sample list), e.g. starter_battle or sandbox_map");
   command
      .argument("dest")
      .help("the new game's folder (new, or empty; not inside the engine or the Studio)");
   command
      .argument("--name")
      .dest("game_name")
      .metavar("N")
      .help("the game's name (default: the folder's name)");
   command.run(copy_sample);

   let command = group.command(
      "check",
      "whether a game folder stands alone (exit 1 when a path leads out of it)",
   );
   command
      .argument("game")
      .help("a game folder (with reference/project.json)");
   command.run(check_game);
}

fn create(given: &Arguments) -> Outcome<u8> {
   let template = data_templates::find(given.text("template"), &battle_templates())?;
   let project = new_game::create(&plain_path(given.text("game")), &template, given.maybe("name"))?;
   let world = json::load(&project)?.get("maps").map(plain).unwrap_or_default();
   println!(
      "created {} from {}, with a world ({world}: map {START_MAP})",
      project.display(),
      template.label()
   );
   Ok(0)
}

fn list_templates(_: &Arguments) -> Outcome<u8> {
   let found = data_templates::discover(&battle_templates());

   for template in &found.templates {
      let parts: Vec<String> = template
         .parts
         .iter()
         .map(|(part, files)| format!("{part} {}", files.len()))
         .collect();
      println!(
         "{}: {}; files: {}",
         template.id,
         template.label(),
         parts.join(", ")
      );
   }

   found
      .problems
      .iter()
      .for_each(|problem| println!("problem: {problem}"));
   Ok(0)
}

fn show_template(given: &Arguments) -> Outcome<u8> {
   let template = data_templates::find(given.text("name"), &battle_templates())?;
   println!("{}: {}", template.id, template.label());

   if let Some(folder) = &template.folder {
      println!("  folder: {}", folder.display());
   }

   if !template.description.is_empty() {
      println!("  {}", template.description);
   }

   for (part, files) in &template.parts {
      println!("  {part}: {}", files.join(", "));
   }

   Ok(0)
}

fn apply_template(given: &Arguments) -> Outcome<u8> {
   let template = data_templates::find(given.text("name"), &battle_templates())?;
   let folder = given.text("folder");
   let written = template.apply(&plain_path(folder), given.maybe_list("part").as_deref())?;
   println!(
      "copied {} file(s) of {} into {folder}",
      written.len(),
      template.label()
   );
   written.iter().for_each(|path| println!("  {}", path.display()));
   Ok(0)
}

fn recorded(given: &Arguments) -> Outcome<u8> {
   let file = given.text("file");
   let Some(note) = data_templates::recorded(Path::new(file)) else {
      refuse!("{file} records no template");
   };
   let shown = |key: &str| note.get(key).map_or_else(|| "None".to_string(), plain);
   println!("{} version {}", shown("id"), shown("version"));
   Ok(0)
}

fn list_samples(_: &Arguments) -> Outcome<u8> {
   let (samples, problems) = samples::discover();

   for sample in &samples {
      println!("{}: {} - {}", sample.id, sample.name, sample.description);
   }

   problems.iter().for_each(|problem| println!("problem: {problem}"));
   Ok(0)
}

fn copy_sample(given: &Arguments) -> Outcome<u8> {
   let sample = samples::find(given.text("name"))?;
   let project = samples::copy(&sample, &user_path(given.text("dest")), given.maybe("game_name"))?;
   let game: PathBuf = project.ancestors().skip(2).take(1).collect();
   println!("copied {} into {}", sample.label(), game.display());
   println!(
      "  open {} in the Studio; build it with ./build gba-release --game {}",
      project.display(),
      game.display()
   );
   Ok(0)
}

fn check_game(given: &Arguments) -> Outcome<u8> {
   let game = plain_path(given.text("game"));

   if !game.join(PROJECT_FILE).is_file() {
      refuse!("{} has no {PROJECT_FILE}", game.display());
   }

   let problems = samples::outside_paths(&game);
   problems.iter().for_each(|problem| println!("problem: {problem}"));

   if !problems.is_empty() {
      return Ok(FAILED);
   }

   println!("ok: {} stands alone (no path leads out of it)", game.display());
   Ok(0)
}

//! The command line: what the editors do, without a window.

mod animation_calls;
mod asset_dump;
mod audio_calls;
mod battle_calls;
mod bestiary_dump;
mod commands;
mod compiled_dump;
mod compiler_calls;
mod extension_dump;
mod field_calls;
mod logic_calls;
mod map_actions;
mod page_drive;
mod parser;
mod plugin_commands;
mod script_dump;
mod world_dump;

use std::path::Path;
use std::process::ExitCode;

use studio_core::compilers::png_file;
use studio_core::compilers::world::{self as world_compiler, Scope, Sources};
use studio_core::drawing;
use studio_core::editing::MapSession;
use studio_core::json::{self, Json, repr_text};
use studio_core::worlds::{CellArea, World, format::CHUNK, game_file};
use studio_core::{Outcome, StudioError, refuse};

use crate::parser::Parser;

/// Exit status of a command that found problems.
const FAILED: u8 = 1;

/// The option that names a game.
const PROJECT: &str = "--project";

/// The command every script calls; its commands are the Python editor's.
const PROGRAM: &str = "capsule-studio";

/// Border cells drawn around a map.
const RENDER_MARGIN: i32 = 4;

/// Commands for checking this program against the Python editor.
const DEVELOPER: &str = "developer";

fn main() -> ExitCode {
   let arguments: Vec<String> = std::env::args().skip(1).collect();
   let mut top = Parser::new(PROGRAM, "CapsuleCreatures Studio command line.");
   top.commands_named("COMMAND");
   top.argument("--version")
      .flag()
      .help("show program's version number and exit");
   top.argument("--engine")
      .metavar("DIR")
      .help("engine checkout (default: $CAPSULE_ENGINE, or one beside the toolkit)");
   top.argument(PROJECT)
      .metavar("FILE")
      .help(
         "a game's reference/project.json: also load the plugins it lists (their commands, and their validators in \
          world validate)",
      );
   commands::register(&mut top);
   let given = plugin_commands::Given::read(&arguments);

   if let Some(status) = given.load(&mut top) {
      return ExitCode::from(status);
   }

   register_developer(&mut top);

   if arguments.first().is_some_and(|word| word == "--version") {
      println!("{PROGRAM} {}", env!("CARGO_PKG_VERSION"));
      return ExitCode::SUCCESS;
   }

   if let Some(status) = given.run_plugin(&arguments) {
      return finished(status);
   }

   let parsed = match top.parse(&arguments) {
      Ok(parsed) => parsed,
      Err(stop) if stop.status == 0 => {
         print!("{}", stop.text);
         return ExitCode::SUCCESS;
      }
      Err(stop) => {
         eprint!("{}", stop.text);
         return ExitCode::from(stop.status);
      }
   };

   finished(parsed.run())
}

/// The program's status after a command, whose problem is printed.
fn finished(result: Outcome<u8>) -> ExitCode {
   match result {
      Ok(status) => ExitCode::from(status),
      Err(problem) => {
         eprintln!("{PROGRAM}: error: {problem}");
         ExitCode::from(FAILED)
      }
   }
}

/// Adds the commands the comparison with the Python editor uses. FILE is a world.json or a game's project.json.
fn register_developer(top: &mut Parser) {
   let group = top.command(DEVELOPER, "checks of this program against the Python editor");
   group.commands_named("ACTION");
   let status = |all_compile: bool| u8::from(!all_compile);

   let command = group.command("check", "compile every map of a world");
   command.argument("file");
   command.run(move |given| check(given.text("file")).map(status));

   let command = group.command("render", "draw a map, border included");
   ["file", "map", "output"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(move |given| render(given.text("file"), given.text("map"), given.text("output")).map(status));

   let command = group.command("edit", "run the map editor's actions and save");
   ["file", "map", "actions"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(move |given| edit(given.text("file"), given.text("map"), given.text("actions")).map(status));

   let command = group.command(
      "drive",
      "run the steps of a JSON file on a page of a game and print what each leaves",
   );
   ["file", "page", "steps"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(move |given| {
      page_drive::run(given.text("file"), given.text("page"), given.text("steps")).map(status)
   });

   let command = group.command("dump", "print every map's compiled data as JSON");
   command.argument("file");
   command.run(move |given| dump(given.text("file")).map(status));

   let command = group.command(
      "world",
      "print whole worlds' compiled data as JSON, one line each",
   );
   command.argument("file").some();
   command.run(move |given| dump_worlds(&given.list("file")).map(status));

   let command = group.command(
      "compile",
      "run the compiler calls of a JSON file and print what they give",
   );
   command.argument("file");
   command.run(move |given| compiler_calls::run(given.text("file")).map(status));

   let command = group.command(
      "compile-battle",
      "run the battle compiler calls of a JSON file and print what they give",
   );
   command.argument("file");
   command.run(move |given| battle_calls::run(given.text("file")).map(status));

   let command = group.command(
      "compile-audio",
      "run the audio compiler calls of a JSON file and print what they give",
   );
   command.argument("file");
   command.run(move |given| audio_calls::run(given.text("file")).map(status));

   let command = group.command(
      "logic",
      "run the calls of a JSON file about effect logic and print what they give",
   );
   command.argument("file");
   command.run(move |given| logic_calls::run(given.text("file")).map(status));
}

fn open(file: &str) -> Outcome<World> {
   World::open(&game_file::world_path(Path::new(file))?)
}

fn check(file: &str) -> Outcome<bool> {
   let world = open(file)?;
   let mut all_compile = true;

   for name in world.map_names() {
      match world.compiled_map(&name) {
         Ok(_) => println!("{name}: ok"),
         Err(problem) => {
            println!("{name}: {problem}");
            all_compile = false;
         }
      }
   }

   Ok(all_compile)
}

fn render(file: &str, name: &str, output: &str) -> Outcome<bool> {
   let map = open(file)?.compiled_map(name)?;
   let side = CHUNK as i32;
   let extra = RENDER_MARGIN + RENDER_MARGIN;
   let grid = map.grid;
   let area = CellArea::new(
      grid.x * side - RENDER_MARGIN,
      grid.y * side - RENDER_MARGIN,
      grid.w * side + extra,
      grid.h * side + extra,
   );
   png_file::write(Path::new(output), &drawing::render(&map, area))?;
   Ok(true)
}

fn edit(file: &str, map: &str, actions: &str) -> Outcome<bool> {
   let world = open(file)?;

   if !world.map_names().iter().any(|name| name == map) {
      refuse!("the world has no map {}", repr_text(map));
   }

   let text = std::fs::read_to_string(actions).map_err(|e| StudioError::new(format!("{actions}: {e}")))?;
   let parsed = json::parse(&text)?;
   let Some(listed) = parsed.as_array() else {
      refuse!("an actions file holds a list of actions");
   };

   let mut session = MapSession::new(std::rc::Rc::new(world));
   session.select_map(map);

   for action in listed {
      map_actions::run(&mut session, action)?;

      if let Some(status) = session.take_status() {
         println!("{status}");
      }
   }

   session.save()?;
   Ok(true)
}

fn dump_worlds(files: &[String]) -> Outcome<bool> {
   for file in files {
      let path = Path::new(file);
      let compiled = world_compiler::compile(path, &Sources::default(), Scope::default());
      let shown = match compiled {
         Ok(world) => world_dump::of(&world),
         Err(problem) => problem.to_string().into(),
      };
      println!("{}", json::format_flat(&shown));
   }

   Ok(true)
}

fn dump(file: &str) -> Outcome<bool> {
   let world = open(file)?;
   let mut maps = Json::object([]);

   for name in world.map_names() {
      let shown = match world.compiled_map(&name) {
         Ok(map) => compiled_dump::of(&map),
         Err(problem) => problem.to_string().into(),
      };
      maps.set(&name, shown);
   }

   println!("{}", json::format_flat(&maps));
   Ok(true)
}

//! `project`: a game's project manifest: its build settings, the data files it names, and adding a world to it.

use std::path::Path;
use std::rc::Rc;

use studio_core::compilers::manifest_paths::shown_path;
use studio_core::documents::Workspace;
use studio_core::json::{Json, repr_text};
use studio_core::project;
use studio_core::python_text::{DECIMAL, whole_number};
use studio_core::studio::GAME_FILES;
use studio_core::worlds::game_world::{self, AddAction, AddPlan};
use studio_core::{Outcome, refuse};

use crate::parser::{Arguments, Parser};

/// Exit status when a file is missing or a setting is wrong.
const FAILED: u8 = 1;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "project",
      "a game's reference/project.json: build settings and data files",
   );
   group.commands_named("ACTION");
   let manifest = |command: &mut Parser| {
      command.argument("manifest").help("reference/project.json");
   };

   let command = group.command("build", "show or change the build settings");
   manifest(command);
   command
      .argument("--set")
      .repeats()
      .metavar("KEY=VALUE")
      .help("set a setting");
   command
      .argument("--default")
      .repeats()
      .metavar("KEY")
      .help("use the engine's default");
   command
      .argument("--waitcnt")
      .repeats()
      .metavar("FIELD=CHOICE")
      .help("change one WAITCNT field, e.g. ws0_first=4 or prefetch=off");
   command.run(build);

   let command = group.command(
      "files",
      "list the data files the project names (what the Studio opens)",
   );
   manifest(command);
   command.run(files);

   let command = group.command(
      "add-world",
      "name a world in the project (a world outside the game is imported first)",
   );
   manifest(command);
   command
      .argument("world")
      .optional()
      .help("the world's world.json (default with --sandbox: the engine's map sandbox)");
   command
      .argument("--sandbox")
      .flag()
      .help("the engine's map sandbox world");
   command.argument("--import").flag().help(
      "import a world from outside the game into the game's own world first (without it, only a world inside the \
       game folder is accepted)",
   );
   command
      .argument("--map")
      .repeats()
      .metavar("NAME")
      .help("a map to import (repeat it; default: every map of the world)");
   command
      .argument("--dry-run")
      .flag()
      .help("say what would happen, change nothing");
   command.run(add_world);
}

/// The two parts of "KEY=VALUE".
fn pair<'a>(option: &str, form: &str, item: &'a str) -> Outcome<(&'a str, &'a str)> {
   match item.split_once('=') {
      Some(pair) => Ok(pair),
      None => refuse!("{option} needs {form}, got {}", repr_text(item)),
   }
}

fn build(given: &Arguments) -> Outcome<u8> {
   let project = project::open(Path::new(given.text("manifest")), None)?;

   for item in given.list("set") {
      let (key, value) = pair("--set", "KEY=VALUE", &item)?;
      project::set_setting(&project, key, &value.into())?;
   }

   for key in given.list("default") {
      project::clear_setting(&project, &key)?;
   }

   let mut fields = Vec::new();

   for item in given.list("waitcnt") {
      let (name, value) = pair("--waitcnt", "FIELD=CHOICE", &item)?;
      let is_number = !value.is_empty() && value.chars().all(|c| c.is_ascii_digit());
      let number = whole_number(value, DECIMAL).filter(|_| is_number);
      let choice = match number.map(i64::try_from) {
         Some(Ok(number)) => number.into(),
         Some(Err(_)) => Json::BigInteger(value.trim_start_matches('0').to_string()),
         None => value.into(),
      };
      fields.push((name.to_string(), choice));
   }

   if !fields.is_empty() {
      project::set_wait_fields(&project, &fields)?;
   }

   if project.is_dirty() {
      project.save()?;
   }

   for row in project::setting_rows(&project.data())? {
      let note = if row.is_given { "" } else { "  (engine default)" };
      println!("{} = {}{note}", row.setting.key, row.shown());
   }

   let problems = project::setting_problems(&project.data());

   for problem in &problems {
      println!("{}: {}", problem.severity(), problem.message);
   }

   Ok(if problems.iter().any(|problem| problem.is_error) {
      FAILED
   } else {
      0
   })
}

fn files(given: &Arguments) -> Outcome<u8> {
   let project = project::open(Path::new(given.text("manifest")), None)?;
   let files = project::game_files(&project)?;
   let folder = project::game_folder(&project);
   let mut status = 0;

   for (key, what) in GAME_FILES {
      let Some(path) = files.get(key) else {
         println!("{key}: (none)  {what}");
         continue;
      };
      let is_missing = !path.is_file();
      let note = if is_missing { "  (missing)" } else { "" };
      println!("{key}: {}{note}  {what}", shown_path(path, &folder));

      if is_missing {
         status = FAILED;
      }
   }

   Ok(status)
}

fn add_world(given: &Arguments) -> Outcome<u8> {
   let world = given.maybe("world").map(Path::new);
   let source = match (world, given.flag("sandbox")) {
      (Some(_), true) => refuse!("give a world file or --sandbox, not both"),
      (None, true) => match game_world::sandbox_world() {
         Some(world) => world,
         None => refuse!("the engine's map sandbox world was not found (see --engine)"),
      },
      (Some(world), false) => world.to_path_buf(),
      (None, false) => refuse!("give the world's world.json, or --sandbox"),
   };
   let project = project::open(Path::new(given.text("manifest")), None)?;
   let plan = game_world::plan(&project, &source)?;
   let is_dry = given.flag("dry_run");

   if plan.action == AddAction::Import && !given.flag("import") && !is_dry {
      refuse!(
         "{} is not in the game folder; --import copies its maps into {} first",
         plan.source.display(),
         plan.relative
      );
   }

   if is_dry {
      println!("{}", describe(&plan));
      return Ok(0);
   }

   let maps = given.maybe_list("map");
   let workspace: Rc<Workspace> = Rc::default();
   let added = game_world::add(&project, &workspace, &source, maps.as_deref(), &[])?;
   added.lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

/// What a plan would do, in one line.
fn describe(plan: &AddPlan) -> String {
   let relative = &plan.relative;
   let was = match &plan.replaces {
      Some(replaced) => format!(" (instead of {replaced})"),
      None => String::new(),
   };

   match plan.action {
      AddAction::Linked => format!("the game names this world already ({relative})"),
      AddAction::Link => format!("would name {relative}{was}"),
      AddAction::Import => {
         let into = if plan.creates { "a new world" } else { "the world" };
         format!(
            "would import {} into {into} {relative}, then name it{was}",
            plan.source.display()
         )
      }
   }
}

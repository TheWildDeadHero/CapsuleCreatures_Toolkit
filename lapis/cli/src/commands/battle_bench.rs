//! `battle FILE bench ...`: the battle test bench, with the scenarios of the game's `bench` folder.

use std::path::PathBuf;

use studio_core::battle::bench::generators::usable_generators;
use studio_core::battle::bench::results::{HEADER, LINE};
use studio_core::battle::bench::runner::{BuildOptions, Cancel, Phase};
use studio_core::battle::bench::scenario_checks::check_shape;
use studio_core::battle::bench::scenario_edits::{
   expected_path, save_expected, show_owner_texts, shows_owner_texts,
};
use studio_core::battle::bench::scenarios::{DEFAULT_SEED, NewScenario};
use studio_core::battle::bench::{DEFAULT_GENERATOR, SCENARIO_SCHEMA, form_text};
use studio_core::json::{plain, python_line};
use studio_core::{Outcome, refuse};

use super::battle::open;
use crate::parser::{Arguments, Parser};

/// The exit status of a command that went well, and of one that found a problem.
const FINE: u8 = 0;
const FAILED: u8 = 1;

/// The words that switch the texts of effect logic.
const SWITCH: [&str; 2] = [ON, "off"];
const ON: &str = "on";

/// What the engine's generator shows instead of a file.
const ENGINE_GENERATOR: &str = "(the engine's)";

/// The battle's bench commands.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "bench",
      "the battle test bench: new | list | validate | run | check | build | generators | migrate | owner-texts",
   );
   actions.commands_named("ACTION");
   let command = actions.command(
      "new",
      "a scenario from the battle data (bench/NAME.json in the game folder)",
   );
   command.argument("name");
   command
      .argument("--format")
      .help("a format of the battle data (default: the first)");
   command.argument("--party").repeats().help(
      "a party of the battle data: the player's, then the foe's (default: the first two; a wild creature when there \
       is one)",
   );
   command.argument("--seed").whole().help("the battle seed");
   command.run(new);
   actions.command("list", "the game's scenarios").run(list);
   let command = actions.command(
      "validate",
      "check scenarios' shape (default: every scenario of the game)",
   );
   command.argument("scenarios").any();
   command.run(validate);

   let command = actions.command("run", "build the bench (incrementally) and run a scenario");
   command.argument("scenario");
   register_build(command);
   command
      .argument("--trace")
      .help("extra traces, comma-separated: rng, vm, events");
   command
      .argument("--json")
      .flag()
      .help("print the bench's records as JSON lines");
   command
      .argument("--save-expected")
      .flag()
      .help("save the transcript as the scenario's expected one (NAME.expected.txt)");
   command.run(run);

   let command = actions.command(
      "check",
      "run a scenario and compare its transcript with \"expect\"",
   );
   command.argument("scenario");
   register_build(command);
   command.run(check);

   let command = actions.command("build", "configure (once) and build the bench");
   register_build(command);
   command.run(build);
   actions
      .command(
         "generators",
         "the generators a bench can link and their source files",
      )
      .run(generators);
   actions
      .command(
         "migrate",
         "rename the retired poke keys in every scenario and save them",
      )
      .run(migrate);

   let command = actions.command(
      "owner-texts",
      "whether a scenario's transcript prints the effect logic's texts (scenario \"owner_texts\"); with on / off: set \
       it and save",
   );
   command.argument("scenario");
   command.argument("value").optional().choices(SWITCH);
   command.run(owner_texts);
}

fn register_build(command: &mut Parser) {
   command.argument("--rng").help(
      "the generator: default (the engine's) or the reference repo's (bench generators lists them; run / check \
       default to the scenario's \"rng\")",
   );
   command
      .argument("--cache")
      .metavar("DIR")
      .help("the build folder (default: the game's build/bench/RNG)");
   command
      .argument("--jobs")
      .whole()
      .help("parallel compile jobs (default: every core)");
}

fn build_options(arguments: &Arguments) -> BuildOptions {
   BuildOptions {
      generator: arguments.maybe("rng").map(str::to_string),
      folder: arguments.maybe("cache").map(PathBuf::from),
      jobs: arguments.maybe_whole("jobs"),
   }
}

/// Shows the progress of a build or a run apart from the output.
fn show_progress(_: Phase, text: &str) {
   eprintln!("bench: {text}");
}

fn new(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let options = NewScenario {
      format: arguments.maybe("format").map(str::to_string),
      parties: arguments.maybe_list("party"),
      seed: Some(arguments.maybe_whole("seed").unwrap_or(DEFAULT_SEED)),
   };
   let scenario = project.create_scenario(arguments.text("name"), &options)?;
   println!("{}", project.relative_name(scenario.path()));
   Ok(FINE)
}

fn list(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let paths = project.scenario_paths();

   if paths.is_empty() {
      let folder = project.relative_name(&project.scenario_folder());
      println!("no scenarios in {folder} (make one: bench new NAME)");
   }

   for path in paths {
      let name = project.relative_name(&path);
      let scenario = match project.scenario(&path) {
         Ok(scenario) => scenario,
         Err(problem) => {
            println!("{name}  (cannot read: {problem})");
            continue;
         }
      };
      let expected = expected_path(&scenario).map(|path| {
         let file = path.file_name().unwrap_or_default().to_string_lossy();
         let mark = if path.is_file() { "" } else { " (missing)" };
         format!("  expect {file}{mark}")
      });
      let title = scenario.data().get("name").map(plain).unwrap_or_default();
      println!("{name}  {title}{}", expected.unwrap_or_default());
   }

   Ok(FINE)
}

fn validate(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let named = arguments.list("scenarios");
   let paths = if named.is_empty() {
      project.scenario_paths()
   } else {
      let paths: Outcome<Vec<PathBuf>> = named.iter().map(|name| project.find_scenario(name)).collect();
      paths?
   };
   let mut status = FINE;

   for path in paths {
      let name = project.relative_name(&path);
      let problems = match project.scenario(&path) {
         Ok(scenario) => project.scenario_problems(&scenario.data()),
         Err(problem) => vec![problem.to_string()],
      };

      if problems.is_empty() {
         println!("{name}: ok");
         continue;
      }

      status = FAILED;

      for problem in problems {
         println!("{name}: {problem}");
      }
   }

   Ok(status)
}

fn run(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let scenario = project.scenario(&project.find_scenario(arguments.text("scenario"))?)?;
   let traces = form_text::parse_traces(arguments.maybe("trace").unwrap_or_default())?;
   let data = scenario.data().clone();
   check_shape(&data)?;
   let plan = project.bench_plan(Some(&data), &build_options(arguments))?;
   let result = plan.build_and_run(&data, &traces, &Cancel::default(), &mut show_progress)?;

   if arguments.flag("json") {
      for record in &result.records {
         println!("{}", python_line(record));
      }
   } else {
      for row in result.events(|kind| kind != HEADER) {
         if row.kind == LINE {
            println!("{}", row.text);
         } else {
            println!("  [{}] {}", row.kind, row.text);
         }
      }
   }

   let errors = result.errors();

   if !errors.is_empty() {
      for error in errors {
         eprintln!("bench error: {error}");
      }

      return Ok(FAILED);
   }

   if arguments.flag("save_expected") {
      let file = save_expected(&scenario, &result.transcript())?;
      eprintln!("saved the transcript as {}", project.relative_name(&file));
   }

   Ok(FINE)
}

fn check(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let path = project.find_scenario(arguments.text("scenario"))?;
   let scenario = project.scenario(&path)?;
   let name = project.relative_name(&path);

   if expected_path(&scenario).is_none() {
      refuse!("{name} names no expected transcript (run it with --save-expected, or set \"expect\")");
   }

   let plan = project.bench_plan(Some(&scenario.data()), &build_options(arguments))?;
   let problems = plan.check(&path, &Cancel::default(), &mut show_progress)?;

   for problem in &problems {
      println!("FAIL {problem}");
   }

   if !problems.is_empty() {
      return Ok(FAILED);
   }

   println!("{name}: transcript matches");
   Ok(FINE)
}

fn build(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let mut options = build_options(arguments);
   options
      .generator
      .get_or_insert_with(|| DEFAULT_GENERATOR.to_string());
   let plan = project.bench_plan(None, &options)?;
   println!(
      "{}",
      plan.build(&Cancel::default(), &mut show_progress)?.display()
   );
   Ok(FINE)
}

fn generators(arguments: &Arguments) -> Outcome<u8> {
   open(arguments)?;
   let (found, problem) = usable_generators();

   for generator in found {
      match generator.source {
         Some(source) => println!("{}  {}", generator.name, source.display()),
         None => println!("{}  {ENGINE_GENERATOR}", generator.name),
      }
   }

   match problem {
      Some(problem) => Err(studio_core::StudioError::new(problem)),
      None => Ok(FINE),
   }
}

fn owner_texts(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let scenario = project.scenario(&project.find_scenario(arguments.text("scenario"))?)?;

   if let Some(value) = arguments.maybe("value") {
      let is_changed = scenario.edit("Owner texts", |data| Ok(show_owner_texts(data, value == ON)))?;

      if is_changed {
         scenario.save()?;
      }
   }

   let is_shown = shows_owner_texts(&scenario.data());
   println!("owner_texts: {}", if is_shown { ON } else { "off" });
   Ok(FINE)
}

fn migrate(arguments: &Arguments) -> Outcome<u8> {
   let project = open(arguments)?;
   let done = project.migrate_scenarios()?;

   for document in project.edited_documents() {
      if document.schema() == SCENARIO_SCHEMA && document.is_dirty() {
         document.save()?;
      }
   }

   for line in &done {
      println!("{line}");
   }

   if done.is_empty() {
      println!("nothing to migrate");
   } else {
      println!("migrated {} poke key(s)", done.len());
   }

   Ok(FINE)
}

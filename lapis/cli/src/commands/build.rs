//! `build`: builds a game and starts it.

use studio_core::project::game_build::{self, Start, Wish, command_line};
use studio_core::{Outcome, refuse};

use crate::parser::{Arguments, Parser};

/// The target that stands for every one of this computer's.
const ALL_TARGETS: &str = "all";

/// Exit status of a dry run when something is missing.
const MISSING: u8 = 1;

/// The bits of an exit status that the system keeps.
const STATUS_BITS: i32 = 0xFF;

/// Adds the command.
pub fn register(top: &mut Parser) {
   let ids: Vec<&str> = game_build::targets().iter().map(|target| target.id).collect();
   let command = top.command(
      "build",
      "build a game (and start it with --run), as the Studio's Build buttons",
   );
   command
      .argument("game")
      .help("the game's reference/project.json, or its folder");
   command.argument("--target").metavar("ID").help(format!(
      "what to build: {} or {ALL_TARGETS} (default: this computer, {})",
      ids.join(", "),
      game_build::own_target().id
   ));
   command
      .argument("--debug")
      .flag()
      .help("use the debug preset (release otherwise)");
   command
      .argument("--run")
      .dest("start")
      .flag()
      .help("Build and Debug: the debug preset, then start the result");
   command
      .argument("--emulator")
      .metavar("CMD")
      .help("the emulator's command for --run");
   command
      .argument("--list")
      .flag()
      .help("list the targets this computer builds and stop");
   command
      .argument("--dry-run")
      .flag()
      .help("print the commands without running them");
   command.run(build);
}

fn list() {
   for target in game_build::targets() {
      let missing = game_build::missing(target);
      let state = if missing.is_empty() {
         "ready".to_string()
      } else {
         format!("missing {}", missing.join("; "))
      };
      println!(
         "{}: {} ({} / {}) - {state}",
         target.id, target.title, target.debug_preset, target.release_preset
      );
   }
}

fn build(given: &Arguments) -> Outcome<u8> {
   if given.flag("list") {
      list();
      return Ok(0);
   }

   let starts = given.flag("start");
   let target = given.maybe("target").filter(|target| !target.is_empty());

   if starts && target == Some(ALL_TARGETS) {
      refuse!("--run starts one game: pick one --target");
   }

   let ids = [target.unwrap_or(game_build::own_target().id).to_string()];
   let emulator = given.maybe("emulator").filter(|command| !command.is_empty());
   let emulator = emulator.map(command_line::split).transpose()?;
   let wish = Wish {
      is_debug: given.flag("debug") || starts,
      starts,
      emulator: emulator.as_deref(),
   };
   let ids = (target != Some(ALL_TARGETS)).then_some(&ids[..]);
   let plans = game_build::plans(given.text("game"), ids, wish)?;
   let mut status = 0;

   for plan in &plans {
      if !given.flag("dry_run") {
         let own = game_build::run_plan(plan, &mut |line| println!("{line}"));
         let own = u8::try_from(own & STATUS_BITS).unwrap_or(MISSING);
         status = if own == 0 { status } else { own };
         continue;
      }

      let start = match &plan.start {
         Start::With(command) => Some(plan.start_step(command)),
         _ => None,
      };
      plan
         .missing
         .iter()
         .for_each(|missing| println!("missing: {missing}"));

      for step in plan.steps.iter().chain(&start) {
         let folder = command_line::quoted(&step.folder.to_string_lossy());
         println!("(cd {folder} && {})", step.shown());
      }

      if let Start::Impossible(problem) = &plan.start {
         println!("missing: {problem}");
      }

      if !plan.missing.is_empty() || matches!(plan.start, Start::Impossible(_)) {
         status = MISSING;
      }
   }

   Ok(status)
}

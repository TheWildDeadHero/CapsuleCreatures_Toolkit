//! `capsule-studio gba-memory ...`: a build folder's GBA memory checks, stack reserve and memory report.

use std::path::Path;

use studio_core::error::system_message;
use studio_core::gba_memory::{self, ARENA, CHECKS, RESERVE};
use studio_core::{Outcome, StudioError};

use super::common::unless_left_out;
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a report of a program that does not fit.
const NO_FIT: u8 = 1;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "gba-memory",
      "a build folder's GBA memory checks, stack reserve and memory report",
   );
   group
      .argument("build")
      .help("a configured build folder (its CMakeCache.txt)");
   group.commands_named("ACTION");
   group.command("show", "the settings").run(show);

   let command = group.command(
      "set",
      "checks on|off, reserve BYTES, arena BYTES|- (CMake reads them at the next build)",
   );
   command
      .argument("setting")
      .choices(["checks", "reserve", "arena"]);
   command.argument("value");
   command.run(set);

   let command = group.command(
      "report",
      "each GBA program's memory use (read with nm), or a build log's report lines",
   );
   command.argument("--log").help("a build's output to read instead");
   command
      .argument("--arena")
      .whole()
      .help("the screen arena's bytes, to say its share");
   command.run(report);
}

fn show(given: &Arguments) -> Outcome<u8> {
   let settings = gba_memory::settings(Path::new(given.text("build")))?;
   println!("{CHECKS}: {}", if settings.checks { "ON" } else { "OFF" });
   println!("{RESERVE}: {} B", settings.reserve);

   match settings.arena.filter(|&arena| arena != 0) {
      Some(arena) => println!("{ARENA}: {arena} B (overrides every game's screen_arena_bytes)"),
      None => println!("{ARENA}: (each game's screen_arena_bytes)"),
   }

   if !settings.is_gba {
      println!(
         "note: this build folder does not configure a GBA build (the settings apply to GBA links only)"
      );
   }

   Ok(DONE)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let value = given.text("value");
   let (name, value) = match given.text("setting") {
      "checks" => (CHECKS, value.to_uppercase()),
      setting => {
         let name = if setting == "reserve" { RESERVE } else { ARENA };
         (name, unless_left_out(value).unwrap_or_default().to_string())
      }
   };
   gba_memory::set(Path::new(given.text("build")), name, &value)?;
   let shown = if value.is_empty() { "(default)" } else { &value };
   println!("{name} = {shown} (read at the next build)");
   Ok(DONE)
}

fn report(given: &Arguments) -> Outcome<u8> {
   let (mut failures, mut problems) = (Vec::new(), Vec::new());
   let reports = match given.maybe("log").filter(|log| !log.is_empty()) {
      Some(log) => {
         let path = Path::new(log);
         let bytes =
            std::fs::read(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
         let (reports, failed) = gba_memory::read_log(&String::from_utf8_lossy(&bytes));
         failures = failed;
         reports
      }
      None => {
         let (reports, unread) = gba_memory::folder_reports(Path::new(given.text("build")))?;
         problems = unread;
         reports
      }
   };

   for report in &reports {
      println!("{}", report.line());
      report
         .problems()
         .iter()
         .for_each(|problem| println!("  {problem}"));

      if let Some(arena) = given.maybe_whole("arena").filter(|&arena| arena != 0) {
         println!("  {}", report.arena_share(arena)?);
      }
   }

   failures
      .iter()
      .for_each(|failure| println!("link failed: {failure}"));
   problems
      .iter()
      .for_each(|problem| println!("not read: {problem}"));

   if reports.is_empty() && failures.is_empty() {
      println!("no GBA memory report (no linked GBA program, or no report lines in the log)");
   }

   let fits = failures.is_empty() && reports.iter().all(gba_memory::MemoryReport::fits);
   Ok(if fits { DONE } else { NO_FIT })
}

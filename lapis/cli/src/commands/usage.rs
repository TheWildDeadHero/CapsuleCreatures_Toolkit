//! `usage` and `exclude`: what a game's build uses of the engine, and what it can leave out.

use std::path::{Path, PathBuf};

use studio_core::json::Layout;
use studio_core::project::exclusion::{self, EFFECT_LISTS, EffectFilter, EffectState};
use studio_core::project::{self, usage};
use studio_core::{Outcome, gba_memory, refuse};

use crate::parser::{Arguments, Parser};

/// The layout of the printed JSON.
const LAYOUT: Layout = Layout {
   indent: Some(1),
   ascii: true,
};

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let command = top.command(
      "usage",
      "a game's usage report: the engine modules and items its data uses",
   );
   command
      .argument("game")
      .help("a report file, or a game's name (DIR/usage/GAME.json)");
   command
      .argument("--build")
      .metavar("DIR")
      .default(".")
      .help("the build folder (default: the current folder)");
   command
      .argument("--link")
      .metavar("FILE")
      .help("compare with a linker map or nm listing (capsule_GAME.map / .nm)");
   command.argument("--json").flag().help("print JSON");
   command.run(report);

   let command = top.command("exclude", "a game's build usage and its exclusion manifest");
   command
      .argument("manifest")
      .metavar("PROJECT")
      .help("the game's reference/project.json");
   command
      .argument("--build")
      .metavar("DIR")
      .help("the build folder (default: the first one found by the game)");
   command
      .argument("--write")
      .flag()
      .help("save the build's suggestion as the game's manifest");
   command
      .argument("--find")
      .metavar("TEXT")
      .default("")
      .help("list the effect items whose name contains TEXT");
   command
      .argument("--kind")
      .choices(EFFECT_LISTS.map(|list| list.word))
      .help("list the effect items of one kind");
   command
      .argument("--state")
      .choices(EffectState::ALL.map(EffectState::word))
      .help("list the effect items in one state (suggested: offered, not excluded yet)");
   command.run(exclude);
}

fn report(given: &Arguments) -> Outcome<u8> {
   let path = usage::report_path(given.text("game"), Path::new(given.text("build")))?;
   let report = usage::read_report(&path)?;
   let link = given.maybe("link").filter(|link| !link.is_empty());
   let compared = match link {
      Some(link) => {
         let linked = usage::linked(&usage::read_any_text(Path::new(link))?)?;
         Some(usage::compare(&report, &linked))
      }
      None => None,
   };

   if given.flag("json") {
      println!("{}", LAYOUT.format(compared.as_ref().unwrap_or(&report)));
   } else {
      print!(
         "{}",
         compared.map_or_else(
            || usage::summary(&report),
            |compared| usage::comparison_text(&compared)
         )
      );
   }

   Ok(0)
}

/// The build folder given, or the first one by the game.
fn build_folder(game: &Path, given: Option<&str>) -> Outcome<PathBuf> {
   if let Some(folder) = given.filter(|folder| !folder.is_empty()) {
      return Ok(PathBuf::from(folder));
   }

   match gba_memory::build_folders(game).into_iter().next() {
      Some(folder) => Ok(folder),
      None => refuse!("no configured build folder by {}: pass --build", game.display()),
   }
}

fn exclude(given: &Arguments) -> Outcome<u8> {
   let project = project::open(Path::new(given.text("manifest")), None)?;
   let build = build_folder(&project::game_folder(&project), given.maybe("build"))?;
   let usage = exclusion::read_build(&build, &exclusion::game_name(&project)?)?;
   let mut manifest = exclusion::read_manifest(&project)?;

   if given.flag("write") {
      if usage.suggestion.is_none() {
         refuse!(
            "the build wrote no suggestion (usage/GAME.exclude.json): build the game with an engine that has the \
             exclusion manifest"
         );
      }

      let suggested = exclusion::manifest_of(&usage, &exclusion::suggested(&usage), manifest.as_ref());
      let (path, is_new) = exclusion::save(&project, &suggested)?;
      manifest = Some(suggested);

      if is_new {
         project.save()?;
      }

      let note = if is_new {
         format!(" (the project now names it: {})", exclusion::DEFAULT_MANIFEST)
      } else {
         String::new()
      };
      println!("wrote {}{note}", path.display());
   }

   let kind = given.maybe("kind");
   let filter = EffectFilter {
      text: given.text("find").to_string(),
      kind: EFFECT_LISTS
         .iter()
         .map(|list| list.word)
         .find(|word| Some(*word) == kind),
      state: given.maybe("state").and_then(EffectState::named),
   };
   print!("{}", exclusion::summary(&usage, manifest.as_ref(), &filter)?);
   Ok(0)
}

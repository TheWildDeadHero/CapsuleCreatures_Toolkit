//! Building a game and starting it: CMake is configured from the engine's folder with one of its presets into the
//! game's build/PRESET folder, then builds; the result is the program itself, a GBA's ROM or a Dreamcast's disc.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::PROJECT_FILE;
use crate::compilers::manifest_paths::{resolved, user_path};
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json;
use crate::refuse;

pub mod command_line;
mod emulators;
mod host;
mod job;
mod targets;

pub use emulators::command_of;
pub use job::{Ended, Job, run_plan};
pub use targets::{Run, Target, missing, own_target, target, targets};

use targets::{DEVKITPRO_FOLDER, DEVKITPRO_VARIABLE, devkitpro, environment};

/// The folder of a game's builds, and of the engine's.
const BUILD_FOLDER: &str = "build";

/// What the names of a build's results begin with.
const RESULT_PREFIX: &str = "capsule_";

/// What is told after something missing.
const SETUP_HINT: &str = "run the umbrella's ./setup (setup.cmd on Windows) to install it";

/// The desktop library's sources in a build of the engine, which a game's build uses too.
const SDL_SOURCES: &str = "_deps/sdl2-src";

/// A program that a build runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
   /// What it does.
   pub title: String,
   /// The program and its arguments.
   pub command: Vec<String>,
   /// The folder it runs in.
   pub folder: PathBuf,
   /// Variables besides the computer's own.
   pub environment: BTreeMap<String, String>,
}

impl Step {
   /// The command as a shell reads it.
   pub fn shown(&self) -> String {
      command_line::joined(&self.command)
   }

   /// The program's file, looked for on the path the step runs with.
   fn program(&self) -> PathBuf {
      let name = self.command.first().map(String::as_str).unwrap_or_default();
      let path = self.environment.get(host::PATH).map(String::as_str);
      host::which(name, path).unwrap_or_else(|| PathBuf::from(name))
   }
}

/// How a result starts after its build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
   /// It does not.
   No,
   /// With a command before the result's file.
   With(Vec<String>),
   /// It should, but nothing here can start it, and why.
   Impossible(String),
}

/// Everything a build for one target does.
#[derive(Clone, Debug)]
pub struct BuildPlan {
   /// What is built for.
   pub target: &'static Target,
   /// The engine's preset.
   pub preset: &'static str,
   /// The game's name in the build.
   pub name: String,
   /// The build's folder.
   pub folder: PathBuf,
   /// The programs that run, in order.
   pub steps: Vec<Step>,
   /// What this computer lacks; nothing runs then.
   pub missing: Vec<String>,
   /// How the result starts.
   pub start: Start,
}

impl BuildPlan {
   /// The file the build made, once it is there.
   pub fn result(&self) -> Option<PathBuf> {
      self.target.endings.iter().find_map(|ending| {
         let name = format!("{RESULT_PREFIX}{}{ending}", self.name);
         let direct = self.folder.join(&name);
         if direct.is_file() {
            Some(direct)
         } else {
            find_below(&self.folder, &name)
         }
      })
   }

   /// The name of the file the build should make.
   pub fn result_name(&self) -> String {
      let ending = self.target.endings.first().copied().unwrap_or_default();
      format!("{RESULT_PREFIX}{}{ending}", self.name)
   }

   /// The step that starts the result with a command.
   pub fn start_step(&self, command: &[String]) -> Step {
      let result = self
         .result()
         .unwrap_or_else(|| self.folder.join(self.result_name()));
      let file_name = |path: &Path| {
         path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
      };
      let title = match command.last() {
         None => "Starting the game".to_string(),
         Some(program) => format!(
            "Starting {} in {}",
            file_name(&result),
            file_name(Path::new(program))
         ),
      };
      let mut command = command.to_vec();
      command.push(result.to_string_lossy().into_owned());
      Step {
         title,
         command,
         folder: result.parent().unwrap_or(&self.folder).to_path_buf(),
         environment: BTreeMap::new(),
      }
   }
}

/// The first file with a name below a folder, by its path.
fn find_below(folder: &Path, name: &str) -> Option<PathBuf> {
   let mut inside: Vec<PathBuf> = fs::read_dir(folder)
      .ok()?
      .flatten()
      .map(|entry| entry.path())
      .collect();
   inside.sort();
   inside.into_iter().find_map(|path| {
      if path.file_name().is_some_and(|own| own == name) && path.is_file() {
         Some(path)
      } else if path.is_dir() && !path.is_symlink() {
         find_below(&path, name)
      } else {
         None
      }
   })
}

/// The folder of a game: the one given, or the one of its project manifest.
fn game_folder(given: &str) -> Outcome<PathBuf> {
   let path = resolved(&user_path(given));
   let folder = if path.is_file() {
      path.ancestors().nth(2).unwrap_or(&path).to_path_buf()
   } else {
      path
   };

   if !folder.join(PROJECT_FILE).is_file() {
      refuse!("{given} is not a game folder (it has no {PROJECT_FILE})");
   }

   Ok(folder)
}

fn game_name(folder: &Path) -> Outcome<String> {
   let manifest = folder.join(PROJECT_FILE);
   let data = json::load_any(&manifest)
      .map_err(|problem| StudioError::new(format!("cannot read {}: {problem}", manifest.display())))?;

   match data.text("name").filter(|name| !name.is_empty()) {
      Some(name) => Ok(name.to_string()),
      None => refuse!("{} has no name", manifest.display()),
   }
}

/// What to build, and whether to start it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish<'a> {
   /// Whether the debug preset is built.
   pub is_debug: bool,
   /// Whether the result starts.
   pub starts: bool,
   /// The emulator's command; one is looked for when none is given.
   pub emulator: Option<&'a [String]>,
}

/// Plans the build of a game, by its project manifest or its folder, for a target.
pub fn plan(game: &str, target_id: &str, wish: Wish) -> Outcome<BuildPlan> {
   let target = target(target_id)?;
   let game = game_folder(game)?;
   let preset = target.preset(wish.is_debug);
   let mut plan = BuildPlan {
      target,
      preset,
      name: game_name(&game)?,
      folder: game.join(BUILD_FOLDER).join(preset),
      steps: Vec::new(),
      missing: missing(target),
      start: Start::No,
   };
   let engine = match engine::root() {
      Ok(engine) => engine,
      Err(missing) => {
         plan.missing.push(missing.to_string());
         return Ok(plan);
      }
   };
   let shown = |path: &Path| path.to_string_lossy().into_owned();
   let mut configure = vec![
      "cmake".to_string(),
      "--preset".to_string(),
      preset.to_string(),
      "-B".to_string(),
      shown(&plan.folder),
      format!("-DCAPSULE_GAMES={}", game.display()),
      "-DCAPSULE_ENGINE_TESTS=OFF".to_string(),
   ];
   let library = engine.join(BUILD_FOLDER).join(preset).join(SDL_SOURCES);

   if library.join("CMakeLists.txt").is_file() {
      configure.push(format!("-DFETCHCONTENT_SOURCE_DIR_SDL2={}", library.display()));
   }

   let kit = devkitpro();
   let is_told = std::env::var_os(DEVKITPRO_VARIABLE).is_some();

   if target.run == Run::Gba && kit != Path::new(DEVKITPRO_FOLDER) && !is_told {
      configure.push(format!("-D{DEVKITPRO_VARIABLE}={}", kit.display()));
   }

   let build = vec!["cmake".to_string(), "--build".to_string(), shown(&plan.folder)];
   let steps = [("Configuring", configure), ("Building", build)];
   plan.steps = steps
      .into_iter()
      .map(|(does, command)| Step {
         title: format!("{does} {} ({preset})", plan.name),
         command,
         folder: engine.clone(),
         environment: environment(target),
      })
      .collect();

   for missing in &mut plan.missing {
      missing.push_str("; ");
      missing.push_str(SETUP_HINT);
   }

   if wish.starts {
      let command = match wish.emulator {
         Some(command) => Some(command.to_vec()),
         None => emulators::find(target.run)?,
      };
      plan.start = match command {
         Some(command) => Start::With(command),
         None => Start::Impossible(emulators::wanted(target.run)),
      };
   }

   Ok(plan)
}

/// Plans builds for several targets; for every one of this computer's when none are named.
pub fn plans(game: &str, target_ids: Option<&[String]>, wish: Wish) -> Outcome<Vec<BuildPlan>> {
   match target_ids {
      Some(ids) => ids.iter().map(|id| plan(game, id, wish)).collect(),
      None => targets()
         .iter()
         .map(|target| plan(game, target.id, wish))
         .collect(),
   }
}

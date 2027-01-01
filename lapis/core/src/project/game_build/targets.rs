//! What this computer can build a game for, and what it lacks for that.

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::thread;

use super::host::{PATH, missing_cmake, missing_compiler, variable, which};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// How a build's result starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Run {
   /// By itself.
   Native,
   /// In a Game Boy Advance emulator.
   Gba,
   /// In a Dreamcast emulator.
   Dreamcast,
}

impl Run {
   /// Its word in the settings.
   pub fn word(self) -> &'static str {
      match self {
         Self::Native => "native",
         Self::Gba => "gba",
         Self::Dreamcast => "dreamcast",
      }
   }
}

/// Something a game can be built for: a pair of the engine's presets and what they make.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
   /// Its word.
   pub id: &'static str,
   /// What the user reads.
   pub title: &'static str,
   /// The preset for finding faults.
   pub debug_preset: &'static str,
   /// The preset for playing.
   pub release_preset: &'static str,
   /// How the result starts.
   pub run: Run,
   /// The endings its result can have, the preferred one first.
   pub endings: &'static [&'static str],
}

impl Target {
   /// The preset of a debug or a release build.
   pub fn preset(&self, is_debug: bool) -> &'static str {
      if is_debug {
         self.debug_preset
      } else {
         self.release_preset
      }
   }
}

const WINDOWS: Target = Target {
   id: "desktop",
   title: "This PC (Windows)",
   debug_preset: "windows-debug",
   release_preset: "windows-release",
   run: Run::Native,
   endings: &[".exe"],
};

const MACOS: Target = Target {
   title: "This PC (macOS)",
   ..LINUX
};

const LINUX: Target = Target {
   id: "desktop",
   title: "This PC (Linux)",
   debug_preset: "desktop-debug",
   release_preset: "desktop-release",
   run: Run::Native,
   endings: &[""],
};

const GBA: Target = Target {
   id: "gba",
   title: "Game Boy Advance",
   debug_preset: "gba-debug",
   release_preset: "gba-release",
   run: Run::Gba,
   endings: &[".gba"],
};

const DREAMCAST: Target = Target {
   id: "dreamcast",
   title: "Dreamcast",
   debug_preset: "dc-debug",
   release_preset: "dc-release",
   run: Run::Dreamcast,
   // Without the tool that makes discs there is only the program, which emulators start too.
   endings: &[".cdi", ".elf"],
};

/// What this computer builds, itself first.
pub fn targets() -> &'static [Target] {
   const ON_WINDOWS: &[Target] = &[WINDOWS, GBA];
   const ON_MACOS: &[Target] = &[MACOS, GBA, DREAMCAST];
   const ON_LINUX: &[Target] = &[LINUX, GBA, DREAMCAST];

   if cfg!(windows) {
      ON_WINDOWS
   } else if cfg!(target_os = "macos") {
      ON_MACOS
   } else {
      ON_LINUX
   }
}

/// The target of this computer itself.
pub fn own_target() -> &'static Target {
   &targets()[0]
}

/// The target with a word.
pub fn target(id: &str) -> Outcome<&'static Target> {
   if let Some(target) = targets().iter().find(|target| target.id == id) {
      return Ok(target);
   }

   let ids: Vec<&str> = targets().iter().map(|target| target.id).collect();
   refuse!(
      "this computer cannot build {} (it builds {})",
      repr_text(id),
      ids.join(", ")
   );
}

/// The variable with the number of compilers that run at once.
const JOBS_VARIABLE: &str = "CMAKE_BUILD_PARALLEL_LEVEL";

/// MSYS2, whose compiler builds on Windows: the variable with its folder, the usual folder, and its programs' folders.
const MSYS2_VARIABLE: &str = "MSYS2_ROOT";
const MSYS2_FOLDER: &str = "C:/msys64";
const MSYS2_PROGRAMS: [&str; 2] = ["ucrt64/bin", "usr/bin"];

/// The programs a build on Windows needs, and what they are.
const WINDOWS_PROGRAMS: [(&str, &str); 3] = [
   ("ninja", "Ninja"),
   ("gcc", "MSYS2's UCRT64 gcc"),
   ("g++", "MSYS2's UCRT64 g++"),
];

/// devkitPro, with the GBA's tools: the variable with its folder, the folder the engine expects, and its installer's
/// on Windows.
pub(super) const DEVKITPRO_VARIABLE: &str = "DEVKITPRO";
pub(super) const DEVKITPRO_FOLDER: &str = "/opt/devkitpro";
const DEVKITPRO_ON_WINDOWS: &str = "C:/devkitPro";

/// KallistiOS, with the Dreamcast's tools: the variable with its script, and the usual one.
const KALLISTIOS_VARIABLE: &str = "KOS_ENVIRON";
const KALLISTIOS_SCRIPT: &str = "/opt/toolchains/dc/kos/environ.sh";

/// The path with MSYS2's programs first, when the compiler is only there.
fn msys2_path() -> Option<String> {
   if which("gcc", None).is_some() {
      return None;
   }

   let root = PathBuf::from(variable(MSYS2_VARIABLE).unwrap_or_else(|| MSYS2_FOLDER.to_string()));
   let folders: Vec<PathBuf> = MSYS2_PROGRAMS
      .iter()
      .map(|folder| root.join(folder))
      .filter(|folder| folder.is_dir())
      .collect();

   if folders.is_empty() {
      return None;
   }

   let known = env::var(PATH).unwrap_or_default();
   let all = folders.into_iter().chain(env::split_paths(&known));
   env::join_paths(all)
      .ok()
      .map(|path| path.to_string_lossy().into_owned())
}

/// devkitPro's folder, which may not be there.
pub(super) fn devkitpro() -> PathBuf {
   let given = variable(DEVKITPRO_VARIABLE).map(PathBuf::from);
   let usual = PathBuf::from(DEVKITPRO_FOLDER);
   let installed = PathBuf::from(DEVKITPRO_ON_WINDOWS);

   match given {
      Some(given) if given.is_dir() => given,
      _ if cfg!(windows) && !usual.is_dir() && installed.is_dir() => installed,
      Some(given) => given,
      None => usual,
   }
}

/// The variables a target's build needs besides the computer's own.
pub(super) fn environment(target: &Target) -> BTreeMap<String, String> {
   let mut environment = BTreeMap::new();

   if env::var_os(JOBS_VARIABLE).is_none() {
      let processors = thread::available_parallelism().map_or(1, |count| count.get());
      environment.insert(JOBS_VARIABLE.to_string(), processors.to_string());
   }

   if target.run == Run::Native && cfg!(windows) {
      environment.extend(msys2_path().map(|path| (PATH.to_string(), path)));
   }

   environment
}

/// Whether a program is in a folder, with or without the ending of Windows.
fn has_program(folder: &Path, name: &str) -> bool {
   ["", ".exe"]
      .iter()
      .any(|ending| folder.join(format!("{name}{ending}")).is_file())
}

/// What this computer lacks to build for a target.
pub fn missing(target: &Target) -> Vec<String> {
   let mut missing: Vec<String> = missing_cmake().into_iter().collect();
   let folder_of = |name: &str, usual: PathBuf| variable(name).map_or(usual, PathBuf::from);

   match target.run {
      Run::Native if cfg!(windows) => {
         let environment = environment(target);
         let path = environment.get(PATH).map(String::as_str);
         let programs = WINDOWS_PROGRAMS
            .iter()
            .filter(|(program, _)| which(program, path).is_none());
         missing.extend(
            programs
               .map(|(program, what)| format!("{what} ({program} on PATH or in {MSYS2_FOLDER}/ucrt64/bin)")),
         );
      }
      Run::Native => missing.extend(missing_compiler()),
      Run::Gba => {
         let kit = devkitpro();
         let compiler = folder_of("DEVKITARM", kit.join("devkitARM"));
         let library = folder_of("LIBGBA", kit.join("libgba"));
         let tools = kit.join("tools/bin");

         if !has_program(&compiler.join("bin"), "arm-none-eabi-g++") {
            missing.push(format!(
               "devkitARM (looked in {}; set {DEVKITPRO_VARIABLE})",
               compiler.display()
            ));
         }

         if !library.join("lib/libgba.a").is_file() {
            missing.push(format!("libgba (looked in {}; set LIBGBA)", library.display()));
         }

         if !has_program(&tools, "gbafix") {
            missing.push(format!("gbafix (looked in {})", tools.display()));
         }
      }
      Run::Dreamcast => {
         let script = folder_of(KALLISTIOS_VARIABLE, PathBuf::from(KALLISTIOS_SCRIPT));

         if !script.is_file() {
            missing.push(format!(
               "KallistiOS (no {}; set {KALLISTIOS_VARIABLE})",
               script.display()
            ));
         }
      }
   }

   missing
}

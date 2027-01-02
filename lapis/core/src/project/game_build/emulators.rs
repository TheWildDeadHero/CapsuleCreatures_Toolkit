//! The emulators that start a console's game: those its target package names, as far as this computer has them.

use std::env::consts::ARCH;
use std::path::{Path, PathBuf};

use super::command_line;
use super::host::which;
use super::places::{Places, named_variable, words, words_here};
use super::targets::Target;
use crate::error::Outcome;
use crate::json::Json;
use crate::packages::{SYSTEM, TargetPackage};

/// Flatpak's program, and where it has its applications: for everyone, and for the user.
const FLATPAK: &str = "flatpak";
const FLATPAK_FOLDERS: [&str; 2] = ["/var/lib/flatpak/app", "{home}/.local/share/flatpak/app"];

/// The program that starts Windows programs elsewhere, and how those end.
const WINE: &str = "wine";
const WINDOWS_ENDING: &str = ".exe";

/// What stands for the result in an emulator's arguments.
const FILE_WORD: &str = "{file}";

/// The packages' word for a processor that Rust calls otherwise.
const ARM: (&str, &str) = ("aarch64", "arm64");

/// What starts a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Starter {
   /// The program and its first arguments; nothing for a result that starts by itself.
   pub command: Vec<String>,
   /// The arguments after them, one of which stands for the result.
   arguments: Vec<String>,
}

impl Starter {
   /// A command that ends with the result's file.
   pub fn new(command: Vec<String>) -> Self {
      Self {
         command,
         arguments: vec![FILE_WORD.to_string()],
      }
   }

   /// The whole command that starts a result.
   pub(super) fn starting(&self, result: &Path) -> Vec<String> {
      let result = result.to_string_lossy();
      let arguments = self.arguments.iter().map(|word| word.replace(FILE_WORD, &result));
      self.command.iter().cloned().chain(arguments).collect()
   }
}

/// An emulator this computer has.
struct Found {
   starter: Starter,
   /// The files the user still has to name for it, such as a console's own programs.
   missing_files: Vec<String>,
}

fn shown(path: &Path) -> String {
   path.to_string_lossy().into_owned()
}

/// The file that the variable of a key names, when it is there.
fn named_file(table: &Json, key: &str) -> Option<PathBuf> {
   let file = named_variable(table, key).map(PathBuf::from);
   file.filter(|file| file.is_file())
}

/// The copy of an emulator that its package carries for this computer.
fn carried(emulator: &Json) -> Option<PathBuf> {
   let processor = if ARCH == ARM.0 { ARM.1 } else { ARCH };
   let copy = emulator.get("bundled")?.get(&format!("{SYSTEM}-{processor}"))?;
   copy
      .text("program")
      .map(PathBuf::from)
      .filter(|file| file.is_file())
}

/// The command of an application from Flatpak.
fn flatpak(id: &str, places: &Places) -> Option<Vec<String>> {
   which(FLATPAK, None)?;
   let mut folders = FLATPAK_FOLDERS.iter().filter_map(|folder| places.path(folder));
   let is_there = folders.any(|folder| folder.join(id).is_dir());
   is_there.then(|| [FLATPAK, "run", id].map(str::to_string).to_vec())
}

/// An emulator's command; nothing when this computer does not have it. The user's own variable counts first, then the
/// copy in the package, the search path, Flatpak and the usual places.
fn command(emulator: &Json, places: &Places) -> Option<Vec<String>> {
   let given = named_file(emulator, "env");

   if given.is_none()
      && let Some(program) = carried(emulator)
   {
      return Some(vec![shown(&program)]);
   }

   let installed = given.or_else(|| words(emulator, "programs").find_map(|name| which(name, None)));

   if installed.is_none()
      && let Some(command) = emulator.text("flatpak").and_then(|id| flatpak(id, places))
   {
      return Some(command);
   }

   let usual = || {
      let mut all = emulator.get("places").into_iter().flat_map(words_here);
      all.find_map(|place| places.file(place))
   };
   let program = installed.or_else(usual)?;
   let needs_wine = !cfg!(windows) && emulator.get("windows_program").is_some_and(Json::is_true);
   let wine = if needs_wine {
      Some(which(WINE, None)?)
   } else {
      None
   };
   Some(wine.iter().chain([&program]).map(|path| shown(path)).collect())
}

/// The files an emulator needs that the user has not named.
fn missing_files(emulator: &Json) -> Vec<String> {
   emulator
      .entries("firmware")
      .iter()
      .filter(|file| file.get("required").is_some_and(Json::is_true) && named_file(file, "env").is_none())
      .map(|file| {
         let text = |key: &str| file.text(key).unwrap_or_default();
         let note = file
            .text("note")
            .map(|note| format!(" ({note})"))
            .unwrap_or_default();
         format!("{}: {}{note}", text("env"), text("name"))
      })
      .collect()
}

/// The emulators of a package that this computer has, the one to use first.
fn emulators(package: &TargetPackage) -> Outcome<Vec<Found>> {
   let places = Places::of(package);
   let mut found = Vec::new();

   if let Some(whole) = package.run().and_then(|run| named_variable(run, "env")) {
      found.push(Found {
         starter: Starter::new(command_line::split(&whole)?),
         missing_files: Vec::new(),
      });
   }

   for emulator in package.emulators() {
      let Some(command) = command(emulator, &places) else {
         continue;
      };
      let mut starter = Starter::new(command);

      if emulator.has("arguments") {
         starter.arguments = words(emulator, "arguments").map(str::to_string).collect();
      }

      found.push(Found {
         starter,
         missing_files: missing_files(emulator),
      });
   }

   // One that can start now goes before one that still needs a file; the package's order stays otherwise.
   found.sort_by_key(|one| !one.missing_files.is_empty());
   Ok(found)
}

/// What starts a target's result; nothing when no emulator is found that can start now.
pub(super) fn starter(target: &Target) -> Outcome<Option<Starter>> {
   if target.is_native {
      return Ok(Some(Starter::new(Vec::new())));
   }

   let first = emulators(target.package)?.into_iter().next();
   Ok(first
      .filter(|one| one.missing_files.is_empty())
      .map(|one| one.starter))
}

/// What is said when nothing starts a package's result.
pub(super) fn wanted(package: &TargetPackage) -> Outcome<String> {
   if let Some(first) = emulators(package)?.first() {
      let program = first.starter.command.last().map(Path::new);
      let name = program.and_then(Path::file_name).unwrap_or_default();
      return Ok(format!(
         "{} needs a file of yours: set {}",
         name.display(),
         first.missing_files.join("; ")
      ));
   }

   let run = package.run();
   let mut text = match run.and_then(|run| run.text("note")) {
      Some(note) => note.to_string(),
      None => {
         let names: Vec<&str> = package
            .emulators()
            .iter()
            .filter_map(|one| one.text("name"))
            .collect();
         format!(
            "no emulator for {} found: install {}",
            package.name(),
            names.join(" or ")
         )
      }
   };

   if let Some(variable) = run.and_then(|run| run.text("env")) {
      text.push_str(&format!(", or set {variable} to the emulator's command"));
   }

   Ok(text)
}

/// The command of a program the user chose: one of Windows starts in Wine elsewhere.
pub fn command_of(program: &str) -> Vec<String> {
   if !cfg!(windows) && program.to_lowercase().ends_with(WINDOWS_ENDING) {
      vec![WINE.to_string(), program.to_string()]
   } else {
      vec![program.to_string()]
   }
}

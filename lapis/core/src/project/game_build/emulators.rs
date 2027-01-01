//! The emulators that start a console's game.

use std::path::{Path, PathBuf};

use super::command_line;
use super::host::{home, variable, which};
use super::targets::Run;
use crate::engine;
use crate::error::Outcome;

/// The variable with a GBA emulator's command.
const GBA_VARIABLE: &str = "CAPSULE_GBA_EMULATOR";

/// The variable with a Dreamcast emulator's command.
const DREAMCAST_VARIABLE: &str = "CAPSULE_DC_EMULATOR";

/// The variable with No$GBA's program.
const NOCASH_VARIABLE: &str = "CAPSULE_NOCASH_GBA";

/// Where Flatpak has its applications: for everyone, and for the user (from the home folder).
const FLATPAK_FOLDER: &str = "/var/lib/flatpak/app";
const FLATPAK_USER_FOLDER: &str = ".local/share/flatpak/app";

/// mGBA: its programs, its Flatpak, and where it is on other systems.
const MGBA_PROGRAMS: [&str; 3] = ["mgba-qt", "mgba", "mGBA"];
const MGBA_FLATPAK: &str = "io.mgba.mGBA";
const MGBA_PLACES: [&str; 3] = [
   "/Applications/mGBA.app/Contents/MacOS/mGBA",
   "C:/Program Files/mGBA/mGBA.exe",
   "C:/Program Files (x86)/mGBA/mGBA.exe",
];

/// mGBA built from its sources beside the engine's repositories.
const MGBA_BUILDS: [&str; 4] = [
   "mgba/build/qt/mgba-qt",
   "mgba/build/mgba-qt",
   "mgba/build/qt/mGBA.exe",
   "mgba/build/mGBA.exe",
];

/// No$GBA: its program, the folders it may be in, and Wine's drive C (from the home folder).
const NOCASH_PROGRAM: &str = "NO$GBA.EXE";
const NOCASH_FOLDERS: [&str; 3] = ["no$gba", "nocash", "NO$GBA"];
const WINE_DRIVE: &str = ".wine/drive_c";

/// The program that starts Windows programs elsewhere.
const WINE: &str = "wine";

/// Dreamcast emulators, the preferred one first, and Flycast's Flatpak.
const DREAMCAST_PROGRAMS: [&str; 3] = ["flycast", "redream", "lxdream"];
const DREAMCAST_FLATPAK: &str = "org.flycast.Flycast";

fn shown(path: &Path) -> String {
   path.to_string_lossy().into_owned()
}

/// The command of an application from Flatpak.
fn flatpak(id: &str) -> Option<Vec<String>> {
   which("flatpak", None)?;
   let folders = [PathBuf::from(FLATPAK_FOLDER), home().join(FLATPAK_USER_FOLDER)];
   let is_there = folders.iter().any(|folder| folder.join(id).is_dir());
   is_there.then(|| ["flatpak", "run", id].map(str::to_string).to_vec())
}

/// The folder that holds the repositories, the engine's among them.
fn workspace() -> Option<PathBuf> {
   Some(engine::root().ok()?.parent()?.parent()?.to_path_buf())
}

fn nocash() -> Option<Vec<String>> {
   let in_folders = |start: PathBuf| NOCASH_FOLDERS.map(|folder| start.join(folder).join(NOCASH_PROGRAM));
   let program = variable(NOCASH_VARIABLE)
      .map(PathBuf::from)
      .into_iter()
      .chain(which(NOCASH_PROGRAM, None))
      .chain(workspace().into_iter().flat_map(in_folders))
      .chain(in_folders(home().join(WINE_DRIVE)))
      .find(|place| place.is_file())?;

   if cfg!(windows) {
      return Some(vec![shown(&program)]);
   }

   Some(vec![shown(&which(WINE, None)?), shown(&program)])
}

fn gba_emulator() -> Option<Vec<String>> {
   let installed = MGBA_PROGRAMS.iter().find_map(|program| which(program, None));

   if let Some(program) = installed {
      return Some(vec![shown(&program)]);
   }

   if let Some(command) = flatpak(MGBA_FLATPAK) {
      return Some(command);
   }

   let built = workspace()
      .into_iter()
      .flat_map(|workspace| MGBA_BUILDS.map(|build| workspace.join(build)));
   let known = MGBA_PLACES
      .iter()
      .map(PathBuf::from)
      .chain(built)
      .find(|place| place.is_file());

   match known {
      Some(program) => Some(vec![shown(&program)]),
      None => nocash(),
   }
}

fn dreamcast_emulator() -> Option<Vec<String>> {
   let installed = DREAMCAST_PROGRAMS.iter().find_map(|program| which(program, None));

   match installed {
      Some(program) => Some(vec![shown(&program)]),
      None => flatpak(DREAMCAST_FLATPAK),
   }
}

/// The command that starts a result, before the file's name: nothing in it for a program that starts by itself. None
/// when no emulator is found.
pub(super) fn find(run: Run) -> Outcome<Option<Vec<String>>> {
   let named = match run {
      Run::Native => return Ok(Some(Vec::new())),
      Run::Gba => variable(GBA_VARIABLE),
      Run::Dreamcast => variable(DREAMCAST_VARIABLE),
   };

   match named {
      Some(command) => command_line::split(&command).map(Some),
      None if run == Run::Gba => Ok(gba_emulator()),
      None => Ok(dreamcast_emulator()),
   }
}

/// What is said when no emulator is found.
pub(super) fn wanted(run: Run) -> String {
   if run == Run::Gba {
      format!(
         "no GBA emulator found: install mGBA (or No$GBA), or set {GBA_VARIABLE} to the emulator's command"
      )
   } else {
      format!(
         "no Dreamcast emulator found: install Flycast, or set {DREAMCAST_VARIABLE} to the emulator's command"
      )
   }
}

/// The command of a program the user chose: one of Windows starts in Wine elsewhere.
pub fn command_of(program: &str) -> Vec<String> {
   if !cfg!(windows) && program.to_lowercase().ends_with(".exe") {
      vec![WINE.to_string(), program.to_string()]
   } else {
      vec![program.to_string()]
   }
}

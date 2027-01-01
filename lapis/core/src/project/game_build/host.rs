//! What this computer has: programs on its path, CMake, compilers and the consoles' tools.

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// The variable with the folders programs are in.
pub(super) const PATH: &str = "PATH";

/// The oldest CMake that reads the engine's presets.
const OLDEST_CMAKE: (u32, u32) = (3, 24);

/// The compilers looked for.
const COMPILERS: [&str; 4] = ["c++", "g++", "clang++", "cl"];

/// The variable that names a compiler.
const COMPILER_VARIABLE: &str = "CXX";

/// How long CMake may take to tell its version, and how often it is looked at.
const VERSION_TIME: Duration = Duration::from_secs(20);
const VERSION_PAUSE: Duration = Duration::from_millis(5);

/// A variable that is set to something.
pub(super) fn variable(name: &str) -> Option<String> {
   env::var(name).ok().filter(|value| !value.is_empty())
}

/// The user's home folder.
pub(super) fn home() -> PathBuf {
   PathBuf::from(variable("HOME").unwrap_or_default())
}

#[cfg(unix)]
fn is_program(path: &Path) -> bool {
   use std::os::unix::fs::PermissionsExt;
   const EXECUTABLE: u32 = 0o111;
   path
      .metadata()
      .is_ok_and(|found| found.is_file() && found.permissions().mode() & EXECUTABLE != 0)
}

#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
   path.is_file()
}

/// The endings a program's file may have beside none.
const PROGRAM_ENDINGS: [&str; 2] = ["", ".exe"];

/// A program in the folders of a path, or of the computer's own when none is given.
pub(super) fn which(name: &str, path: Option<&str>) -> Option<PathBuf> {
   let endings = if cfg!(windows) {
      &PROGRAM_ENDINGS[..]
   } else {
      &PROGRAM_ENDINGS[..1]
   };
   let named = |start: &Path| {
      endings
         .iter()
         .map(|ending| {
            start.with_file_name(format!(
               "{}{ending}",
               start.file_name().unwrap_or_default().display()
            ))
         })
         .find(|file| is_program(file))
   };

   if Path::new(name).components().count() > 1 {
      return named(Path::new(name));
   }

   let folders = path.map(str::to_string).or_else(|| env::var(PATH).ok())?;
   env::split_paths(&folders).find_map(|folder| named(&folder.join(name)))
}

/// What a program prints, unless it takes too long.
fn output_of(program: &Path, argument: &str) -> Option<String> {
   let mut child = Command::new(program)
      .arg(argument)
      .stdin(Stdio::null())
      .stdout(Stdio::piped())
      .stderr(Stdio::null())
      .spawn()
      .ok()?;
   let start = Instant::now();

   while child.try_wait().ok()?.is_none() {
      if start.elapsed() > VERSION_TIME {
         let _ = child.kill();
         let _ = child.wait();
         return None;
      }

      thread::sleep(VERSION_PAUSE);
   }

   let mut text = Vec::new();
   child.stdout?.read_to_end(&mut text).ok()?;
   Some(String::from_utf8_lossy(&text).into_owned())
}

/// The first "major.minor" in a text.
fn version_in(text: &str) -> Option<(u32, u32)> {
   let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();

   text.match_indices('.').find_map(|(at, _)| {
      let before = &text[..at];
      let start = before.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |last| {
         last + before[last..].chars().next().map_or(1, char::len_utf8)
      });
      let after = &text[at + 1..];
      Some((
         before[start..].parse().ok()?,
         after[..digits(after)].parse().ok()?,
      ))
   })
}

/// What is wrong with this computer's CMake.
pub(super) fn missing_cmake() -> Option<String> {
   let (major, minor) = OLDEST_CMAKE;
   let wanted = format!("CMake {major}.{minor} or newer");
   let Some(cmake) = which("cmake", None) else {
      return Some(format!("{wanted} (cmake on PATH)"));
   };
   let version = output_of(&cmake, "--version").as_deref().and_then(version_in);

   match version {
      Some(version) if version >= OLDEST_CMAKE => None,
      Some((major, minor)) => Some(format!("{wanted} (found {major}.{minor})")),
      None => Some(format!("{wanted} (found unknown)")),
   }
}

/// What is said when this computer has no C++ compiler.
pub(super) fn missing_compiler() -> Option<String> {
   let named = variable(COMPILER_VARIABLE);
   let named = named
      .as_deref()
      .and_then(|command| command.split_whitespace().next());
   let is_there = named
      .into_iter()
      .chain(COMPILERS)
      .any(|compiler| which(compiler, None).is_some());
   (!is_there).then(|| {
      format!(
         "a C++20 compiler ({} on PATH, or {COMPILER_VARIABLE})",
         COMPILERS.join(", ")
      )
   })
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_versions() {
      assert_eq!(version_in("cmake version 3.28.3\n\nCMake suite"), Some((3, 28)));
      assert_eq!(version_in("version. 4.1-rc2"), Some((4, 1)));
      assert_eq!(version_in("none"), None);
   }
}

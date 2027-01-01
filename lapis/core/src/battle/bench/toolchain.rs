//! What building a bench needs of the computer: CMake and a C++ compiler.

use std::env;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// The program that builds.
pub const CMAKE: &str = "cmake";

/// The oldest CMake the engine takes: major and minor number.
const OLDEST_CMAKE: (u32, u32) = (3, 24);

/// The C++ compilers looked for.
const COMPILERS: [&str; 4] = ["c++", "g++", "clang++", "cl"];

/// The environment variable that names the C++ compiler.
const COMPILER_VARIABLE: &str = "CXX";

/// How long CMake may take to say its version.
const VERSION_TIMEOUT: Duration = Duration::from_secs(20);

/// Finds a program: a path, or a name in the folders for programs.
fn find_program(name: &str) -> Option<PathBuf> {
   let file = if name.ends_with(env::consts::EXE_SUFFIX) {
      name.to_string()
   } else {
      format!("{name}{}", env::consts::EXE_SUFFIX)
   };
   let path = PathBuf::from(&file);

   if path.components().count() > 1 {
      return path.is_file().then_some(path);
   }

   let folders = env::var_os("PATH")?;
   env::split_paths(&folders)
      .map(|folder| folder.join(&file))
      .find(|path| path.is_file())
}

/// The first "MAJOR.MINOR" of a text.
fn version_in(text: &str) -> Option<(u32, u32)> {
   let digits_after = |at: usize| {
      let rest = &text[at..];
      &rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())]
   };
   text.match_indices('.').find_map(|(dot, _)| {
      let start = text[..dot]
         .rfind(|c: char| !c.is_ascii_digit())
         .map_or(0, |at| at + text[at..].chars().next().map_or(1, char::len_utf8));
      Some((
         text[start..dot].parse().ok()?,
         digits_after(dot + 1).parse().ok()?,
      ))
   })
}

/// What a program prints for its version; nothing when it cannot run or takes too long.
fn version_text(program: PathBuf) -> String {
   let (sender, receiver) = mpsc::channel();
   thread::spawn(move || {
      let output = Command::new(program)
         .arg("--version")
         .stdin(Stdio::null())
         .stderr(Stdio::null())
         .output();
      sender.send(output)
   });

   match receiver.recv_timeout(VERSION_TIMEOUT) {
      Ok(Ok(output)) => String::from_utf8_lossy(&output.stdout).into_owned(),
      _ => String::new(),
   }
}

/// What is missing when there is no CMake, or only one that is too old.
pub fn missing_cmake() -> Option<String> {
   let (major, minor) = OLDEST_CMAKE;
   let wanted = format!("CMake {major}.{minor} or newer");
   let Some(cmake) = find_program(CMAKE) else {
      return Some(format!("{wanted} (cmake on PATH)"));
   };
   let version = version_in(&version_text(cmake));

   match version {
      Some(version) if version >= OLDEST_CMAKE => None,
      Some((major, minor)) => Some(format!("{wanted} (found {major}.{minor})")),
      None => Some(format!("{wanted} (found unknown)")),
   }
}

/// What is missing when there is no C++ compiler.
pub fn missing_compiler() -> Option<String> {
   let named = env::var(COMPILER_VARIABLE).unwrap_or_default();
   let named = named.split_whitespace().next();
   let is_found = named
      .into_iter()
      .chain(COMPILERS)
      .any(|name| find_program(name).is_some());
   (!is_found).then(|| {
      format!(
         "a C++20 compiler ({} on PATH, or {COMPILER_VARIABLE})",
         COMPILERS.join(", ")
      )
   })
}

/// What a build needs and this computer does not have.
pub fn missing_tools() -> Vec<String> {
   [missing_cmake(), missing_compiler()]
      .into_iter()
      .flatten()
      .collect()
}

/// Says what a bench needs.
pub fn missing_tools_text(missing: &[String]) -> String {
   format!(
      "The bench is a compiled engine program: building it needs {}. Install them (the studio's installer offers \
       them) and run again; scenarios can be edited, validated and saved meanwhile.",
      missing.join("; ")
   )
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_versions() {
      assert_eq!(version_in("cmake version 3.28.3\n"), Some((3, 28)));
      assert_eq!(version_in("a. b 4.0-rc1"), Some((4, 0)));
      assert_eq!(version_in("nothing"), None);
   }
}

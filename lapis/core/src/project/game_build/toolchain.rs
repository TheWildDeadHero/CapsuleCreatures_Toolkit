//! What building for a target package takes, and what of it this computer lacks. The Python editor does the same in
//! peridot/target_packages/hosts.py.

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;
use std::thread;

use super::host::{PATH, version_in, version_of, which};
use super::places::{Places, named_variable, words};
use super::targets::Target;
use crate::json::{Json, JsonObject};
use crate::packages::{ANY_SYSTEM, SYSTEM, TargetPackage};

/// The variable with the number of compilers that run at once.
const JOBS_VARIABLE: &str = "CMAKE_BUILD_PARALLEL_LEVEL";

/// The path with the folders a package adds to it, when it adds any here.
fn longer_path(package: &TargetPackage, places: &Places) -> Option<String> {
   let added = package.toolchain()?.get("path")?.get(SYSTEM)?;
   let known = env::var(PATH).unwrap_or_default();

   // Not when a program they are for is on the path already.
   if added.text("unless").and_then(|name| which(name, None)).is_some() {
      return None;
   }

   let folders: Vec<PathBuf> = words(added, "folders")
      .filter_map(|folder| places.path(folder))
      .filter(|folder| folder.is_dir())
      .collect();

   if folders.is_empty() {
      return None;
   }

   let all = folders.into_iter().chain(env::split_paths(&known));
   let path = env::join_paths(all).ok()?;
   Some(path.to_string_lossy().into_owned())
}

/// The variables a package's build needs besides the computer's own.
pub(super) fn environment(package: &TargetPackage) -> BTreeMap<String, String> {
   let mut environment = BTreeMap::new();

   if env::var_os(JOBS_VARIABLE).is_none() {
      let processors = thread::available_parallelism().map_or(1, |count| count.get());
      environment.insert(JOBS_VARIABLE.to_string(), processors.to_string());
   }

   let path = longer_path(package, &Places::of(package));
   environment.extend(path.map(|path| (PATH.to_string(), path)));
   environment
}

/// The CMake variables a package sets on this system, with / in their paths.
pub(super) fn definitions(package: &TargetPackage) -> Vec<(String, String)> {
   let places = Places::of(package);
   let given = package.toolchain().and_then(|needs| needs.get("definitions"));
   let mut wanted = JsonObject::new();

   for system in [ANY_SYSTEM, SYSTEM] {
      let own = given.and_then(|all| all.get(system)?.as_object());
      wanted.extend(own.cloned().unwrap_or_default());
   }

   wanted
      .into_iter()
      .filter_map(|(name, value)| {
         let value = places.filled(value.as_text()?)?;
         let value = if cfg!(windows) {
            value.replace('\\', "/")
         } else {
            value
         };
         Some((name, value))
      })
      .collect()
}

/// What is wrong with the program that a part of a toolchain is.
enum Problem {
   /// There is none.
   None,
   /// It is too old; its version, when it told one.
   Old(String),
}

/// What is wrong with a part's program on a path; nothing when one of its programs will do.
fn program_problem(part: &Json, path: Option<&str>) -> Option<Problem> {
   // The user's own choice (CXX) may have arguments after the program.
   let given = named_variable(part, "env");
   let given = given
      .as_deref()
      .and_then(|command| command.split_whitespace().next());
   let programs: Vec<PathBuf> = given
      .into_iter()
      .chain(words(part, "programs"))
      .filter_map(|name| which(name, path))
      .collect();

   if programs.is_empty() {
      return Some(Problem::None);
   }

   let oldest = part.text("min_version").and_then(version_in)?;
   let newest = programs.iter().filter_map(|program| version_of(program)).max();

   match newest {
      Some(version) if version >= oldest => None,
      Some((major, minor)) => Some(Problem::Old(format!("found {major}.{minor}"))),
      None => Some(Problem::Old("found unknown".to_string())),
   }
}

/// What this computer lacks to build for a target.
pub fn missing(target: &Target) -> Vec<String> {
   let Some(parts) = target
      .package
      .toolchain()
      .and_then(|needs| needs.list("requires"))
   else {
      return Vec::new();
   };
   let places = Places::of(target.package);
   let path = longer_path(target.package, &places);
   let is_here = |part: &&Json| !part.has("hosts") || words(part, "hosts").any(|system| system == SYSTEM);

   parts
      .iter()
      .filter(is_here)
      .filter_map(|part| {
         let problem = program_problem(part, path.as_deref())?;

         if words(part, "files").any(|file| places.file(file).is_some()) {
            return None;
         }

         let name = part.text("name").unwrap_or_default();
         let version = part
            .text("min_version")
            .map(|oldest| format!(" {oldest} or newer"))
            .unwrap_or_default();
         let why = match problem {
            Problem::Old(found) => found,
            // The hint may name places, so that the user reads where this computer was searched.
            Problem::None => places.shown(part.text("hint").unwrap_or_default()),
         };
         let why = if why.is_empty() { why } else { format!(" ({why})") };
         Some(format!("{name}{version}{why}"))
      })
      .collect()
}

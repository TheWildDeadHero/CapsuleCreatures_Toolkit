//! Checks manifests against a game's C++ sources and against what its banks use, and reads usage records and the
//! sizes of a build.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::manifest::{Command, CommandKind, MAIN_TABLE, Manifest, table_key};
use super::steps::ANIMATION_PLAYER;
use crate::animation::bank_format::GENERIC_COMMANDS;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, plain, repr, repr_text};
use crate::python_text::{is_space, lines, words};
use crate::refuse;

/// The schema of a usage record.
const USAGE_SCHEMA: &str = "capsule.vm-usage/1";

/// The schema of the script compiler's usage record.
const SCRIPT_USAGE_SCHEMA: &str = "capsule.usage/1";

/// What the script compiler's record counts for which table.
const SCRIPT_USAGE_TABLES: [(&str, &str); 2] = [("script.op", "script"), ("script.native", "script:native")];

/// Starts the name of a script native's number in C++.
const NATIVE_PREFIX: &str = "NATIVE_";

/// How a listing shows a namespace without a name.
const NAMELESS_SPACE: &str = "(anonymous namespace)";

/// How often each command of each table is used.
pub type Usage = IndexMap<String, IndexMap<String, i64>>;

/// What the checks found.
#[derive(Default)]
pub struct Findings {
   /// What is wrong.
   pub errors: Vec<String>,
   /// What could be better.
   pub warnings: Vec<String>,
}

fn read_text(path: &Path) -> Outcome<String> {
   let bytes = std::fs::read(path).map_err(|e| StudioError::new(format!("{}: {e}", path.display())))?;
   Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Adds usage records together.
pub fn read_usage(paths: &[PathBuf]) -> Outcome<Usage> {
   let mut usage = Usage::new();
   let mut count = |table: String, counts: Option<&Json>| -> Outcome<()> {
      if counts.is_some_and(|counts| counts.as_object().is_none()) {
         refuse!("{table}: the counts of a usage record must be an object");
      }

      let used = usage.entry(table).or_default();

      for (name, times) in counts.and_then(Json::as_object).into_iter().flatten() {
         let Some(times) = times.as_integer().or(times.as_bool().map(i64::from)) else {
            refuse!("{name}: {} is not a count", repr(times));
         };
         *used.entry(name.clone()).or_default() += times;
      }

      Ok(())
   };

   for path in paths {
      let record = json::load(path)?;

      match record.text("schema") {
         Some(SCRIPT_USAGE_SCHEMA) => {
            for (category, table) in SCRIPT_USAGE_TABLES {
               let used = record.get("used").and_then(|used| used.get(category));
               count(table.to_string(), used)?;
            }
         }
         Some(USAGE_SCHEMA) => {
            let Some(machine) = record.get("vm").map(plain) else {
               refuse!("'vm'");
            };
            let table = record.get("table").map_or(MAIN_TABLE.to_string(), plain);
            count(table_key(&machine, &table), record.get("ops"))?;
         }
         _ => refuse!(
            "{}: schema must be {USAGE_SCHEMA} or {SCRIPT_USAGE_SCHEMA}",
            path.file_name().unwrap_or_default().to_string_lossy()
         ),
      }
   }

   Ok(usage)
}

/// Code sizes of a build.
#[derive(Default)]
pub struct Sizes {
   /// By the function's own name.
   functions: HashMap<String, i64>,
   /// By the namespace ("" for functions outside of any), in the listing's order.
   spaces: IndexMap<String, i64>,
}

impl Sizes {
   /// Reads what `nm -S -C` prints for a build.
   pub fn read(path: &Path) -> Outcome<Self> {
      let mut sizes = Self::default();

      for line in lines(&read_text(path)?) {
         let [_, size, kind] = words(line).into_iter().take(3).collect::<Vec<_>>()[..] else {
            continue;
         };

         // The name is the rest of the line: it may have spaces.
         let name = (0..3).fold(line.trim_start_matches(is_space), |rest, _| {
            rest
               .trim_start_matches(|c| !is_space(c))
               .trim_start_matches(is_space)
         });

         if name.is_empty() || !["t", "w"].contains(&kind.to_lowercase().as_str()) {
            continue;
         }

         let Ok(bytes) = i64::from_str_radix(size, 16) else {
            refuse!("invalid literal for int() with base 16: {}", repr_text(size));
         };
         let before_operands = |name: &str| name.split('(').next().unwrap_or_default().to_string();
         let full = before_operands(&name.replace(NAMELESS_SPACE, ""));
         let own = full.rsplit("::").next().unwrap_or_default();
         let own = own.split('.').next().unwrap_or_default();
         *sizes.functions.entry(own.to_string()).or_default() += bytes;

         let full = before_operands(&name.replace(&format!("{NAMELESS_SPACE}::"), ""));
         let space = full.rsplit_once("::").map_or("", |(space, _)| space);
         *sizes.spaces.entry(space.to_string()).or_default() += bytes;
      }

      Ok(sizes)
   }

   /// Bytes of a function.
   pub fn of_function(&self, name: &str) -> Option<i64> {
      self.functions.get(name).copied()
   }

   /// Bytes of an owner's code: the namespaces the manifest names for it, with those inside them.
   pub fn of_owner(&self, manifest: &Manifest, owner: &str) -> Option<i64> {
      if self.spaces.is_empty() {
         return None;
      }

      let named = manifest.dispatch.get("owners")?.get(owner)?;
      let roots: Vec<&str> = match named {
         Json::Text(root) if !root.is_empty() => vec![root],
         Json::Array(roots) if !roots.is_empty() => roots.iter().filter_map(Json::as_text).collect(),
         _ => return None,
      };
      let is_inside = |space: &str| {
         roots.iter().any(|root| {
            space
               .strip_prefix(root)
               .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
         })
      };
      let parts = self.spaces.iter().filter(|(space, _)| is_inside(space));
      Some(parts.map(|(_, bytes)| bytes).sum())
   }
}

/// Checks manifests: natives that a proven alias could replace, natives without a function in the game's sources and
/// functions without a native, and commands that a bank uses but nothing declares.
pub fn check(manifests: &[Manifest], usage: &Usage) -> Outcome<Findings> {
   let mut found = Findings::default();

   for manifest in manifests {
      let file = manifest.file_name();

      for command in manifest.commands.values() {
         if command.kind == CommandKind::Native && command.parity == "proven" {
            found.warnings.push(format!(
               "{file}: native {} ({:#04x}) matches its proven alias candidate: make it an alias and remove the native",
               command.name, command.id
            ));
         }
      }
   }

   for manifest in manifests {
      let folder = manifest.path.parent().unwrap_or(Path::new(""));
      let sources = manifest.dispatch.entries("sources").iter();
      let sources: Vec<PathBuf> = sources
         .filter_map(Json::as_text)
         .map(|source| folder.join(source))
         .collect();

      if sources.is_empty() {
         continue;
      }

      found.errors.extend(if manifest.is_script_natives() {
         check_script_natives(manifest, &sources)?
      } else {
         check_functions(manifest, &sources)?
      });
   }

   for (table, counts) in usage {
      let own = manifests.iter().filter(|manifest| manifest.key == *table);
      let mut names: HashSet<&str> = own
         .flat_map(|manifest| manifest.commands.values())
         .map(|command| command.name.as_str())
         .collect();

      if table == ANIMATION_PLAYER {
         names.extend(GENERIC_COMMANDS.iter().map(|(name, _)| *name));
      }

      let mut unknown: Vec<&String> = counts
         .keys()
         .filter(|name| !names.contains(name.as_str()))
         .collect();
      unknown.sort_unstable();
      found.errors.extend(unknown.into_iter().map(|name| {
         format!(
            "usage: {table} op {} is emitted by a bank but not declared",
            repr_text(name)
         )
      }));
   }

   Ok(found)
}

fn by_number(manifest: &Manifest) -> Vec<&Command> {
   let mut commands: Vec<&Command> = manifest.commands.values().collect();
   commands.sort_by_key(|command| command.id);
   commands
}

/// Every native has a function in the sources, and every function named like one is declared.
fn check_functions(manifest: &Manifest, sources: &[PathBuf]) -> Outcome<Vec<String>> {
   let file = manifest.file_name();
   let prefix = manifest.dispatch.text("native_prefix").unwrap_or_default();
   let parameter = if manifest.machine == ANIMATION_PLAYER {
      "Player"
   } else {
      "Machine"
   };
   let mut defined: BTreeMap<String, String> = BTreeMap::new();

   for source in sources {
      let name = source.file_name().unwrap_or_default().to_string_lossy();

      for function in functions(&read_text(source)?, prefix, parameter) {
         defined.entry(function).or_insert_with(|| name.to_string());
      }
   }

   let commands = by_number(manifest);
   let natives = commands
      .iter()
      .filter(|command| command.kind == CommandKind::Native);
   let mut declared = manifest.inner_symbols.clone();
   let mut errors = Vec::new();

   for native in natives {
      if !defined.contains_key(&native.symbol) {
         errors.push(format!(
            "{file}: native {} ({:#04x}): {} is not defined in the sources",
            native.name, native.id, native.symbol
         ));
      }

      declared.insert(native.symbol.clone());
   }

   if !prefix.is_empty() {
      let helpers = manifest.dispatch.entries("helpers").iter();
      declared.extend(helpers.filter_map(Json::as_text).map(str::to_string));
      let extra = defined.iter().filter(|(name, _)| !declared.contains(*name));
      errors.extend(extra.map(|(name, source)| format!("{file}: {name} ({source}) has no manifest entry")));
   }

   Ok(errors)
}

/// A place in a C++ source, for the few patterns looked for.
#[derive(Clone, Copy)]
struct Cursor<'a>(&'a str);

impl<'a> Cursor<'a> {
   fn spaces(self) -> Self {
      Self(self.0.trim_start_matches(is_space))
   }

   fn text(self, text: &str) -> Option<Self> {
      self.0.strip_prefix(text).map(Self)
   }

   /// A word followed by at least one space.
   fn word_and_space(self, word: &str) -> Option<Self> {
      let rest = self.text(word)?;
      let after = rest.spaces();
      (after.0.len() < rest.0.len()).then_some(after)
   }

   fn run(self, belongs: impl Fn(char) -> bool) -> (&'a str, Self) {
      let end = self.0.find(|c| !belongs(c)).unwrap_or(self.0.len());
      (&self.0[..end], Self(&self.0[end..]))
   }
}

fn is_word_part(c: char) -> bool {
   c.is_alphanumeric() || c == '_'
}

/// The functions a source defines that take a machine first, as commands do, and whose names start with a prefix.
fn functions(source: &str, prefix: &str, parameter: &str) -> Vec<String> {
   let starts = std::iter::once(0).chain(source.match_indices('\n').map(|(at, _)| at + 1));
   let mut found = Vec::new();

   for start in starts {
      let line = &source[start..];

      if line.starts_with('\n') {
         continue;
      }

      if let Some(name) = function_at(Cursor(line), prefix, parameter) {
         found.push(name.to_string());
      }
   }

   found
}

fn function_at<'a>(line: Cursor<'a>, prefix: &str, parameter: &str) -> Option<&'a str> {
   let at = line.spaces();
   let at = at.word_and_space("static").unwrap_or(at);
   let (name, at) = at.word_and_space("void")?.run(is_word_part);
   let at = at.spaces().text("(")?.spaces();

   if !name.starts_with(prefix) {
      return None;
   }

   let attribute = || {
      let (word, rest) = at.text("[[")?.run(is_word_part);
      rest.text("]]").filter(|_| !word.is_empty()).map(Cursor::spaces)
   };
   let (kind, rest) = attribute().unwrap_or(at).run(|c| is_word_part(c) || c == ':');
   let space = kind.strip_suffix(parameter)?;
   let (rest_of_line, _) = rest.spaces().text("&")?.run(|c| c != '\n');
   let is_definition = !rest_of_line.contains(';');
   (is_definition && (space.is_empty() || space.ends_with("::"))).then_some(name)
}

/// An implemented script native is named in the game's sources, by its number or as a text, and one that is named is
/// marked implemented.
fn check_script_natives(manifest: &Manifest, sources: &[PathBuf]) -> Outcome<Vec<String>> {
   let mut named = HashSet::new();

   for source in sources {
      named_natives(&read_text(source)?, &mut named);
   }

   let file = manifest.file_name();
   let mut errors = Vec::new();

   for native in by_number(manifest) {
      let symbol = if native.symbol.is_empty() {
         &native.name
      } else {
         &native.symbol
      };
      let number = format!("{NATIVE_PREFIX}{}", symbol.to_uppercase());
      let is_named = named.contains(&number) || named.contains(symbol);
      let at = format!("{file}: native {} ({})", native.name, native.id);

      if native.is_implemented && !is_named {
         errors.push(format!("{at} is marked implemented, but no source refers to it"));
      } else if is_named && !native.is_implemented {
         errors.push(format!(
            "{at} is referenced in the sources, but marked not implemented"
         ));
      }
   }

   Ok(errors)
}

fn named_natives(source: &str, named: &mut HashSet<String>) {
   let numbers = source
      .split(|c| !is_word_part(c))
      .filter(|word| word.len() > NATIVE_PREFIX.len() && word.starts_with(NATIVE_PREFIX));
   named.extend(numbers.map(str::to_string));
   let mut rest = source;

   while let Some(at) = rest.find('"') {
      let (word, after) = Cursor(&rest[at + 1..]).run(is_word_part);
      rest = after.0;

      if let Some(closed) = after.text("\"").filter(|_| !word.is_empty()) {
         named.insert(word.to_string());
         rest = closed.0;
      }
   }
}

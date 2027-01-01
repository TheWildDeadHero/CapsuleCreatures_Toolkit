//! What a game's build uses: the report its compilers wrote (capsule.usage-report/1), and the bytes each engine
//! module links, from a linker's map or a symbol listing.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::symbols::{hex, module_of, sized_symbols};
use crate::compilers::manifest_paths::joined;
use crate::engine;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json};
use crate::python_text::lines;
use crate::refuse;

/// The reports' folder in a build folder.
pub const USAGE_FOLDER: &str = "usage";

/// A report's ending.
pub const REPORT_ENDING: &str = "json";

const REPORT_SCHEMA: &str = "capsule.usage-report/1";

const LINK_SCHEMA: &str = "capsule.usage-linkmap/1";

/// The engine's sources: each folder in it is a module.
const SOURCES: &str = "src";

/// Endings of source files.
const SOURCE_ENDINGS: [&str; 3] = ["cpp", "c", "s"];

/// Endings of object files, the longest first.
const OBJECT_ENDINGS: [&str; 8] = [
   ".cpp.obj", ".cpp.o", ".c.obj", ".c.o", ".s.obj", ".s.o", ".obj", ".o",
];

/// The owner of what a game's own objects hold.
const GAME: &str = "game";

/// The owner of what libraries outside the engine hold.
const TOOLCHAIN: &str = "toolchain";

/// The owner of a listed symbol outside the engine's namespace.
const OTHER: &str = "other";

/// What the engine's libraries' file names begin with.
const ENGINE_LIBRARY: &str = "libcapsule_";

/// The line of a linker's map after which the placed sections come.
const MAP_START: &str = "Linker script and memory map";

/// Sections whose bytes count, without the dot.
const COUNTED_SECTIONS: [&str; 8] = ["text", "rodata", "data", "bss", "iwram", "ewram", "sbss", "sdata"];

/// The most items a comparison lists per module.
const LISTED_ITEMS: usize = 20;

/// The items the text names per module.
const NAMED_ITEMS: usize = 5;

/// Bytes linked for a module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Linked {
   /// All of them.
   pub bytes: u64,
   /// The ones of each symbol or input.
   pub items: IndexMap<String, u64>,
}

/// Bytes linked, by module.
pub type LinkedModules = BTreeMap<String, Linked>;

/// Reads a merged report.
pub fn read_report(path: &Path) -> Outcome<Json> {
   let report =
      json::load_any(path).map_err(|problem| StudioError::new(format!("{}: {problem}", path.display())))?;

   if report.text("schema") != Some(REPORT_SCHEMA) {
      refuse!("{}: schema must be {REPORT_SCHEMA}", path.display());
   }

   Ok(report)
}

/// The text of a file whatever its encoding.
pub fn read_any_text(path: &Path) -> Outcome<String> {
   let bytes = fs::read(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
   Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The modules of a report: the name and its entry.
pub fn modules(report: &Json) -> impl Iterator<Item = (&String, &Json)> {
   report
      .get("modules")
      .and_then(Json::as_object)
      .into_iter()
      .flatten()
}

/// Whether something in the report uses a module.
pub fn is_used(module: &Json) -> bool {
   module.get("used").is_some_and(Json::is_true)
}

/// How often a report's category uses something.
pub fn uses(report: &Json, category: &str, name: &str) -> i64 {
   let used = report.get("used").and_then(|used| used.get(category));
   used.and_then(|names| names.integer(name)).unwrap_or(0)
}

/// A report as text: the modules, then each category with its names.
pub fn summary(report: &Json) -> String {
   let named = |key: &str, other: &str| report.get(key).map_or_else(|| other.to_string(), json::plain);
   let platform = Some(named("platform", "")).filter(|platform| !platform.is_empty());
   let mut text = vec![format!(
      "Usage of {} ({}): {} records",
      named("game", "?"),
      platform.as_deref().unwrap_or("any platform"),
      report.entries("records").len()
   )];
   let mut tell = |title: &str, wanted: bool| {
      let names: Vec<&str> = modules(report)
         .filter(|(_, module)| is_used(module) == wanted)
         .map(|(name, _)| name.as_str())
         .collect();
      let names = if names.is_empty() {
         "none".to_string()
      } else {
         names.join(", ")
      };
      text.push(format!("{title}: {names}"));
   };
   tell("Engine modules used", true);
   tell("Engine modules nothing uses", false);

   for (key, title) in [("libraries", "Libraries"), ("hal", "HAL sources")] {
      let names: Vec<String> = report.entries(key).iter().map(json::plain).collect();

      if !names.is_empty() {
         text.push(format!("{title}: {}", names.join(", ")));
      }
   }

   for (category, names) in report.get("used").and_then(Json::as_object).into_iter().flatten() {
      let names: Vec<_> = names.as_object().into_iter().flatten().collect();
      let total: i64 = names.iter().filter_map(|(_, count)| count.as_integer()).sum();
      let shown: Vec<String> = names
         .iter()
         .map(|(name, count)| format!("{name} {}", json::plain(count)))
         .collect();
      text.push(format!("{category}: {} used, {total} uses", names.len()));
      text.push(format!("   {}", shown.join(", ")));
   }

   text.join("\n") + "\n"
}

// -- the engine's modules ---------------------------------------------------------------------------------------------

/// The engine's modules and which of them hold a source file of each name.
struct Engine {
   modules: Vec<String>,
   owners: HashMap<String, Vec<String>>,
}

impl Engine {
   fn read() -> Outcome<Self> {
      let sources = engine::root()?.join(SOURCES);
      let mut read = Self {
         modules: Vec::new(),
         owners: HashMap::new(),
      };

      for entry in fs::read_dir(&sources).into_iter().flatten().flatten() {
         let path = entry.path();

         if path.is_dir() {
            read
               .modules
               .push(entry.file_name().to_string_lossy().into_owned());
         }
      }

      read.modules.sort();

      for module in read.modules.clone() {
         read.index(&sources.join(&module), &module);
      }

      Ok(read)
   }

   /// Notes a folder's source files, with and without their endings.
   fn index(&mut self, folder: &Path, module: &str) {
      for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
         let path = entry.path();

         if path.is_dir() {
            self.index(&path, module);
            continue;
         }

         let ending = path.extension().unwrap_or_default();

         if !SOURCE_ENDINGS.iter().any(|known| ending == *known) {
            continue;
         }

         for name in [path.file_name(), path.file_stem()].into_iter().flatten() {
            let owners = self
               .owners
               .entry(name.to_string_lossy().into_owned())
               .or_default();

            if !owners.iter().any(|owner| owner == module) {
               owners.push(module.to_string());
            }
         }
      }
   }

   /// Whose a linked input is: the modules that have its source, the game's, or a library's.
   fn owner_of_input(&self, label: &str) -> String {
      if let Some((archive, member)) = archive_member(label) {
         if !archive.starts_with(ENGINE_LIBRARY) {
            return TOOLCHAIN.to_string();
         }

         let source = source_name(member);
         let stem = Path::new(source)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
         let owners = self.owners.get(source).or_else(|| self.owners.get(stem.as_ref()));
         return owners.map_or_else(
            || GAME.to_string(),
            |owners| {
               let mut owners = owners.clone();
               owners.sort();
               owners.join("|")
            },
         );
      }

      // An engine source may be compiled into the game.
      let parts: Vec<&str> = label.split('/').filter(|part| !part.is_empty()).collect();
      let module = parts
         .windows(2)
         .find(|pair| pair[0] == SOURCES && self.modules.iter().any(|module| module == pair[1]));
      module.map_or(GAME, |pair| pair[1]).to_string()
   }
}

/// An archive's file name and the member of it that a label names.
fn archive_member(label: &str) -> Option<(&str, &str)> {
   let (archive, member) = label.strip_suffix(')')?.rsplit_once('(')?;
   (!member.is_empty() && !member.contains(')')).then_some((archive, member))
}

/// The source file's name in an object file's.
fn source_name(object: &str) -> &str {
   let Some(ending) = OBJECT_ENDINGS.iter().find(|ending| object.ends_with(**ending)) else {
      return object;
   };
   let own = ending.len() - ending.rfind('.').unwrap_or(0);
   &object[..object.len() - own]
}

// -- a linker's map ---------------------------------------------------------------------------------------------------

/// An input section a linker placed.
struct Span {
   section: String,
   address: u64,
   size: u64,
   label: String,
   symbols: Vec<(u64, String)>,
}

/// An input file as the comparison names it.
fn input_label(file: &str) -> String {
   let text = file.trim().replace('\\', "/");

   match archive_member(&text) {
      Some((archive, member)) => {
         let name = archive
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(archive);
         format!("{name}({member})")
      }
      None => text,
   }
}

fn is_counted(section: &str) -> bool {
   let word: String = section
      .chars()
      .skip(1)
      .take_while(|c| c.is_alphanumeric() || *c == '_')
      .collect();
   COUNTED_SECTIONS.contains(&word.as_str())
}

/// A line that places an input: its section (which may be on the line before), address, size and file.
fn placed(line: &str) -> Option<(Option<&str>, u64, u64, &str)> {
   let rest = line.strip_prefix(' ')?;
   let (section, rest) = if rest.starts_with('.') {
      let end = rest.find(char::is_whitespace)?;
      (
         Some(&rest[..end]).filter(|section| section.len() > 1),
         &rest[end..],
      )
   } else {
      (None, rest)
   };
   let mut rest = rest;
   let mut number = || {
      let digits = rest.trim_start();

      if digits.len() == rest.len() {
         return None;
      }

      let digits = digits.strip_prefix("0x")?;
      let end = digits.find(char::is_whitespace)?;
      rest = &digits[end..];
      hex(&digits[..end])
   };
   let (address, size) = (number()?, number()?);
   let file = rest.trim();
   (!file.is_empty()).then_some((section, address, size, file))
}

/// A line that names a symbol: its address and name.
fn placed_symbol(line: &str) -> Option<(u64, &str)> {
   let rest = line.trim_start();

   if line.len() - rest.len() < 2 {
      return None;
   }

   let digits = rest.strip_prefix("0x")?;
   let end = digits.find(char::is_whitespace)?;
   let name = digits[end..].trim();
   let is_name = !name.is_empty() && !name.starts_with('0') && !name.contains('=');
   is_name.then_some((hex(&digits[..end])?, name))
}

fn spans(map: &str) -> Vec<Span> {
   let mut spans: Vec<Span> = Vec::new();
   let mut pending = "";
   let mut is_inside = false;

   let all = lines(map);
   let after_start = all.iter().skip_while(|line| !line.starts_with(MAP_START)).skip(1);

   for line in after_start {
      let alone = line.strip_prefix(' ').map(str::trim_end);

      if let Some(section) =
         alone.filter(|word| word.len() > 1 && word.starts_with('.') && !word.contains(char::is_whitespace))
      {
         pending = section;
         continue;
      }

      let before = std::mem::take(&mut pending);

      if let Some((section, address, size, file)) = placed(line) {
         let section = section.unwrap_or(before);
         is_inside = is_counted(section)
            && size > 0
            && !file.starts_with('*')
            && !file.starts_with("0x")
            && !file.contains('=');

         if is_inside {
            spans.push(Span {
               section: section.to_string(),
               address,
               size,
               label: input_label(file),
               symbols: Vec::new(),
            });
         }

         continue;
      }

      if let (Some((address, name)), true, Some(span)) = (placed_symbol(line), is_inside, spans.last_mut())
         && (span.address..span.address.saturating_add(span.size)).contains(&address)
      {
         span.symbols.push((address, name.to_string()));
      }
   }

   spans
}

fn count(modules: &mut LinkedModules, module: String, item: String, bytes: u64) {
   let linked = modules.entry(module).or_default();
   linked.bytes += bytes;
   *linked.items.entry(item).or_default() += bytes;
}

/// Counts a map's bytes: each symbol's up to the next one, for the module of its name, else its section's or its
/// file's.
fn linked_in_map(map: &str, engine: &Engine) -> LinkedModules {
   let mut modules = LinkedModules::new();

   for mut span in spans(map) {
      let owner =
         module_of(&span.section, &engine.modules).unwrap_or_else(|| engine.owner_of_input(&span.label));
      let end = span.address + span.size;
      span.symbols.sort();
      let first = span.symbols.first().map_or(end, |(address, _)| *address);

      if first > span.address {
         let item = format!("{} {}", span.label, span.section);
         count(&mut modules, owner.clone(), item, first - span.address);
      }

      let ends = span
         .symbols
         .iter()
         .skip(1)
         .map(|(address, _)| *address)
         .chain([end]);

      for ((address, name), end) in span.symbols.iter().zip(ends) {
         if end > *address {
            let module = module_of(name, &engine.modules).unwrap_or_else(|| owner.clone());
            count(&mut modules, module, name.clone(), end - address);
         }
      }
   }

   modules
}

fn linked_in_listing(listing: &str, engine: &Engine) -> LinkedModules {
   let mut modules = LinkedModules::new();

   for (name, bytes) in sized_symbols(listing) {
      let module = module_of(&name, &engine.modules).unwrap_or_else(|| OTHER.to_string());
      count(&mut modules, module, name, bytes);
   }

   modules
}

/// Bytes each engine module links, from a linker's map or a symbol listing (`nm -S --defined-only`).
pub fn linked(text: &str) -> Outcome<LinkedModules> {
   let engine = Engine::read()?;
   Ok(if text.contains(MAP_START) {
      linked_in_map(text, &engine)
   } else {
      linked_in_listing(text, &engine)
   })
}

/// A report against what the link kept (capsule.usage-linkmap/1): per module its bytes, whether the report uses it and
/// its largest items; and the modules that link code nothing uses, the largest first.
pub fn compare(report: &Json, linked: &LinkedModules) -> Json {
   let is_used = |name: &str| {
      let own = [GAME, TOOLCHAIN, OTHER].contains(&name);
      own || modules(report).any(|(module, entry)| module == name && is_used(entry))
   };
   let number = |bytes: u64| Json::from(i64::try_from(bytes).unwrap_or(i64::MAX));
   let mut unused: Vec<(&String, u64)> = linked
      .iter()
      .filter(|(name, _)| !is_used(name))
      .map(|(name, module)| (name, module.bytes))
      .collect();
   unused.sort_by_key(|(name, bytes)| (Reverse(*bytes), name.as_str()));
   let shown = linked.iter().map(|(name, module)| {
      let mut items: Vec<(&String, &u64)> = module.items.iter().collect();
      items.sort_by_key(|(name, bytes)| (Reverse(**bytes), name.as_str()));
      let items = items
         .into_iter()
         .take(LISTED_ITEMS)
         .map(|(name, bytes)| (name.clone(), number(*bytes)));
      let module = Json::object([
         ("bytes", number(module.bytes)),
         ("used", is_used(name).into()),
         ("items", Json::Object(items.collect())),
      ]);
      (name.clone(), module)
   });
   Json::object([
      ("schema", LINK_SCHEMA.into()),
      ("game", report.get("game").cloned().unwrap_or_else(|| "".into())),
      (
         "linked_bytes",
         number(linked.values().map(|module| module.bytes).sum()),
      ),
      (
         "unused_linked_bytes",
         number(unused.iter().map(|(_, bytes)| bytes).sum()),
      ),
      (
         "unused_linked",
         Json::array(unused.iter().map(|(name, _)| name.as_str())),
      ),
      ("modules", Json::Object(shown.collect())),
   ])
}

/// A comparison as text.
pub fn comparison_text(comparison: &Json) -> String {
   let shown = |key: &str| comparison.get(key).map(json::plain).unwrap_or_default();
   let mut text = vec![format!(
      "Link map of {}: {} B linked, {} B in modules the usage report says nothing uses",
      shown("game"),
      shown("linked_bytes"),
      shown("unused_linked_bytes")
   )];

   for name in comparison
      .entries("unused_linked")
      .iter()
      .filter_map(Json::as_text)
   {
      let Some(module) = comparison.get("modules").and_then(|modules| modules.get(name)) else {
         continue;
      };
      let items = module
         .get("items")
         .and_then(Json::as_object)
         .into_iter()
         .flatten();
      let largest: Vec<&str> = items.take(NAMED_ITEMS).map(|(name, _)| name.as_str()).collect();
      text.push(format!(
         "   {name}: {} B (largest: {})",
         module.integer("bytes").unwrap_or(0),
         largest.join(", ")
      ));
   }

   text.join("\n") + "\n"
}

/// The report a file or a game's name stands for; the name's is in a build folder.
pub fn report_path(game: &str, build: &Path) -> Outcome<PathBuf> {
   let given = Path::new(game);
   let is_file = given.extension().is_some_and(|ending| ending == REPORT_ENDING) || given.is_file();
   let path = if is_file {
      given.to_path_buf()
   } else {
      joined(build, USAGE_FOLDER).join(format!("{game}.{REPORT_ENDING}"))
   };

   if !path.is_file() {
      refuse!(
         "no usage report at {} (build the game first: its target capsule_<game>_usage)",
         path.display()
      );
   }

   Ok(path)
}

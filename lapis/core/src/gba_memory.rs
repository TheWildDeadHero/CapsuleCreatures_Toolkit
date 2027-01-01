//! What a GBA build has to do with memory: the settings a build folder keeps of the checks, and how much of the two
//! memories each program uses, read from the program itself or from a build's output.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::engine;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::repr_text;
use crate::python_text::{BY_PREFIX, lines, stripped, whole_number};
use crate::refuse;

/// The file a build folder keeps its settings in.
const CACHE_FILE: &str = "CMakeCache.txt";

/// The folder of a game its builds are in.
const GAME_BUILDS: &str = "build";

/// The setting that lets a link fail when memory runs out.
pub const CHECKS: &str = "CAPSULE_GBA_MEMORY_CHECKS";

/// The setting of the bytes kept for the stack.
pub const RESERVE: &str = "CAPSULE_GBA_STACK_RESERVE";

/// The setting of the bytes screens borrow their buffers from.
pub const ARENA: &str = "CAPSULE_SCREEN_ARENA_BYTES";

/// The settings that may be changed, with their kinds.
const CACHE_TYPES: [(&str, &str); 3] = [(CHECKS, "BOOL"), (RESERVE, "STRING"), (ARENA, "STRING")];

/// A setting only GBA builds have.
const GBA_SETTING: &str = "CAPSULE_GBAFIX";

/// The setting that names the program that lists symbols.
const SYMBOL_LISTER: &str = "CMAKE_NM";

/// The setting that names the compiler's settings.
const TOOLCHAIN: &str = "CMAKE_TOOLCHAIN_FILE";

/// Symbol listers looked for when the build names none.
const SYMBOL_LISTERS: [&str; 2] = ["arm-none-eabi-nm", "nm"];

/// Bytes kept for the stack when the engine does not say.
const DEFAULT_RESERVE: i64 = 2048;

/// The most bytes that can be kept for the stack: the whole memory.
pub const MAX_RESERVE: i64 = 32768;

/// The fewest bytes of the screen arena.
const MIN_ARENA: i64 = 1024;

/// The most bytes of the screen arena.
const MAX_ARENA: i64 = 192 * 1024;

/// What the screen arena's bytes are a multiple of.
const ARENA_ALIGN: i64 = 4;

/// What the arena's setting is called in a game's project.
const ARENA_KEY: &str = "screen_arena_bytes";

/// The words that switch a setting on.
const TRUE_WORDS: [&str; 5] = ["1", "ON", "YES", "TRUE", "Y"];

/// The symbols that tell how much memory a program uses: the end of its large memory, the end of its small one, and
/// the top of the stack.
const SYMBOLS: [&str; 3] = ["__sbss_end__", "__iheap_start", "__sp_usr"];

/// The engine's script that knows where the memories are.
const REPORT_SCRIPT: &str = "cmake/gba_memory_report.cmake";

/// What a program for the GBA begins with.
const PROGRAM_MARK: &[u8] = b"\x7fELF";

/// Where a program's file names its processor.
const MACHINE_OFFSET: usize = 18;

/// The GBA's processor.
const MACHINE_ARM: u16 = 40;

/// How a program's file is named.
const PROGRAM_SUFFIX: &str = ".elf";

/// Folders below a build folder that are looked in.
const PROGRAM_DEPTH: usize = 3;

/// How long the symbol lister may take.
const LISTER_TIMEOUT: Duration = Duration::from_secs(30);

/// Parts of a share.
const PERCENT: i64 = 100;

/// Base of a symbol's address.
const HEX: u32 = 16;

/// How much memory a program uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryReport {
   /// The program.
   pub name: String,
   /// Bytes of the large memory it uses.
   pub ewram_used: i64,
   /// Bytes of the large memory.
   pub ewram_bytes: i64,
   /// Bytes of the small memory its code and data use.
   pub iwram_used: i64,
   /// Bytes of the small memory.
   pub iwram_bytes: i64,
   /// Bytes left for the stack.
   pub stack: i64,
   /// Bytes that must be left for it.
   pub reserve: i64,
}

impl MemoryReport {
   /// Bytes of the large memory left.
   pub fn ewram_free(&self) -> i64 {
      self.ewram_bytes - self.ewram_used
   }

   /// Whether the program fits.
   pub fn fits(&self) -> bool {
      self.ewram_free() >= 0 && self.stack >= self.reserve
   }

   /// What does not fit, and what helps.
   pub fn problems(&self) -> Vec<String> {
      let mut problems = Vec::new();

      if self.ewram_free() < 0 {
         problems.push(format!(
            "EWRAM is {} B over its {} B: move screen state into the screen arena (capsule/screen/arena.h)",
            -self.ewram_free(),
            self.ewram_bytes
         ));
      }

      if self.stack < self.reserve {
         problems.push(format!(
            "IWRAM leaves {} B of stack, less than the {} B reserve: move statics to CAPSULE_EWRAM_BSS",
            self.stack, self.reserve
         ));
      }

      problems
   }

   /// The report as the build prints it.
   pub fn line(&self) -> String {
      let verdict = if self.fits() { "" } else { " - DOES NOT FIT" };
      format!(
         "GBA memory ({}): EWRAM {} of {} B ({} B free); IWRAM code + data {} of {} B, stack {} B (reserve {} \
          B){verdict}",
         self.name,
         self.ewram_used,
         self.ewram_bytes,
         self.ewram_free(),
         self.iwram_used,
         self.iwram_bytes,
         self.stack,
         self.reserve
      )
   }

   /// What part of the large memory it uses is the screen arena.
   pub fn arena_share(&self, arena: i64) -> Outcome<String> {
      let used = self.ewram_used;

      if arena > used {
         return Ok(format!(
            "the screen arena ({arena} B) is more than the {used} B of EWRAM it uses: this program links no arena (it \
             opens no screens) or a smaller one"
         ));
      }

      let share = i128::from(arena) * i128::from(PERCENT);
      match share.checked_div_euclid(i128::from(used)) {
         Some(share) => Ok(format!(
            "the screen arena ({arena} B) is {share}% of the {used} B of EWRAM it uses"
         )),
         None => refuse!("integer division or modulo by zero"),
      }
   }
}

/// A line of a build folder's settings: a name, a kind and a value.
fn setting(line: &str) -> Option<(&str, &str, &str)> {
   let (name, rest) = line.split_once(':')?;
   let (kind, value) = rest.split_once('=')?;
   let begins_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
   let is_name = name
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || ['_', '.', '-'].contains(&c));
   let is_kind = !kind.is_empty() && kind.bytes().all(|c| c.is_ascii_uppercase());
   (begins_well && is_name && is_kind).then_some((name, kind, value))
}

/// The settings file of a build folder.
fn cache_path(build: &Path) -> Outcome<PathBuf> {
   let path = build.join(CACHE_FILE);

   if !path.is_file() {
      refuse!(
         "{}: no {CACHE_FILE} (configure the build folder with CMake first)",
         build.display()
      );
   }

   Ok(path)
}

fn read_text(path: &Path) -> Outcome<String> {
   let bytes = fs::read(path).map_err(|problem| StudioError::new(system_message(&problem, path)))?;
   Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Every setting of a build folder.
struct Cache(String);

impl Cache {
   fn read(build: &Path) -> Outcome<Self> {
      Ok(Self(read_text(&cache_path(build)?)?))
   }

   /// A setting's value; the last line of a name counts.
   fn get(&self, name: &str) -> Option<&str> {
      let settings = lines(&self.0).into_iter().filter_map(setting);
      settings
         .filter(|(own, _, _)| *own == name)
         .map(|(_, _, value)| value)
         .next_back()
   }

   fn is_gba(&self) -> bool {
      let toolchain = self.get(TOOLCHAIN).unwrap_or_default().to_lowercase();
      let name = Path::new(&toolchain).file_name().unwrap_or_default();
      self.get(GBA_SETTING).is_some()
         || name.to_string_lossy().contains("gba")
         || toolchain.contains("devkitarm")
   }
}

/// The bytes the engine keeps for the stack.
fn engine_reserve() -> i64 {
   let text = engine::root().and_then(|root| read_text(&root.join("CMakeLists.txt")));
   let text = text.unwrap_or_default();
   let start = format!("set({RESERVE}");
   let values = text.match_indices(&start).filter_map(|(at, _)| {
      let rest = &text[at + start.len()..];
      let value = rest.trim_start();
      let end = value.find(|c: char| !c.is_ascii_digit()).unwrap_or(value.len());
      (value.len() < rest.len())
         .then(|| value[..end].parse().ok())
         .flatten()
   });
   values.into_iter().next().unwrap_or(DEFAULT_RESERVE)
}

/// What a build folder says of memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemorySettings {
   /// Whether a link fails when memory runs out.
   pub checks: bool,
   /// Bytes kept for the stack.
   pub reserve: i64,
   /// Bytes of the screen arena that win over each game's own.
   pub arena: Option<i64>,
   /// Whether the folder builds for the GBA.
   pub is_gba: bool,
}

/// A whole number of any base that fits.
fn number(text: &str) -> Option<i64> {
   whole_number(text, BY_PREFIX).map(|number| i64::try_from(number).unwrap_or(i64::MAX))
}

/// Reads what a build folder says of memory.
pub fn settings(build: &Path) -> Outcome<MemorySettings> {
   let cache = Cache::read(build)?;
   let checks = cache.get(CHECKS).unwrap_or("ON").to_uppercase();
   Ok(MemorySettings {
      checks: TRUE_WORDS.contains(&checks.as_str()),
      reserve: cache.get(RESERVE).and_then(number).unwrap_or_else(engine_reserve),
      arena: cache.get(ARENA).and_then(number),
      is_gba: cache.is_gba(),
   })
}

/// Checks the bytes of a screen arena.
fn check_arena(value: &str) -> Outcome<()> {
   let text = stripped(value);
   let is_hex = text
      .get(..2)
      .is_some_and(|start| start.eq_ignore_ascii_case("0x"));
   let base = if is_hex { HEX } else { 10 };
   let Some(bytes) = whole_number(text, base) else {
      refuse!("{ARENA_KEY}: {} is not a number", repr_text(value));
   };

   if !(i128::from(MIN_ARENA)..=i128::from(MAX_ARENA)).contains(&bytes) {
      refuse!("{ARENA_KEY}: {bytes} is outside {MIN_ARENA}..{MAX_ARENA}");
   }

   if bytes % i128::from(ARENA_ALIGN) != 0 {
      refuse!("{ARENA_KEY}: {bytes} is not a multiple of {ARENA_ALIGN}");
   }

   Ok(())
}

/// Changes a setting of a build folder; the next build reads it.
pub fn set(build: &Path, name: &str, value: &str) -> Outcome<()> {
   let Some((_, kind)) = CACHE_TYPES.iter().find(|(own, _)| *own == name) else {
      let names = CACHE_TYPES.map(|(name, _)| name);
      refuse!("{name}: only {} are set here", names.join(", "));
   };

   if name == CHECKS && !["ON", "OFF"].contains(&value.to_uppercase().as_str()) {
      refuse!("{CHECKS} is ON or OFF");
   }

   if name == RESERVE {
      let Some(bytes) = number(value) else {
         refuse!("{RESERVE}: a number of bytes, got {}", repr_text(value));
      };

      if !(0..=MAX_RESERVE).contains(&bytes) {
         refuse!("{RESERVE}: 0-{MAX_RESERVE} bytes");
      }
   }

   if name == ARENA && !value.is_empty() {
      check_arena(value)?;
   }

   let path = cache_path(build)?;
   let text = read_text(&path)?;
   let mut lines: Vec<String> = lines(&text).into_iter().map(str::to_string).collect();
   let own = lines
      .iter_mut()
      .find(|line| setting(line).is_some_and(|(own, _, _)| own == name));

   match own {
      Some(line) => {
         let kind = setting(line).map_or(*kind, |(_, kind, _)| kind);
         *line = format!("{name}:{kind}={value}");
      }
      None => lines.push(format!("{name}:{kind}={value}")),
   }

   fs::write(&path, lines.join("\n") + "\n")
      .map_err(|problem| StudioError::new(system_message(&problem, &path)))
}

/// The build folders in and below a folder, those for the GBA first.
pub fn build_folders(start: &Path) -> Vec<PathBuf> {
   let is_build = |folder: &Path| folder.join(CACHE_FILE).is_file();
   let mut found = Vec::new();

   if is_build(start) {
      found.push(start.to_path_buf());
   }

   for folder in [start.to_path_buf(), start.join(GAME_BUILDS)] {
      let inside = fs::read_dir(folder).into_iter().flatten().flatten();
      let mut inside: Vec<PathBuf> = inside
         .map(|entry| entry.path())
         .filter(|path| path.is_dir() && is_build(path))
         .collect();
      inside.sort();
      found.extend(inside);
   }

   found.sort_by_cached_key(|folder| {
      let is_gba = Cache::read(folder).is_ok_and(|cache| cache.is_gba());
      (!is_gba, folder.file_name().map(ToOwned::to_owned))
   });
   found
}

/// Reads a line piece by piece.
struct Pieces<'a>(&'a str);

impl<'a> Pieces<'a> {
   /// Goes past a text that must be next.
   fn text(&mut self, text: &str) -> Option<()> {
      self.0 = self.0.strip_prefix(text)?;
      Some(())
   }

   /// Everything up to a character.
   fn until(&mut self, end: char) -> Option<&'a str> {
      let (before, _) = self.0.split_once(end)?;
      self.0 = &self.0[before.len()..];
      Some(before)
   }

   /// A whole number, which may be negative.
   fn number(&mut self) -> Option<i64> {
      let digits = self.0.strip_prefix('-').unwrap_or(self.0);
      let count = digits.bytes().take_while(u8::is_ascii_digit).count();
      let (number, rest) = self.0.split_at(self.0.len() - digits.len() + count);
      self.0 = rest;
      number.parse().ok()
   }
}

/// A report in a line of a build's output.
fn report_in(line: &str) -> Option<MemoryReport> {
   line.match_indices("GBA memory (").find_map(|(at, start)| {
      let mut pieces = Pieces(&line[at + start.len()..]);
      let name = pieces.until(')')?.to_string();
      pieces.text("): EWRAM ")?;
      let ewram_used = pieces.number()?;
      pieces.text(" of ")?;
      let ewram_bytes = pieces.number()?;
      pieces.text(" B (")?;
      pieces.number()?;
      pieces.text(" B free); IWRAM code + data ")?;
      let iwram_used = pieces.number()?;
      pieces.text(" of ")?;
      let iwram_bytes = pieces.number()?;
      pieces.text(" B, stack ")?;
      let stack = pieces.number()?;
      pieces.text(" B (reserve ")?;
      let reserve = pieces.number()?;
      pieces.text(" B)")?;
      Some(MemoryReport {
         name,
         ewram_used,
         ewram_bytes,
         iwram_used,
         iwram_bytes,
         stack,
         reserve,
      })
   })
}

/// A failed link in a line of a build's output.
fn failure_in(line: &str) -> Option<&str> {
   ["GBA memory: EWRAM ", "GBA memory: IWRAM "]
      .iter()
      .filter_map(|start| line.find(start))
      .min()
      .map(|at| {
         let failure = &line[at..];
         let end = failure.find('"').unwrap_or(failure.len());
         failure[..end].trim_end_matches(['.', ';', ' '])
      })
}

/// The reports and failed links in a build's output.
pub fn read_log(text: &str) -> (Vec<MemoryReport>, Vec<String>) {
   let (mut reports, mut failures) = (Vec::new(), Vec::new());

   for line in lines(text) {
      if let Some(report) = report_in(line) {
         reports.push(report);
      } else if let Some(failure) = failure_in(line)
         && !failures.iter().any(|known| known == failure)
      {
         failures.push(failure.to_string());
      }
   }

   (reports, failures)
}

/// Where the memories are and how large.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Regions {
   ewram_start: i64,
   ewram_bytes: i64,
   iwram_start: i64,
   iwram_bytes: i64,
}

impl Default for Regions {
   fn default() -> Self {
      Self {
         ewram_start: 0x0200_0000,
         ewram_bytes: 0x4_0000,
         iwram_start: 0x0300_0000,
         iwram_bytes: 0x8000,
      }
   }
}

impl Regions {
   /// The regions the engine's build measures with.
   fn of_engine() -> Self {
      let mut regions = Self::default();
      let text = engine::root().and_then(|root| read_text(&root.join(REPORT_SCRIPT)));

      for setting in text.unwrap_or_default().split("set(").skip(1) {
         let Some((words, _)) = setting.split_once(')') else {
            continue;
         };
         let mut words = words.split_whitespace();
         let place = match words.next() {
            Some("ewram_start") => &mut regions.ewram_start,
            Some("ewram_bytes") => &mut regions.ewram_bytes,
            Some("iwram_start") => &mut regions.iwram_start,
            Some("iwram_bytes") => &mut regions.iwram_bytes,
            _ => continue,
         };

         if let (Some(value), None) = (words.next().and_then(number), words.next()) {
            *place = value;
         }
      }

      regions
   }
}

/// The memory a program uses, from the list of its symbols.
pub fn report_from_symbols(symbols: &str, name: &str, reserve: i64) -> Outcome<MemoryReport> {
   let address = |symbol: &str| {
      let mut found = lines(symbols).into_iter().filter_map(|line| {
         let mut words = stripped(line).split(' ');
         let (address, kind, name) = (words.next()?, words.next()?, words.next()?);
         let is_kind = kind.len() == 1 && kind.bytes().all(|c| c.is_ascii_alphabetic());
         (is_kind && name == symbol && words.next().is_none())
            .then(|| i64::from_str_radix(address, HEX).ok())
            .flatten()
      });
      found.next_back()
   };
   let [Some(ewram_end), Some(iwram_end), Some(stack_top)] = SYMBOLS.map(address) else {
      let missing: Vec<&str> = SYMBOLS
         .into_iter()
         .filter(|symbol| address(symbol).is_none())
         .collect();
      refuse!(
         "{name} has no {} (not a GBA program linked by the engine)",
         missing.join(", ")
      );
   };
   let regions = Regions::of_engine();
   Ok(MemoryReport {
      name: name.to_string(),
      ewram_used: ewram_end - regions.ewram_start,
      ewram_bytes: regions.ewram_bytes,
      iwram_used: iwram_end - regions.iwram_start,
      iwram_bytes: regions.iwram_bytes,
      stack: stack_top - iwram_end,
      reserve,
   })
}

/// The program that lists symbols: the build's own, or one of this computer.
fn symbol_lister(build: &Path) -> Option<PathBuf> {
   let own = Cache::read(build).ok().and_then(|cache| {
      let lister = PathBuf::from(cache.get(SYMBOL_LISTER)?);
      lister.is_file().then_some(lister)
   });
   own.or_else(|| {
      let folders = std::env::var_os("PATH")?;
      let folders: Vec<PathBuf> = std::env::split_paths(&folders).collect();
      let places = SYMBOL_LISTERS.iter().flat_map(|name| {
         let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
         folders.iter().map(move |folder| folder.join(&file))
      });
      places.into_iter().find(|place| place.is_file())
   })
}

/// Reads how much memory a program uses.
fn report_from_program(program: &Path, reserve: i64, lister: Option<&Path>) -> Outcome<MemoryReport> {
   let Some(lister) = lister else {
      refuse!("no nm found (install devkitARM or binutils, or configure a GBA build folder)");
   };
   let child = Command::new(lister)
      .arg(program)
      .stdin(Stdio::null())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped())
      .spawn()
      .map_err(|problem| {
         StudioError::new(format!(
            "{}: {}",
            lister.display(),
            system_message(&problem, lister)
         ))
      })?;
   let (sender, receiver) = mpsc::channel();
   thread::spawn(move || sender.send(child.wait_with_output()));
   let Ok(Ok(listed)) = receiver.recv_timeout(LISTER_TIMEOUT) else {
      refuse!(
         "{}: Command '[{}, {}]' timed out after {} seconds",
         lister.display(),
         repr_text(&lister.display().to_string()),
         repr_text(&program.display().to_string()),
         LISTER_TIMEOUT.as_secs()
      );
   };

   if !listed.status.success() {
      let words = String::from_utf8_lossy(&listed.stderr);
      let words = stripped(&words);
      refuse!(
         "{} {}: {}",
         lister.display(),
         program.file_name().unwrap_or_default().to_string_lossy(),
         if words.is_empty() { "failed" } else { words }
      );
   }

   let name = program.file_stem().unwrap_or_default().to_string_lossy();
   report_from_symbols(&String::from_utf8_lossy(&listed.stdout), &name, reserve)
}

/// Whether a file is a program for the GBA's processor.
fn is_arm_program(path: &Path) -> bool {
   use std::io::Read;

   let mut head = [0; MACHINE_OFFSET + 2];
   let is_read = fs::File::open(path)
      .and_then(|mut file| file.read_exact(&mut head))
      .is_ok();
   is_read
      && head.starts_with(PROGRAM_MARK)
      && u16::from_le_bytes([head[MACHINE_OFFSET], head[MACHINE_OFFSET + 1]]) == MACHINE_ARM
}

/// The GBA programs of a build folder, the newest first.
pub fn programs(build: &Path) -> Vec<PathBuf> {
   fn look(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
      for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
         let path = entry.path();

         if path.is_dir() {
            if depth < PROGRAM_DEPTH {
               look(&path, depth + 1, found);
            }
         } else if entry.file_name().to_string_lossy().ends_with(PROGRAM_SUFFIX) && is_arm_program(&path) {
            found.push(path);
         }
      }
   }

   let mut found = Vec::new();
   look(build, 0, &mut found);
   found.sort();
   found.sort_by_key(|path| {
      let changed = fs::metadata(path).and_then(|data| data.modified());
      std::cmp::Reverse(changed.ok())
   });
   found
}

/// The memory each program of a build folder uses, and what is wrong with those that cannot be read.
pub fn folder_reports(build: &Path) -> Outcome<(Vec<MemoryReport>, Vec<String>)> {
   let settings = settings(build)?;
   let lister = symbol_lister(build);
   let (mut reports, mut problems) = (Vec::new(), Vec::new());

   for program in programs(build) {
      match report_from_program(&program, settings.reserve, lister.as_deref()) {
         Ok(report) => reports.push(report),
         Err(problem) => problems.push(problem.message().to_string()),
      }
   }

   Ok((reports, problems))
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_what_a_build_prints() {
      let report = MemoryReport {
         name: "demo".to_string(),
         ewram_used: 262200,
         ewram_bytes: 262144,
         iwram_used: 30000,
         iwram_bytes: 32768,
         stack: 1500,
         reserve: 2048,
      };
      let log = format!(
         "[3/4] {}\nld: GBA memory: EWRAM is full.\nGBA memory: EWRAM is full",
         report.line()
      );
      let (reports, failures) = read_log(&log);
      assert_eq!(reports, std::slice::from_ref(&report));
      assert_eq!(failures, ["GBA memory: EWRAM is full"]);
      assert_eq!(report.problems().len(), 2);
   }

   #[test]
   fn measures_a_program_by_its_symbols() {
      let symbols = "02000100 B __sbss_end__\n03004000 A __iheap_start\n03007f00 A __sp_usr\n";
      let report = report_from_symbols(symbols, "demo", 2048).expect("every symbol is there");
      assert_eq!(
         (report.ewram_used, report.iwram_used, report.stack),
         (256, 0x4000, 0x3f00)
      );
      assert!(report_from_symbols("", "demo", 0).is_err());
   }
}

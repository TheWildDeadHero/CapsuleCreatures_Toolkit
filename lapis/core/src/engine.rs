//! The engine checkout: its headers' limits, its default font, its samples and templates. The compilers themselves
//! are native (see [`crate::compilers`]); only the engine's data is read from here.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use crate::error::Outcome;
use crate::refuse;

/// Environment variable naming an engine checkout.
pub const ENGINE_VARIABLE: &str = "CAPSULE_ENGINE";

/// Environment variable naming a toolkit checkout (its templates, starter scene and plugins).
pub const TOOLKIT_VARIABLE: &str = "CAPSULE_TOOLKIT";

/// A file every engine checkout has.
const ENGINE_MARK: &str = "tools/asset_compiler.py";

/// A folder every toolkit checkout has.
const TOOLKIT_MARK: &str = "editor/capsule_studio";

/// The editor's folder in a toolkit checkout.
const EDITOR_FOLDER: &str = "editor/capsule_studio";

/// The program's own data folder, in the system's share folders.
const DATA_FOLDER: &str = "capsulecreatures-studio";

/// Where data is beside an installed program: in its installation's share folder, or in the same folder.
const SHARE_FOLDERS: [&str; 2] = ["../share", "share"];

/// The variable with the system's share folders, and the ones that count without it.
const SHARE_VARIABLE: &str = "XDG_DATA_DIRS";
const SYSTEM_SHARES: &str = "/usr/local/share:/usr/share";

/// Where an engine is beside a folder that also holds this program or a toolkit.
const ENGINE_FOLDERS: [&str; 2] = ["engine", "CapsuleCreatures_Engine"];

/// Where a toolkit is beside a folder that also holds this program.
const TOOLKIT_FOLDERS: [&str; 3] = ["", "toolkit", "CapsuleCreatures_Toolkit"];

/// OBJ tiles per sprite slot when the engine's header cannot be read.
const DEFAULT_TILES_PER_SLOT: i64 = 64;

/// The engine's default font, relative to the checkout.
const DEFAULT_FONT: &str = "assets/fonts/default_8x8.txt";

/// Digits of the numbers in the engine's headers, by their prefix.
const RADIXES: [(&str, u32); 5] = [("0x", 16), ("0X", 16), ("0b", 2), ("0B", 2), ("0", 8)];

thread_local! {
   /// The folders found, or set by [`use_engine`].
   static ENGINE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };

   /// The folder the user named for an engine, which counts before [`ENGINE_VARIABLE`].
   static NAMED: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// A path that starts with "~/", in the user's home folder.
fn in_home(path: PathBuf) -> PathBuf {
   let inside = path.strip_prefix("~").ok();
   let home = std::env::var_os("HOME").filter(|home| !home.is_empty());

   match (inside, home) {
      (Some(inside), Some(home)) => Path::new(&home).join(inside),
      _ => path,
   }
}

/// The folder a variable names, then the ones above this program and the current folder.
fn above_program(variable: &str) -> (Option<PathBuf>, Vec<PathBuf>) {
   let named = std::env::var_os(variable)
      .filter(|value| !value.is_empty())
      .map(|value| in_home(PathBuf::from(value)));
   let starts = [std::env::current_exe().ok(), std::env::current_dir().ok()];
   let above = starts
      .iter()
      .flatten()
      .flat_map(|start| start.ancestors())
      .map(Path::to_path_buf)
      .collect();
   (named, above)
}

/// Uses an engine checkout from now on.
pub fn use_engine(folder: &Path) {
   ENGINE.set(Some(
      folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf()),
   ));
}

/// Looks for the engine in a folder first.
pub fn prefer_engine(folder: &Path) {
   NAMED.set(Some(folder.to_path_buf()));
   ENGINE.set(None);
}

/// The data folders an installed program may have, the nearest first.
fn data_folders() -> Vec<PathBuf> {
   let program = std::env::current_exe().ok();
   let beside = program.as_deref().and_then(Path::parent).map(|folder| {
      SHARE_FOLDERS
         .map(|share| folder.join(share).join(DATA_FOLDER))
         .to_vec()
   });
   let shares = std::env::var(SHARE_VARIABLE)
      .ok()
      .filter(|shares| !shares.is_empty())
      .unwrap_or_else(|| SYSTEM_SHARES.to_string());
   let system = std::env::split_paths(&shares).map(|share| share.join(DATA_FOLDER));
   beside
      .into_iter()
      .flatten()
      .chain(system)
      .filter(|folder| folder.is_dir())
      .collect()
}

/// The editor's own files: in a toolkit checkout, or in the data folder of an installed program.
pub fn editor_data(name: &str) -> Outcome<PathBuf> {
   let checkout = toolkit();
   let own = checkout.clone().ok().map(|toolkit| toolkit.join(EDITOR_FOLDER));
   let found = own
      .into_iter()
      .chain(data_folders())
      .map(|folder| folder.join(name))
      .find(|path| path.exists());

   match (found, checkout) {
      (Some(path), _) => Ok(path),
      (None, Ok(toolkit)) => Ok(toolkit.join(EDITOR_FOLDER).join(name)),
      (None, Err(missing)) => Err(missing),
   }
}

/// Folders that hold the program's own files: the toolkit checkout, else the program's folder and its data.
pub fn own_folders() -> Vec<PathBuf> {
   if let Ok(toolkit) = toolkit() {
      return vec![toolkit];
   }

   let program = std::env::current_exe().ok();
   let folder = program.as_deref().and_then(Path::parent).map(Path::to_path_buf);
   folder.into_iter().chain(data_folders()).collect()
}

/// The engine checkout: the one set, the one [`ENGINE_VARIABLE`] names, or one beside the toolkit.
pub fn root() -> Outcome<PathBuf> {
   if let Some(found) = ENGINE.with_borrow(Clone::clone) {
      return Ok(found);
   }

   let (named, above) = above_program(ENGINE_VARIABLE);
   let named = NAMED.with_borrow(Clone::clone).or(named);
   let above_toolkit = toolkit()
      .ok()
      .and_then(|toolkit| toolkit.parent().map(Path::to_path_buf));
   let engines = |folder: &PathBuf| ENGINE_FOLDERS.map(|name| folder.join(name));
   let likely: Vec<PathBuf> = named
      .into_iter()
      .chain(above_toolkit.iter().flat_map(engines))
      .collect();
   let others = above
      .iter()
      .chain(&data_folders())
      .flat_map(engines)
      .collect::<Vec<_>>();
   let found = likely
      .iter()
      .chain(&others)
      .find(|folder| folder.join(ENGINE_MARK).is_file());

   match found {
      Some(folder) => {
         use_engine(folder);
         root()
      }
      None => {
         let searched: Vec<String> = likely.iter().map(|folder| folder.display().to_string()).collect();
         refuse!(
            "capsule-engine not found; set {ENGINE_VARIABLE} to its directory (searched: {})",
            searched.join(", ")
         )
      }
   }
}

/// The toolkit checkout: the one [`TOOLKIT_VARIABLE`] names, or the one this program is in or beside.
pub fn toolkit() -> Outcome<PathBuf> {
   let (named, above) = above_program(TOOLKIT_VARIABLE);
   let beside = above
      .iter()
      .flat_map(|folder| TOOLKIT_FOLDERS.map(|name| folder.join(name)));

   match named
      .into_iter()
      .chain(beside)
      .find(|folder| folder.join(TOOLKIT_MARK).is_dir())
   {
      Some(folder) => Ok(folder),
      None => refuse!("the toolkit was not found; set {TOOLKIT_VARIABLE} to its folder"),
   }
}

/// The engine's default font file.
pub fn default_font() -> Outcome<PathBuf> {
   Ok(root()?.join(DEFAULT_FONT))
}

/// A whole number from one of the engine's headers ("... name = 0x40u;"), so the editors' limits follow the engine.
/// The default counts when the header or the number is missing.
pub fn header_constant(header: &str, name: &str, default: i64) -> i64 {
   let read = || {
      let text = std::fs::read_to_string(root().ok()?.join("include").join(header)).ok()?;
      constant_in(&text, name)
   };
   read().unwrap_or(default)
}

/// The first "name = number" in a header's text.
fn constant_in(text: &str, name: &str) -> Option<i64> {
   let is_word = |c: char| c.is_alphanumeric() || c == '_';

   for (at, _) in text.match_indices(name) {
      let before = text[..at].chars().next_back();
      let after = text[at + name.len()..].trim_start();

      if before.is_some_and(is_word) || !after.starts_with('=') {
         continue;
      }

      let literal: String = after[1..]
         .trim_start()
         .chars()
         .take_while(|c| c.is_ascii_alphanumeric() || *c == '\'')
         .collect();

      if let Some(value) = number_of(&literal) {
         return Some(value);
      }
   }

   None
}

/// The value of a C++ whole number, with its digit separators and suffixes.
fn number_of(literal: &str) -> Option<i64> {
   let digits = literal.replace('\'', "");
   let digits = digits.trim_end_matches(['u', 'U', 'l', 'L']);
   let prefixed = RADIXES.iter().find_map(|(prefix, radix)| {
      let rest = digits.strip_prefix(prefix)?;
      (!rest.is_empty()).then_some((rest, *radix))
   });
   const DECIMAL: u32 = 10;
   let (digits, radix) = prefixed.unwrap_or((digits, DECIMAL));
   i64::from_str_radix(digits, radix).ok()
}

/// OBJ tiles a sprite asset may use across all its frames.
pub fn sprite_tiles_per_slot() -> i64 {
   header_constant("capsule/gfx/sprites.h", "kTilesPerSlot", DEFAULT_TILES_PER_SLOT)
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_numbers_of_headers() {
      let text =
         "inline constexpr int kSlots = 0x4'0u;\nint kSlotsMore = 010; int kLast = 0; int kSum = kSlots + 1;";
      assert_eq!(constant_in(text, "kSlots"), Some(64));
      assert_eq!(constant_in(text, "kSlotsMore"), Some(8));
      assert_eq!(constant_in(text, "kLast"), Some(0));
      assert_eq!(constant_in(text, "kSum"), None);
   }
}

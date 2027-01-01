//! Where the manifests are: the engine's samples, and those of a game.

use std::path::{Path, PathBuf};

use crate::engine;
use crate::error::Outcome;

/// The engine sandbox's manifest, below the engine's root.
const SANDBOX_MANIFEST: &str = "apps/sandbox_battle_vm/data/sandbox_vm_ext.json";

/// The script machine's own commands, below the engine's root.
const SCRIPT_MACHINE: &str = "src/script/script_vm.json";

/// The engine's sample of a game's script natives, below the engine's root.
const SCRIPT_SAMPLE: &str = "tests/data/vm_ext/script_natives_vm_ext.json";

/// The sample's usage record, below the engine's root.
const SCRIPT_SAMPLE_USAGE: &str = "tests/data/vm_ext/script_usage.json";

/// A game's natives manifest, somewhere in its content.
pub const GAME_NATIVES_FILE: &str = "natives_vm_ext.json";

/// A game's scripts usage record, somewhere in its build.
const GAME_USAGE_FILE: &str = "scripts_usage.json";

/// The engine sandbox's manifest.
pub fn sandbox_manifest() -> Outcome<PathBuf> {
   Ok(engine::root()?.join(SANDBOX_MANIFEST))
}

/// The engine's script machine with its sample of natives, and the sample's usage record.
pub fn script_sample() -> Outcome<(Vec<PathBuf>, Vec<PathBuf>)> {
   let root = engine::root()?;
   Ok((
      vec![root.join(SCRIPT_MACHINE), root.join(SCRIPT_SAMPLE)],
      vec![root.join(SCRIPT_SAMPLE_USAGE)],
   ))
}

/// The first file with a name in a folder or below it, in the order of the paths.
fn first_named(folder: &Path, name: &str) -> Option<PathBuf> {
   let mut found = Vec::new();
   let mut folders = vec![folder.to_path_buf()];

   while let Some(folder) = folders.pop() {
      for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
         if entry.file_name() == name {
            found.push(entry.path());
         } else if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders.push(entry.path());
         }
      }
   }

   found.into_iter().min()
}

/// The script machine's manifest with the natives manifest and the usage record found in some folders of a game.
/// Without a natives manifest only the engine's is there.
pub fn game_files(folders: &[PathBuf]) -> Outcome<(Vec<PathBuf>, Vec<PathBuf>)> {
   let named = |name: &str| folders.iter().find_map(|folder| first_named(folder, name));
   let mut manifests = vec![engine::root()?.join(SCRIPT_MACHINE)];
   manifests.extend(named(GAME_NATIVES_FILE));
   Ok((manifests, named(GAME_USAGE_FILE).into_iter().collect()))
}

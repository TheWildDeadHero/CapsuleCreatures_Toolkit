//! The names of the game's scripts, flags and variables that a battle's rules can use.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use super::project::BattleProject;
use crate::compilers::battle::common::default_page;
use crate::compilers::script::compile_file;
use crate::compilers::script::declarations::Table;

/// How the sources end that the script compiler writes for the battle's own rules. What they declare is no choice.
const RULE_SOURCES: [&str; 3] = [
   ": field_effects",
   ": field_actions / flight_points",
   ": step_effects",
];

/// The files the names were read from, with their times.
type ReadFiles = Vec<(PathBuf, Option<SystemTime>)>;

/// The names, with the files they were read from.
pub(super) type KnownNames = (ReadFiles, Rc<GameScriptNames>);

/// What a game's scripts declare, in their order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameScriptNames {
   /// Its scripts.
   pub scripts: Vec<String>,
   /// Its flags.
   pub flags: Vec<String>,
   /// Its variables.
   pub variables: Vec<String>,
   /// Its flags and variables with those of the battle's own rules; nothing while the scripts cannot be read.
   pub state: Option<(Vec<String>, Vec<String>)>,
}

/// The names of a kind the game's own sources declare.
fn own_names<T>(table: &Table<T>) -> Vec<String> {
   let is_own = |file: &str| !RULE_SOURCES.iter().any(|source| file.ends_with(source));
   let own = table.iter().filter(|(_, declared)| is_own(&declared.place.file));
   own.map(|(name, _)| name.clone()).collect()
}

fn read_names(manifest: &Path) -> GameScriptNames {
   let compiled = default_page().and_then(|page| compile_file(manifest, &HashMap::new(), page, None));
   compiled.map_or_else(
      |_| GameScriptNames::default(),
      |compiled| {
         let declared = &compiled.declarations;
         GameScriptNames {
            scripts: own_names(&declared.scripts),
            flags: own_names(&declared.flags),
            variables: own_names(&declared.variables),
            state: compiled.bank.as_ref().map(|_| {
               let names = (declared.flags.keys(), declared.variables.keys());
               (names.0.cloned().collect(), names.1.cloned().collect())
            }),
         }
      },
   )
}

/// Every file in a folder and those inside it, with its time.
fn files_below(folder: &Path, files: &mut ReadFiles) {
   for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
      if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
         files_below(&entry.path(), files);
      } else {
         files.push(with_time(entry.path()));
      }
   }
}

fn with_time(path: PathBuf) -> (PathBuf, Option<SystemTime>) {
   let time = fs::metadata(&path).and_then(|found| found.modified()).ok();
   (path, time)
}

impl BattleProject {
   /// The names the game's saved scripts declare; none outside a game or while its scripts cannot be read. They are
   /// read again only when one of the files was written.
   pub fn game_script_names(&self) -> Rc<GameScriptNames> {
      let Some(manifest) = self.scripts_manifest() else {
         return Rc::default();
      };
      let mut files = vec![
         with_time(self.battle().path().to_path_buf()),
         with_time(self.structure().path().to_path_buf()),
      ];
      files_below(manifest.parent().unwrap_or(Path::new("")), &mut files);

      if let Some((read, names)) = self.script_names.borrow().as_ref()
         && *read == files
      {
         return names.clone();
      }

      let names = Rc::new(read_names(&manifest));
      self.script_names.replace(Some((files, names.clone())));
      names
   }
}

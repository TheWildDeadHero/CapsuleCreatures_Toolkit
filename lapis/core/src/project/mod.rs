//! A game's project manifest: the data files it names, its build settings, what its builds used, the order of its
//! field's frame, and new games.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use crate::compilers::manifest_paths::resolved;
use crate::documents::{Document, DocumentRef, Owner, Workspace};
use crate::error::Outcome;
use crate::json::{self, Json, repr_text};
use crate::refuse;
use crate::studio::GAME_FILES;

pub mod build_settings;
pub mod exclusion;
pub mod field_profile;
pub mod game_build;
pub mod new_game;
pub mod samples;
mod symbols;
pub mod upgrades;
pub mod usage;

pub use crate::worlds::game_file::PROJECT_SCHEMA;

use build_settings::{BUILD_KEY, SETTINGS, Setting, WAITCNT};

/// Where a game's project manifest is, from the game folder.
pub const PROJECT_FILE: &str = "reference/project.json";

/// The wait states of the ROM that the engine's upload costs are counted with.
const EXPECTED_WAIT_STATES: [&str; 2] = ["3", "1"];

/// Opens a game's project manifest (reference/project.json), shared with the pages of an open game.
pub fn open(path: &Path, shared: Option<(&Workspace, &Rc<Owner>)>) -> Outcome<DocumentRef> {
   if let Err(problem) = json::load(path) {
      refuse!("cannot read {}: {problem}", path.display());
   }

   match shared {
      Some((workspace, owner)) => workspace.open(path, PROJECT_SCHEMA, owner),
      None => Document::open(path, PROJECT_SCHEMA),
   }
}

/// The game's folder: the one its reference/ folder is in. The paths in the manifest count from it.
pub fn game_folder(project: &DocumentRef) -> PathBuf {
   project.folder().parent().unwrap_or(Path::new("")).to_path_buf()
}

/// The data files the manifest names; a file may be missing.
pub fn game_files(project: &DocumentRef) -> Outcome<IndexMap<&'static str, PathBuf>> {
   let folder = game_folder(project);
   let data = project.data();
   let mut files = IndexMap::new();

   for (key, _) in GAME_FILES {
      let Some(value) = data.given(key) else {
         continue;
      };
      let Some(relative) = value.as_text().filter(|path| !path.is_empty()) else {
         refuse!(
            "{}: {} must be a path relative to the game folder",
            project.path().file_name().unwrap_or_default().display(),
            repr_text(key)
         );
      };
      files.insert(key, resolved(&folder.join(relative)));
   }

   Ok(files)
}

/// A build setting as an editor shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingRow {
   /// The setting.
   pub setting: &'static Setting,
   /// Its value; the engine's own when the manifest's is wrong.
   pub value: i64,
   /// Whether the manifest gives it.
   pub is_given: bool,
   /// What is wrong with the manifest's value.
   pub error: Option<String>,
}

impl SettingRow {
   /// The value as manifests write it.
   pub fn shown(&self) -> String {
      self.setting.show(self.value)
   }
}

/// The "build" object, which must be one when it is there.
fn build_of(manifest: &Json) -> Outcome<Option<&Json>> {
   match manifest.get(BUILD_KEY) {
      Some(build) if build.as_object().is_none() => {
         refuse!("\"build\" must be an object; fix project.json by hand")
      }
      build => Ok(build),
   }
}

/// Every setting with its value. A wrong one is told in its row, so it can be mended.
pub fn setting_rows(manifest: &Json) -> Outcome<Vec<SettingRow>> {
   let build = build_of(manifest)?;
   let row = |setting: &'static Setting| {
      let parsed = build
         .and_then(|build| build.get(setting.key))
         .map(|raw| setting.parse(raw));
      let is_given = parsed.is_some();
      let (value, error) = match parsed {
         Some(Err(refused)) => (setting.default, Some(refused.message().to_string())),
         Some(Ok(value)) => (value, None),
         None => (setting.default, None),
      };
      SettingRow {
         setting,
         value,
         is_given,
         error,
      }
   };
   Ok(SETTINGS.iter().map(row).collect())
}

/// Something the settings bring about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingProblem {
   /// Whether the build fails.
   pub is_error: bool,
   /// What it is.
   pub message: String,
}

impl SettingProblem {
   /// "error" or "warning".
   pub fn severity(&self) -> &'static str {
      if self.is_error { "error" } else { "warning" }
   }
}

/// What the build would refuse, and what to look at in values it takes.
pub fn setting_problems(manifest: &Json) -> Vec<SettingProblem> {
   let values = match build_settings::parse(manifest.get(BUILD_KEY)) {
      Ok(values) => values,
      Err(refused) => {
         return vec![SettingProblem {
            is_error: true,
            message: refused.message().to_string(),
         }];
      }
   };
   let default = build_settings::setting(WAITCNT).map_or(0, |setting| setting.default);
   let wait_states = values.get(WAITCNT).copied().unwrap_or(default);
   let field = |name: &str| {
      let field = build_settings::WAIT_FIELDS
         .iter()
         .find(|field| field.name == name);
      field
         .map(|field| field.of(wait_states).to_string())
         .unwrap_or_default()
   };
   let warning = |message: String| SettingProblem {
      is_error: false,
      message,
   };
   let mut problems = Vec::new();
   let rom = [field("ws0_first"), field("ws0_second")];

   if rom != EXPECTED_WAIT_STATES {
      problems.push(warning(format!(
         "ROM wait states are {}: the VRAM queue's cost table assumes 3/1, so ROM uploads may take longer than it \
          estimates",
         rom.join("/")
      )));
   }

   if field("prefetch") != "on" {
      problems.push(warning(
         "the prefetch buffer is off: code in ROM runs noticeably slower".to_string(),
      ));
   }

   problems
}

/// Sets a build setting to a number, or a text of one.
pub fn set_setting(project: &DocumentRef, key: &str, raw: &Json) -> Outcome<()> {
   let Some(setting) = build_settings::setting(key) else {
      let known: Vec<&str> = SETTINGS.iter().map(|setting| setting.key).collect();
      refuse!(
         "unknown build setting {} (known: {})",
         repr_text(key),
         known.join(", ")
      );
   };
   let stored = setting.stored(setting.parse(raw)?);
   build_of(&project.data())?;
   project.edit(&format!("Set {key}"), |data| {
      data.object_or_new(BUILD_KEY).set(key, stored);
      Ok(())
   })
}

/// Takes a build setting out, so the engine's own value counts.
pub fn clear_setting(project: &DocumentRef, key: &str) -> Outcome<()> {
   if build_settings::setting(key).is_none() {
      refuse!("unknown build setting {}", repr_text(key));
   }

   let is_given = build_of(&project.data())?.is_some_and(|build| build.has(key));

   if !is_given {
      return Ok(());
   }

   project.edit(&format!("Use the default {key}"), |data| {
      let build = data.object_or_new(BUILD_KEY);
      build.remove(key);

      if !build.is_true() {
         data.remove(BUILD_KEY);
      }

      Ok(())
   })
}

/// Changes some fields of the GBA's wait states; the others stay.
pub fn set_wait_fields(project: &DocumentRef, fields: &[(String, Json)]) -> Outcome<()> {
   let rows = setting_rows(&project.data())?;
   let current = rows.iter().find(|row| row.setting.key == WAITCNT);
   let value = build_settings::with_wait_fields(current.map_or(0, |row| row.value), fields)?;
   set_setting(project, WAITCNT, &value.into())
}

//! A scripts manifest and its sources as buffers that are edited, checked and saved.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::game_files::bestiary_of;
use super::outline::CheckResult;
use crate::compilers::font_compiler::system_message;
use crate::compilers::script::settings::{MAX_OBJECT_BASE, SCHEMA, vm_flags};
use crate::compilers::script::surroundings::load;
use crate::compilers::script::{self, CompiledScripts, Surroundings};
use crate::compilers::text_encoder::default_page;
use crate::documents::Workspace;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, Layout, repr_text};
use crate::python_text::plain_line_ends;
use crate::refuse;

/// Depth of the call stack in a new manifest.
pub const NEW_STACK_DEPTH: i64 = 20;

/// Deepest call stack a manifest may ask for.
pub const MAX_STACK_DEPTH: i64 = 32;

/// The end of a source's file name.
pub const SOURCE_SUFFIX: &str = ".cscript";

/// The manifest settings [`ScriptProject::set_setting`] changes, in the order they are shown.
pub const SETTING_KEYS: [&str; 9] = [
   "game",
   "games",
   "stack_depth",
   "assets",
   "world",
   "object_base",
   "warn_unused",
   "glitches",
   "vm",
];

/// How the manifest is written.
const MANIFEST_LAYOUT: Layout = Layout {
   indent: Some(2),
   ascii: true,
};

/// What a manifest's first source holds, after its first line.
const NEW_SOURCE: &str = r#"
flag example_seen;

script example {
    if !flag(example_seen) {
        msgbox "Hello!";
        set flag(example_seen);
    }
    close_msg;
}
"#;

/// The first line of a new source.
fn source_heading(name: &str) -> String {
   format!("// {name}: scripts, flags and variables.\n")
}

/// A scripts manifest and its sources.
#[derive(Clone)]
pub struct ScriptProject {
   /// The manifest's file.
   pub path: PathBuf,
   /// The manifest.
   pub manifest: Json,
   /// The sources' texts by their paths from the manifest.
   pub texts: IndexMap<String, Rc<str>>,
   /// The texts as they were saved last.
   saved: HashMap<String, Rc<str>>,
   /// Whether the manifest itself changed.
   pub manifest_is_dirty: bool,
   /// Sources the manifest lists that have no file yet: saving writes them.
   pub missing: Vec<String>,
   /// Sources that are no UTF-8 text: shown, never written.
   pub unreadable: Vec<String>,
   /// The places of the battle data the last rename rewrote; they are saved already.
   pub followed: Vec<String>,
   /// The open game's documents, when the scripts are part of one.
   pub workspace: Option<Rc<Workspace>>,
}

/// A failed read or write as the user reads it.
fn failed(error: &io::Error, path: &Path) -> StudioError {
   StudioError::new(system_message(error, path))
}

fn read_text(path: &Path) -> Result<Rc<str>, io::Error> {
   fs::read_to_string(path).map(|text| plain_line_ends(&text).into())
}

/// A path with plain slashes and without its empty and "." parts.
pub fn plain_path(path: &str) -> String {
   let parts: PathBuf = Path::new(path)
      .components()
      .filter(|part| *part != Component::CurDir)
      .collect();
   let text = parts.to_string_lossy().into_owned();
   if text.is_empty() { ".".to_string() } else { text }
}

impl ScriptProject {
   /// Opens a manifest and reads its sources.
   pub fn open(path: &Path) -> Outcome<Self> {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      let manifest =
         load(path).map_err(|e| StudioError::new(format!("cannot read {name}: {}", e.message())))?;

      if manifest.text("schema") != Some(SCHEMA) {
         refuse!("{name} is not a scripts manifest (schema {SCHEMA})");
      }

      let mut project = Self {
         path: path.to_path_buf(),
         manifest,
         texts: IndexMap::new(),
         saved: HashMap::new(),
         manifest_is_dirty: false,
         missing: Vec::new(),
         unreadable: Vec::new(),
         followed: Vec::new(),
         workspace: None,
      };

      for source in project.sources() {
         match read_text(&project.folder().join(&source)) {
            Ok(text) => {
               project.texts.insert(source.clone(), text.clone());
               project.saved.insert(source, text);
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidData => project.unreadable.push(source),
            Err(_) => project.missing.push(source),
         }
      }

      Ok(project)
   }

   /// Writes a new manifest with one source and opens it.
   pub fn create(path: &Path, name: &str) -> Outcome<Self> {
      if path.exists() {
         refuse!("{} exists already", path.display());
      }

      let folder = path.parent().unwrap_or(Path::new(""));
      let source = format!("{name}{SOURCE_SUFFIX}");
      let file = folder.join(&source);
      let manifest = Json::object([
         ("schema", SCHEMA.into()),
         ("sources", Json::array([source])),
         ("stack_depth", NEW_STACK_DEPTH.into()),
      ]);
      fs::create_dir_all(folder).map_err(|e| failed(&e, folder))?;

      if !file.exists() {
         fs::write(&file, source_heading(name) + NEW_SOURCE).map_err(|e| failed(&e, &file))?;
      }

      json::save_as(path, &manifest, Some(MANIFEST_LAYOUT))?;
      Self::open(path)
   }

   /// Takes over what other editors wrote to the files, except where something waits to be saved here. Tells whether
   /// anything is new.
   pub fn refresh(&mut self) -> bool {
      let Ok(written) = Self::open(&self.path) else {
         return false;
      };
      let mut is_new = false;

      if !self.manifest_is_dirty && self.manifest != written.manifest {
         self.manifest = written.manifest;
         self.unreadable = written.unreadable;
         self.missing = written.missing;
         is_new = true;
      }

      for source in self.sources() {
         let Some(text) = written.texts.get(&source) else {
            continue;
         };

         if !self.is_changed(&source) && self.texts.get(&source) != Some(text) {
            self.texts.insert(source.clone(), text.clone());
            self.saved.insert(source, text.clone());
            is_new = true;
         }
      }

      is_new
   }

   /// The folder the sources' paths count from.
   pub fn folder(&self) -> &Path {
      self.path.parent().unwrap_or(Path::new(""))
   }

   /// The sources in the manifest's order.
   pub fn sources(&self) -> Vec<String> {
      let listed = self.manifest.entries("sources").iter();
      listed.filter_map(Json::as_text).map(str::to_string).collect()
   }

   fn has_source(&self, source: &str) -> bool {
      let mut listed = self.manifest.entries("sources").iter();
      listed.any(|known| known.as_text() == Some(source))
   }

   /// A source's text; empty while it has none.
   pub fn text(&self, source: &str) -> &str {
      self.texts.get(source).map_or("", |text| text)
   }

   fn is_changed(&self, source: &str) -> bool {
      self.texts.get(source) != self.saved.get(source)
   }

   /// The sources that changed since they were saved, or never were.
   pub fn dirty_files(&self) -> Vec<String> {
      let mut sources = self.sources();
      sources.retain(|source| self.is_changed(source));
      sources
   }

   /// Whether something is not saved.
   pub fn is_dirty(&self) -> bool {
      self.manifest_is_dirty || !self.dirty_files().is_empty()
   }

   /// Replaces a source's text.
   pub fn set_text(&mut self, source: &str, text: &str) -> Outcome<()> {
      if !self.has_source(source) {
         refuse!("{source} is not a source of this manifest");
      }

      if self.unreadable.iter().any(|known| known == source) {
         refuse!("{source} is not UTF-8 text; convert it before editing");
      }

      self.texts.insert(source.to_string(), text.into());
      Ok(())
   }

   /// Writes one source, whether it changed or not.
   pub fn save_source(&mut self, source: &str) -> Outcome<()> {
      let Some(text) = self.texts.get(source).cloned() else {
         return Ok(());
      };
      let file = self.folder().join(source);

      if let Some(folder) = file.parent() {
         fs::create_dir_all(folder).map_err(|e| failed(&e, folder))?;
      }

      fs::write(&file, text.as_bytes()).map_err(|e| failed(&e, &file))?;
      self.saved.insert(source.to_string(), text);
      self.missing.retain(|known| known != source);
      Ok(())
   }

   /// Writes the sources that changed or have no file yet, and the manifest if it changed.
   pub fn save(&mut self) -> Outcome<()> {
      for source in self.sources() {
         if self.is_changed(&source) || self.missing.contains(&source) {
            self.save_source(&source)?;
         }
      }

      if self.manifest_is_dirty {
         json::save_as(&self.path, &self.manifest, Some(MANIFEST_LAYOUT))?;
         self.manifest_is_dirty = false;
      }

      Ok(())
   }

   /// A setting of the manifest.
   pub fn setting(&self, key: &str) -> Option<&Json> {
      self.manifest.given(key)
   }

   /// Changes a setting of the manifest, one of [`SETTING_KEYS`]; without a value it is removed.
   pub fn set_setting(&mut self, key: &str, value: Option<Json>) -> Outcome<()> {
      if !SETTING_KEYS.contains(&key) {
         refuse!("unknown setting {}", repr_text(key));
      }

      let value = value
         .map(|value| checked_setting(key, value))
         .transpose()?
         .flatten();

      match value {
         Some(value) => self.manifest.set(key, value),
         None => {
            self.manifest.remove(key);
         }
      }

      self.manifest_is_dirty = true;
      Ok(())
   }

   /// Lists a source in the manifest: an existing file, or one that saving writes. Gives its path as it is listed.
   pub fn add_source(&mut self, source: &str) -> Outcome<String> {
      let source = plain_path(source);

      if !source.ends_with(SOURCE_SUFFIX) {
         refuse!("script sources end in {SOURCE_SUFFIX}");
      }

      if self.has_source(&source) {
         refuse!("{source} is a source already");
      }

      let file = self.folder().join(&source);

      if file.exists() {
         let text = read_text(&file).map_err(|e| failed(&e, &file))?;
         self.texts.insert(source.clone(), text.clone());
         self.saved.insert(source.clone(), text);
      } else {
         let stem = Path::new(&source).file_stem().unwrap_or_default();
         let text = source_heading(&stem.to_string_lossy());
         self.texts.insert(source.clone(), text.into());
         self.missing.push(source.clone());
      }

      self.manifest.list_or_new("sources").push(source.as_str().into());
      self.manifest_is_dirty = true;
      Ok(source)
   }

   /// Takes a source out of the manifest; its file stays.
   pub fn remove_source(&mut self, source: &str) -> Outcome<()> {
      let listed = self.manifest.list_mut("sources");
      let place = listed
         .as_ref()
         .and_then(|listed| listed.iter().position(|known| known.as_text() == Some(source)));
      let (Some(listed), Some(place)) = (listed, place) else {
         refuse!("{source} is not a source");
      };
      listed.remove(place);
      self.texts.shift_remove(source);
      self.saved.remove(source);
      self.missing.retain(|known| known != source);
      self.manifest_is_dirty = true;
      Ok(())
   }

   /// Compiles the buffers as they are.
   pub fn check(&self) -> Outcome<CheckResult> {
      let texts: HashMap<String, String> = self
         .texts
         .iter()
         .map(|(source, text)| (source.clone(), text.to_string()))
         .collect();
      let compiled = match Surroundings::read(&self.manifest, self.folder()) {
         Err(unreadable) => CompiledScripts::failed(format!(
            "cannot read a manifest the scripts manifest names: {}",
            unreadable.error.message()
         )),
         Ok(mut surroundings) => {
            surroundings.bestiary = bestiary_of(&self.path);
            script::compile(
               &self.manifest,
               self.folder(),
               &texts,
               &surroundings,
               default_page()?,
            )?
         }
      };
      Ok(CheckResult::new(compiled, &texts))
   }
}

/// A setting's value once it was checked; nothing when it says no more than its absence.
fn checked_setting(key: &str, value: Json) -> Outcome<Option<Json>> {
   let is_between = |lowest: i64, highest: i64| {
      value
         .as_integer()
         .is_some_and(|number| (lowest..=highest).contains(&number))
   };

   match key {
      "object_base" if !is_between(0, MAX_OBJECT_BASE) => {
         refuse!("object_base must be 0-{MAX_OBJECT_BASE}")
      }
      "warn_unused" if value.as_bool().is_none() => refuse!("warn_unused must be true or false"),
      "glitches" => {
         let switches = value.as_object();

         if !switches.is_some_and(|switches| switches.values().all(|on| on.as_bool().is_some())) {
            refuse!("glitches map each glitch id to true (on) or false (off)");
         }
      }
      "vm" => {
         vm_flags(&value).map_err(|e| StudioError::new(format!("manifest: {}", e.message())))?;

         if value.as_object().is_some_and(|switches| switches.is_empty()) {
            return Ok(None);
         }
      }
      "stack_depth" if !is_between(1, MAX_STACK_DEPTH) => {
         refuse!("stack_depth must be 1-{MAX_STACK_DEPTH}")
      }
      "games" if value.as_array().is_none_or(Vec::is_empty) => {
         refuse!("games must be a non-empty list of names")
      }
      _ => {}
   }

   Ok(Some(value))
}

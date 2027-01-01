//! Battle data templates: folders with a `template.json` whose files start a game's battle data.
//!
//! They come with the editor (Blank), with the engine's samples, from the reference repository beside the toolkit and
//! from plugins.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::compilers::battle::manifest::BATTLE_SCHEMA;
use crate::compilers::manifest_paths::joined;
use crate::engine;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, repr, repr_text};
use crate::refuse;

/// The schema of a template's manifest.
const SCHEMA: &str = "capsule.template/1";

/// A template's manifest, in its folder.
const TEMPLATE_FILE: &str = "template.json";

/// The parts files belong to, in order.
pub const PARTS: [&str; 3] = ["structure", "logic", "content"];

/// Every key of a template's manifest.
const KEYS: [&str; 7] = [
   "schema",
   "id",
   "name",
   "description",
   "version",
   "editor",
   "parts",
];

/// The first version a template can have.
const FIRST_VERSION: i64 = 1;

/// Where the engine keeps its sample templates.
const ENGINE_SAMPLES: &str = "samples";

/// The environment variable that names the reference repository's rules folder.
const REFERENCE_VARIABLE: &str = "CAPSULE_REFERENCE";

/// The reference repository's folder.
const REFERENCE_REPOSITORY: &str = "CapsuleCreatures_PocketProject";

/// The rules in the reference repository, and their templates.
const REFERENCE_RULES: &str = "rules";
const REFERENCE_TEMPLATES: &str = "templates";

/// How the folder with every repository is named, at its start.
const UMBRELLA_REPOSITORY: &str = "CapsuleCreatures";

/// The end of a working copy's folder name, before its number.
const WORK_SUFFIX: &str = "-work";

/// The built-in templates' folder in the editor's files.
const BUILT_IN_TEMPLATES: &str = "templates";

/// The files of the Blank template, for a program without the editor's files.
const BLANK_FILES: [(&str, &str); 3] = [
   ("structure.json", include_str!("blank/structure.json")),
   ("ruleset.json", include_str!("blank/ruleset.json")),
   ("battle.json", include_str!("blank/battle.json")),
];

/// The Blank template's manifest.
const BLANK_MANIFEST: &str = include_str!("blank/template.json");

/// Where a template is from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
   /// It comes with the editor.
   BuiltIn,
   /// One of the engine's samples.
   Engine,
   /// The reference repository's.
   Reference,
   /// A plugin's, by the plugin's name.
   Plugin(String),
}

impl Origin {
   /// In words.
   pub fn text(&self) -> String {
      match self {
         Self::BuiltIn => "built in".to_string(),
         Self::Engine => "engine sample".to_string(),
         Self::Reference => "reference repo".to_string(),
         Self::Plugin(name) => format!("plugin {name}"),
      }
   }
}

/// A battle data template.
#[derive(Clone, Debug)]
pub struct Template {
   /// Its word.
   pub id: String,
   /// Its shown name.
   pub name: String,
   /// What it is for.
   pub description: String,
   /// Its version.
   pub version: i64,
   /// Its folder; nothing for the one inside the program.
   pub folder: Option<PathBuf>,
   /// Where it is from.
   pub origin: Origin,
   /// The files of each part, in the order of [`PARTS`].
   pub parts: Vec<(&'static str, Vec<String>)>,
}

fn unusable(problem: &io::Error, path: &Path) -> StudioError {
   StudioError::new(system_message(problem, path))
}

impl Template {
   /// The name with where it is from.
   pub fn label(&self) -> String {
      format!("{} ({}, version {})", self.name, self.origin.text(), self.version)
   }

   /// The files of some parts; of every part when none are named.
   pub fn files(&self, parts: Option<&[String]>) -> Outcome<Vec<&str>> {
      let known: Vec<&str> = self.parts.iter().map(|(part, _)| *part).collect();
      let unknown: Vec<&str> = parts
         .unwrap_or_default()
         .iter()
         .map(String::as_str)
         .filter(|part| !known.contains(part))
         .collect();

      if !unknown.is_empty() {
         refuse!(
            "template {} has no part {} (parts: {})",
            self.id,
            unknown.join(", "),
            known.join(", ")
         );
      }

      let is_wanted = |part: &str| parts.is_none_or(|parts| parts.iter().any(|own| own == part));
      let wanted = self.parts.iter().filter(|(part, _)| is_wanted(part));
      Ok(wanted
         .flat_map(|(_, files)| files.iter().map(String::as_str))
         .collect())
   }

   fn content(&self, file: &str) -> Outcome<Vec<u8>> {
      match &self.folder {
         Some(folder) => {
            let source = folder.join(file);
            fs::read(&source).map_err(|problem| unusable(&problem, &source))
         }
         None => Ok(blank_file(file).unwrap_or_default().as_bytes().to_vec()),
      }
   }

   /// Copies the files into a folder, keeping their relative paths, and notes the template in the manifests. Refused
   /// when a file is there already. Gives the files written.
   pub fn apply(&self, folder: &Path, parts: Option<&[String]>) -> Outcome<Vec<PathBuf>> {
      let files = self.files(parts)?;
      let taken: Vec<String> = files
         .iter()
         .map(|file| joined(folder, file))
         .filter(|path| path.exists())
         .map(|path| path.display().to_string())
         .collect();

      if !taken.is_empty() {
         refuse!("applying {} would overwrite {}", self.id, taken.join(", "));
      }

      let mut written = Vec::new();

      for file in files {
         let path = joined(folder, file);

         if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|problem| unusable(&problem, parent))?;
         }

         fs::write(&path, self.content(file)?).map_err(|problem| unusable(&problem, &path))?;
         self.note_in(&path)?;
         written.push(path);
      }

      Ok(written)
   }

   /// Notes the template in a manifest it wrote.
   fn note_in(&self, path: &Path) -> Outcome<()> {
      if path.extension().is_none_or(|extension| extension != "json") {
         return Ok(());
      }

      let mut data = json::load(path)?;

      if !data.has("schema") {
         return Ok(());
      }

      let mut editor = data
         .get("editor")
         .filter(|own| own.as_object().is_some())
         .cloned()
         .unwrap_or(Json::object([]));
      let template = [("id", self.id.as_str().into()), ("version", self.version.into())];
      editor.set("template", Json::object(template));
      data.set("editor", editor);
      json::save(path, &data)
   }
}

fn blank_file(file: &str) -> Option<&'static str> {
   BLANK_FILES
      .iter()
      .find(|(name, _)| *name == file)
      .map(|(_, text)| *text)
}

/// The name of a game's battle data in the folder a template was copied to.
const BATTLE_FILE: &str = "battle.json";

/// Copies parts of a template into a folder and gives the battle data that is there then.
pub fn start_battle(template: Option<&Template>, folder: &str, parts: &[String]) -> Outcome<PathBuf> {
   let folder = folder.trim();
   let Some(template) = template else {
      refuse!("no template is chosen");
   };

   if folder.is_empty() {
      refuse!("name the folder");
   }

   if parts.is_empty() {
      refuse!("tick at least one part");
   }

   let written = template.apply(Path::new(folder), Some(parts))?;
   let is_battle = |path: &&PathBuf| {
      path.extension().is_some_and(|extension| extension == "json")
         && json::load(path).is_ok_and(|data| data.text("schema") == Some(BATTLE_SCHEMA))
   };
   let present = Path::new(folder).join(BATTLE_FILE);
   let battle = written.iter().find(is_battle).cloned();

   match battle.or_else(|| present.is_file().then_some(present)) {
      Some(battle) => Ok(battle),
      None => refuse!(
         "copied {} file(s), but the folder has no {BATTLE_FILE} yet: copy the content part too to open it",
         written.len()
      ),
   }
}

/// The template a manifest was started from: its id and version as written.
pub fn recorded(path: &Path) -> Option<Json> {
   let data = json::load(path).ok()?;
   let note = data.get("editor")?.get("template")?;
   note.as_object().is_some().then(|| note.clone())
}

/// Reads a template from its folder or its manifest.
pub fn load(path: &Path, origin: Origin) -> Outcome<Template> {
   let path = if path.is_dir() {
      path.join(TEMPLATE_FILE)
   } else {
      path.to_path_buf()
   };
   let data = match json::load(&path) {
      Ok(data) => data,
      Err(problem) => refuse!("cannot read {}: {problem}", path.display()),
   };
   let folder = path.parent().unwrap_or(Path::new("")).to_path_buf();
   let is_there = |file: &str| folder.join(file).is_file();
   let mut template = read(
      &data,
      &path.display().to_string(),
      &folder.display().to_string(),
      origin,
      &is_there,
   )?;
   template.folder = Some(folder.canonicalize().unwrap_or(folder));
   Ok(template)
}

fn built_in() -> Outcome<Template> {
   let is_there = |file: &str| blank_file(file).is_some();
   read(
      &json::parse(BLANK_MANIFEST)?,
      TEMPLATE_FILE,
      "blank",
      Origin::BuiltIn,
      &is_there,
   )
}

fn is_template_id(id: &str) -> bool {
   id.starts_with(|c: char| c.is_ascii_lowercase())
      && id
         .chars()
         .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c))
}

fn sorted(mut words: Vec<&str>) -> String {
   words.sort_unstable();
   words.join(", ")
}

/// Reads a template's manifest. The place names it in messages.
fn read(
   data: &Json,
   place: &str,
   folder: &str,
   origin: Origin,
   is_there: &dyn Fn(&str) -> bool,
) -> Outcome<Template> {
   let null = Json::Null;
   let shown = |key: &str| repr(data.get(key).unwrap_or(&null));
   let Some(entries) = data.as_object().filter(|_| data.text("schema") == Some(SCHEMA)) else {
      refuse!("{place}: not a template (schema {SCHEMA})");
   };
   let extra: Vec<&str> = entries
      .keys()
      .map(String::as_str)
      .filter(|key| !KEYS.contains(key))
      .collect();

   if !extra.is_empty() {
      refuse!(
         "{place}: unknown key(s) {} (keys: {})",
         sorted(extra),
         KEYS.join(", ")
      );
   }

   let Some(id) = data.text("id").filter(|id| is_template_id(id)) else {
      refuse!(
         "{place}: id is a lower-case word (letters, digits, - and _), got {}",
         shown("id")
      );
   };
   let Some(name) = data.text("name").map(str::trim).filter(|name| !name.is_empty()) else {
      refuse!("{place}: name is a text");
   };
   let description = match data.get("description") {
      None => "",
      Some(Json::Text(text)) => text,
      Some(_) => refuse!("{place}: description is a text"),
   };
   let version = match data.get("version") {
      Some(Json::Integer(version)) if *version >= FIRST_VERSION => *version,
      _ => refuse!(
         "{place}: version is a whole number from {FIRST_VERSION}, got {}",
         shown("version")
      ),
   };
   let Some(given) = data
      .get("parts")
      .and_then(Json::as_object)
      .filter(|parts| !parts.is_empty())
   else {
      refuse!("{place}: parts maps {} to lists of files", PARTS.join(", "));
   };
   let unknown: Vec<&str> = given
      .keys()
      .map(String::as_str)
      .filter(|part| !PARTS.contains(part))
      .collect();

   if !unknown.is_empty() {
      refuse!(
         "{place}: unknown part(s) {} (parts: {})",
         sorted(unknown),
         PARTS.join(", ")
      );
   }

   let mut parts: Vec<(&'static str, Vec<String>)> = Vec::new();

   for part in PARTS {
      let Some(files) = given.get(part) else {
         continue;
      };
      let Some(files) = files.as_array().filter(|files| !files.is_empty()) else {
         refuse!("{place}: parts.{part} lists at least one file");
      };
      let mut names: Vec<String> = Vec::new();

      for file in files {
         let file = relative_file(file, &format!("{place}: parts.{part}"))?;
         let seen = parts.iter().flat_map(|(_, files)| files).chain(&names);

         if seen.into_iter().any(|own| own == file) {
            refuse!("{place}: {file} is listed twice");
         }

         if !is_there(file) {
            refuse!("{place}: parts.{part} names {file}, which is not in {folder}");
         }

         names.push(file.to_string());
      }

      parts.push((part, names));
   }

   Ok(Template {
      id: id.to_string(),
      name: name.to_string(),
      description: description.to_string(),
      version,
      folder: None,
      origin,
      parts,
   })
}

fn relative_file<'a>(value: &'a Json, place: &str) -> Outcome<&'a str> {
   let Some(file) = value
      .as_text()
      .filter(|file| !file.is_empty() && !file.contains('\\'))
   else {
      refuse!(
         "{place}: a file is a relative path written with \"/\" (got {})",
         repr(value)
      );
   };
   // "a//b", "./a" and "a/" are other ways to write a path.
   let is_plain = file == "." || file.split('/').all(|part| !matches!(part, "" | "." | ".."));

   if !is_plain {
      refuse!(
         "{place}: {} must be a plain relative path inside the template folder",
         repr_text(file)
      );
   }

   Ok(file)
}

/// The templates found, and why others are left out.
#[derive(Default)]
pub struct Found {
   /// The templates; an id counts once.
   pub templates: Vec<Template>,
   /// What is wrong with others.
   pub problems: Vec<String>,
}

impl Found {
   fn take(&mut self, template: Outcome<Template>) {
      let template = match template {
         Ok(template) => template,
         Err(problem) => return self.problems.push(problem.to_string()),
      };

      if let Some(first) = self.templates.iter().find(|own| own.id == template.id) {
         let folder = template.folder.unwrap_or_default();
         self.problems.push(format!(
            "template {} of {} is left out: {} has that id",
            repr_text(&template.id),
            folder.display(),
            first.label()
         ));
         return;
      }

      self.templates.push(template);
   }

   fn take_folder(&mut self, folder: &Path, origin: &Origin) {
      let Ok(children) = fs::read_dir(folder) else {
         return;
      };
      let mut manifests: Vec<PathBuf> = children
         .flatten()
         .map(|child| child.path().join(TEMPLATE_FILE))
         .filter(|manifest| manifest.exists())
         .collect();
      manifests.sort();

      for manifest in manifests {
         self.take(load(&manifest, origin.clone()));
      }
   }
}

/// Finds every template. Plugins give theirs as the plugin's name and the template's folder.
pub fn discover(of_plugins: &[(String, PathBuf)]) -> Found {
   let mut found = Found::default();
   let own = engine::editor_data(BUILT_IN_TEMPLATES)
      .ok()
      .filter(|folder| folder.is_dir());

   match own {
      Some(folder) => found.take_folder(&folder, &Origin::BuiltIn),
      None => found.take(built_in()),
   }

   match engine::root() {
      Ok(engine) => found.take_folder(&engine.join(ENGINE_SAMPLES), &Origin::Engine),
      Err(problem) => found.problems.push(problem.to_string()),
   }

   if let Some(reference) = reference_rules() {
      found.take_folder(&reference.join(REFERENCE_TEMPLATES), &Origin::Reference);
   }

   for (plugin, folder) in of_plugins {
      match load(folder, Origin::Plugin(plugin.clone())) {
         Ok(template) => found.take(Ok(template)),
         Err(problem) => found.problems.push(format!("plugin {plugin}: {problem}")),
      }
   }

   found
}

/// The template with an id or a name.
pub fn find(name: &str, of_plugins: &[(String, PathBuf)]) -> Outcome<Template> {
   let templates = discover(of_plugins).templates;
   let is_named =
      |template: &&Template| template.id == name || template.name.to_lowercase() == name.to_lowercase();

   match templates.iter().find(is_named) {
      Some(template) => Ok(template.clone()),
      None => {
         let ids: Vec<&str> = templates.iter().map(|template| template.id.as_str()).collect();
         let ids = if ids.is_empty() {
            "none".to_string()
         } else {
            ids.join(", ")
         };
         refuse!("no template {} (templates: {ids})", repr_text(name))
      }
   }
}

/// The reference repository's rules folder, when it is there.
pub(super) fn reference_rules() -> Option<PathBuf> {
   let named = env::var_os(REFERENCE_VARIABLE)
      .filter(|named| !named.is_empty())
      .map(PathBuf::from);
   let beside = engine::toolkit()
      .map(|toolkit| beside_toolkit(&toolkit))
      .unwrap_or_default();
   named
      .into_iter()
      .chain(beside)
      .find(|folder| folder.join(REFERENCE_TEMPLATES).is_dir())
      .map(|folder| folder.canonicalize().unwrap_or(folder))
}

/// Where the reference repository can be beside a toolkit: a copy with the toolkit's own work number comes first.
fn beside_toolkit(toolkit: &Path) -> Vec<PathBuf> {
   let name_of = |folder: &Path| {
      folder
         .file_name()
         .unwrap_or_default()
         .to_string_lossy()
         .into_owned()
   };
   let umbrella = toolkit
      .parent()
      .filter(|parent| name_of(parent).starts_with(UMBRELLA_REPOSITORY));
   let copy = umbrella.unwrap_or(toolkit);
   let name = name_of(copy);
   let own = name
      .rfind(WORK_SUFFIX)
      .map(|at| &name[at..])
      .filter(|end| end[WORK_SUFFIX.len()..].chars().all(|c| c.is_ascii_digit()));
   let workspace = copy.parent().unwrap_or(Path::new(""));
   own.into_iter()
      .chain([WORK_SUFFIX, ""])
      .map(|suffix| {
         workspace
            .join(format!("{REFERENCE_REPOSITORY}{suffix}"))
            .join(REFERENCE_RULES)
      })
      .collect()
}

//! Sample games: the engine's sample programs, copied into a folder of the user's as games of their own.
//!
//! A sample is an app of the engine with a sample.json (capsule.sample/1) in its folder. The engine builds it where it
//! is, so it may read data the engine shares between its programs; a copy gets that data too, and its manifests' paths
//! then lead to the copies. A finished copy leads nowhere outside its folder.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::PROJECT_FILE;
use super::exclusion::{EFFECT_LISTS, EXCLUDE_KEY, LAYOUT as MANIFEST_LAYOUT};
use super::new_game::{is_taken, make_folder};
use crate::assets::starter_scene;
use crate::battle::data_templates::{self, Origin, Template};
use crate::compilers::manifest_paths::{is_absolute, relative_to_folder, resolved};
use crate::engine;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{self, Json, Layout, repr, repr_text};
use crate::refuse;

/// The schema of a sample's manifest.
const SCHEMA: &str = "capsule.sample/1";

/// A sample's manifest, which copies do not get.
const SAMPLE_FILE: &str = "sample.json";

/// The engine's folder of programs.
const ENGINE_APPS: &str = "apps";

/// The keys of a sample's manifest.
const KEYS: [&str; 7] = [
   "schema",
   "id",
   "name",
   "description",
   "version",
   "shared",
   "editor",
];

/// The first version a sample can have.
const FIRST_VERSION: i64 = 1;

/// The engine libraries that any game can link.
const GAME_LIBRARIES: [&str; 2] = ["test_kit", "battle_kit"];

/// Endings of the sources whose included files are looked at.
const SOURCE_ENDINGS: [&str; 6] = ["c", "cc", "cpp", "h", "hpp", "inc"];

/// Folders that are never copied: what builds and tools make.
const SKIPPED_FOLDERS: [&str; 3] = ["build", "__pycache__", ".git"];

/// The longest text that can be a path, in characters.
const LONGEST_PATH: usize = 260;

/// A folder the engine shares with a sample.
#[derive(Clone, Debug)]
pub struct Shared {
   /// Its files, as a template.
   template: Template,
   /// Where a copy keeps it, from the game folder.
   to: String,
}

/// A sample game.
#[derive(Clone, Debug)]
pub struct Sample {
   /// Its word: the folder's name.
   pub id: String,
   /// Its shown name.
   pub name: String,
   /// What it shows, in one line.
   pub description: String,
   /// Its version, which copies note.
   pub version: i64,
   /// Its folder in the engine.
   pub folder: PathBuf,
   shared: Vec<Shared>,
}

impl Sample {
   /// The name with the id and version.
   pub fn label(&self) -> String {
      format!("{} ({}, version {})", self.name, self.id, self.version)
   }

   /// Where a copy keeps what the engine shares with the sample, from the game folder.
   pub fn shared_places(&self) -> Vec<&str> {
      self.shared.iter().map(|shared| shared.to.as_str()).collect()
   }
}

fn failed(problem: &std::io::Error, path: &Path) -> StudioError {
   StudioError::new(system_message(problem, path))
}

fn climbs(path: &str) -> bool {
   path.split('/').any(|part| part == "..")
}

/// Whether a text is a relative path as manifests write them.
fn is_relative(text: &str) -> bool {
   !text.is_empty()
      && !text.contains(['\\', '\n', ':'])
      && !text.starts_with('/')
      && (text.len() <= LONGEST_PATH || text.chars().count() <= LONGEST_PATH)
}

fn read_shared(entry: &Json, folder: &Path, place: &str) -> Outcome<Shared> {
   let (Some(2), Some(from), Some(to)) = (
      entry.as_object().map(|entry| entry.len()),
      entry.get("from"),
      entry.get("to"),
   ) else {
      refuse!("{place}: a shared entry is {{\"from\": FOLDER, \"to\": FOLDER}}");
   };
   let Some(source) = from.as_text().filter(|path| is_relative(path)) else {
      refuse!(
         "{place}: from is a relative folder written with \"/\" (got {})",
         repr(from)
      );
   };
   let is_plain = |path: &str| path == "." || path.split('/').all(|part| !matches!(part, "" | "." | ".."));
   let Some(target) = to.as_text().filter(|path| is_relative(path) && is_plain(path)) else {
      refuse!(
         "{place}: to is a plain relative folder inside the copy (got {})",
         repr(to)
      );
   };

   if folder.join(target).exists() {
      refuse!(
         "{place}: to {} is taken by the sample's own files",
         repr_text(target)
      );
   }

   Ok(Shared {
      template: data_templates::load(&resolved(&folder.join(source)), Origin::Engine)?,
      to: target.to_string(),
   })
}

fn is_sample_id(id: &str) -> bool {
   id.starts_with(|c: char| c.is_ascii_lowercase())
      && id
         .chars()
         .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Reads a sample from its manifest.
fn load(path: &Path) -> Outcome<Sample> {
   let place = path.display();
   let data =
      json::load(path).map_err(|problem| StudioError::new(format!("cannot read {place}: {problem}")))?;
   let null = Json::Null;
   let shown = |key: &str| repr(data.get(key).unwrap_or(&null));
   let Some(entries) = data.as_object().filter(|_| data.text("schema") == Some(SCHEMA)) else {
      refuse!("{place}: not a sample (schema {SCHEMA})");
   };
   let mut extra: Vec<&str> = entries
      .keys()
      .map(String::as_str)
      .filter(|key| !KEYS.contains(key))
      .collect();
   extra.sort_unstable();

   if !extra.is_empty() {
      refuse!(
         "{place}: unknown key(s) {} (keys: {})",
         extra.join(", "),
         KEYS.join(", ")
      );
   }

   let folder = resolved(path.parent().unwrap_or(Path::new("")));
   let folder_name = folder
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned();
   let Some(id) = data
      .text("id")
      .filter(|id| is_sample_id(id) && *id == folder_name)
   else {
      refuse!(
         "{place}: id is the app folder's name ({folder_name}), got {}",
         shown("id")
      );
   };
   let Some(name) = data.text("name").map(str::trim).filter(|name| !name.is_empty()) else {
      refuse!("{place}: name is a text");
   };
   let description = match data.get("description") {
      None => "",
      Some(Json::Text(text)) if !text.contains('\n') => text,
      Some(_) => refuse!("{place}: description is one line of text"),
   };
   let version = match data.get("version") {
      Some(Json::Integer(version)) if *version >= FIRST_VERSION => *version,
      _ => refuse!(
         "{place}: version is a whole number from {FIRST_VERSION}, got {}",
         shown("version")
      ),
   };

   if !folder.join(PROJECT_FILE).is_file() {
      refuse!("{place}: the sample's folder has no {PROJECT_FILE}");
   }

   let shared = match data.get("shared") {
      None => &[][..],
      Some(Json::Array(shared)) => shared,
      Some(_) => refuse!("{place}: shared is a list of {{\"from\", \"to\"}} entries"),
   };
   let shared = shared
      .iter()
      .enumerate()
      .map(|(i, entry)| read_shared(entry, &folder, &format!("{place}: shared[{i}]")))
      .collect::<Outcome<Vec<_>>>()?;
   Ok(Sample {
      id: id.to_string(),
      name: name.to_string(),
      description: description.trim().to_string(),
      version,
      shared,
      folder,
   })
}

/// The engine's samples by id, and what is wrong with others.
pub fn discover() -> (Vec<Sample>, Vec<String>) {
   let apps = match engine::root() {
      Ok(engine) => engine.join(ENGINE_APPS),
      Err(missing) => return (Vec::new(), vec![missing.to_string()]),
   };
   let folders = fs::read_dir(apps).into_iter().flatten().flatten();
   let mut manifests: Vec<PathBuf> = folders
      .map(|folder| folder.path().join(SAMPLE_FILE))
      .filter(|manifest| manifest.exists())
      .collect();
   manifests.sort();
   let (mut samples, mut problems) = (Vec::new(), Vec::new());

   for manifest in manifests {
      match load(&manifest) {
         Ok(sample) => samples.push(sample),
         Err(problem) => problems.push(problem.to_string()),
      }
   }

   (samples, problems)
}

/// The sample with an id or a name.
pub fn find(name: &str) -> Outcome<Sample> {
   let (samples, problems) = discover();
   let is_named = |sample: &&Sample| sample.id == name || sample.name.to_lowercase() == name.to_lowercase();

   if let Some(sample) = samples.iter().find(is_named) {
      return Ok(sample.clone());
   }

   let ids: Vec<&str> = samples.iter().map(|sample| sample.id.as_str()).collect();
   let ids = if ids.is_empty() {
      "none".to_string()
   } else {
      ids.join(", ")
   };
   let trouble = if problems.is_empty() {
      String::new()
   } else {
      format!("; {}", problems.join("; "))
   };
   refuse!("no sample {} (samples: {ids}){trouble}", repr_text(name))
}

/// The folder a copy goes into: new or empty, and not among the engine's files or the program's own.
pub fn check_destination(folder: &Path) -> Outcome<PathBuf> {
   let destination = resolved(folder);
   let guarded = engine::own_folders().into_iter().chain(engine::root().ok());

   for guarded in guarded.map(|folder| resolved(&folder)) {
      if destination.starts_with(&guarded) {
         refuse!(
            "{} is inside {}, the engine's or the Studio's own files: copy the sample into a folder of your own (for \
             example in your home folder)",
            destination.display(),
            guarded.display()
         );
      }
   }

   if is_taken(&destination) {
      refuse!(
         "{} is not an empty folder: a sample is copied into a new folder",
         destination.display()
      );
   }

   Ok(destination)
}

/// Every file in a folder and below it, from the folder and sorted. What builds and tools make is left out.
fn files_in(folder: &Path) -> Vec<PathBuf> {
   fn collect(folder: &Path, below: &Path, files: &mut Vec<PathBuf>) {
      for entry in fs::read_dir(folder.join(below)).into_iter().flatten().flatten() {
         let name = entry.file_name();

         if SKIPPED_FOLDERS.iter().any(|skipped| name == *skipped) {
            continue;
         }

         let path = below.join(name);

         if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect(folder, &path, files);
         } else if folder.join(&path).is_file() {
            files.push(path);
         }
      }
   }

   let mut files = Vec::new();
   collect(folder, Path::new(""), &mut files);
   files.sort();
   files
}

/// The folder a manifest's paths count from: the game's for its project manifest, else the manifest's own.
fn base_of(game: &Path, file: &Path) -> PathBuf {
   if file == Path::new(PROJECT_FILE) {
      return game.to_path_buf();
   }

   game.join(file.parent().unwrap_or(Path::new("")))
}

/// Gives every text in a value to a function that may replace it. Tells whether one was replaced.
fn change_texts(value: &mut Json, change: &mut impl FnMut(&str) -> Option<String>) -> bool {
   match value {
      Json::Text(text) => {
         let new = change(text).filter(|new| new != text);
         let is_changed = new.is_some();
         *text = new.unwrap_or_else(|| std::mem::take(text));
         is_changed
      }
      Json::Array(values) => {
         values
            .iter_mut()
            .filter_map(|value| change_texts(value, change).then_some(()))
            .count()
            > 0
      }
      Json::Object(entries) => {
         entries
            .values_mut()
            .filter_map(|value| change_texts(value, change).then_some(()))
            .count()
            > 0
      }
      _ => false,
   }
}

/// A manifest with the layout it is written in.
fn load_with_layout(path: &Path) -> Outcome<(Json, Option<Layout>)> {
   let text = fs::read_to_string(path).map_err(|problem| failed(&problem, path))?;
   let data = json::parse(&text)?;
   let layout = Layout::detect(&text, &data);
   Ok((data, layout))
}

/// Points a copied manifest's paths into shared folders at their copies.
fn follow_shared(game: &Path, file: &Path, moved: &HashMap<PathBuf, PathBuf>, sample: &Path) -> Outcome<()> {
   let path = game.join(file);
   let (mut data, layout) = load_with_layout(&path)?;
   let (origin, base) = (base_of(sample, file), base_of(game, file));
   let mut change = |text: &str| {
      // Only a path that climbs can leave the sample.
      let copy = (is_relative(text) && climbs(text)).then(|| moved.get(&resolved(&origin.join(text))))??;
      Some(relative_to_folder(&resolved(copy), &base))
   };

   if change_texts(&mut data, &mut change) {
      json::save_as(&path, &data, layout)?;
   }

   Ok(())
}

/// Gives a copy its name, and notes the sample in its project manifest.
fn rename(project: &Path, sample: &Sample, name: &str) -> Outcome<()> {
   let (mut data, layout) = load_with_layout(project)?;
   data.set("name", starter_scene::build_name(name));

   if let Some(rom) = data.get_mut("rom").filter(|rom| rom.as_object().is_some()) {
      rom.set("title", starter_scene::rom_title(name));
      rom.set("code", starter_scene::ROM_CODE);
   }

   let mut editor = data
      .get("editor")
      .filter(|editor| editor.as_object().is_some())
      .cloned()
      .unwrap_or_else(|| Json::object([]));
   let from = [
      ("id", sample.id.as_str().into()),
      ("version", sample.version.into()),
   ];
   editor.set("sample", Json::object(from));
   data.set("editor", editor);
   json::save_as(project, &data, layout)
}

/// Takes the effect items out of a copy's exclusion manifest: a sample's logic uses few of them and a game grows its
/// own, which a left-out item would refuse at the next build. Its modules and script commands stay left out.
fn open_effect_items(game: &Path, project: &Path) -> Outcome<()> {
   let named = json::load(project)?;
   let Some(path) = named.text(EXCLUDE_KEY).map(|path| game.join(path)) else {
      return Ok(());
   };

   if !path.is_file() {
      return Ok(());
   }

   let mut manifest =
      json::load(&path).map_err(|problem| StudioError::new(format!("{}: {problem}", path.display())))?;
   let lists = EFFECT_LISTS.map(|list| list.key);
   let given: Vec<&str> = lists
      .into_iter()
      .filter(|list| manifest.get(list).is_some_and(Json::is_true))
      .collect();

   if given.is_empty() {
      return Ok(());
   }

   for list in given {
      manifest.set(list, Json::array([] as [Json; 0]));
   }

   json::save_as(&path, &manifest, Some(MANIFEST_LAYOUT))
}

/// Copies a sample into a new folder as a game of its own and gives its project manifest. Its name is the folder's
/// when none is given.
pub fn copy(sample: &Sample, folder: &Path, name: Option<&str>) -> Outcome<PathBuf> {
   let game = check_destination(folder)?;
   let mut files = files_in(&sample.folder);
   files.retain(|file| file != Path::new(SAMPLE_FILE));

   for file in &files {
      let (source, target) = (sample.folder.join(file), game.join(file));
      make_folder(target.parent().unwrap_or(&game))?;
      let content = fs::read(&source).map_err(|problem| failed(&problem, &source))?;
      fs::write(&target, content).map_err(|problem| failed(&problem, &target))?;
   }

   let mut moved = HashMap::new();

   for shared in &sample.shared {
      let copies = shared.template.apply(&game.join(&shared.to), None)?;
      let origin = shared.template.folder.clone().unwrap_or_default();

      for (file, copy) in shared.template.files(None)?.into_iter().zip(copies) {
         moved.insert(resolved(&origin.join(file)), copy);
      }
   }

   for file in files
      .iter()
      .filter(|file| file.extension().is_some_and(|ending| ending == "json"))
   {
      follow_shared(&game, file, &moved, &sample.folder)?;
   }

   let project = game.join(PROJECT_FILE);
   let own_name = game.file_name().unwrap_or_default().to_string_lossy();
   rename(
      &project,
      sample,
      name.filter(|name| !name.is_empty()).unwrap_or(&own_name),
   )?;
   open_effect_items(&game, &project)?;
   let problems = outside_paths(&game);

   if !problems.is_empty() {
      refuse!(
         "the copy of {} in {} still leads out of its folder: {}",
         sample.id,
         game.display(),
         problems.join("; ")
      );
   }

   Ok(project)
}

// -- checking ---------------------------------------------------------------------------------------------------------

/// The files a C or C++ source includes in quotes.
fn included(text: &str) -> impl Iterator<Item = &str> {
   text.lines().filter_map(|line| {
      let word = line.trim_start().strip_prefix('#')?.trim_start();
      let rest = word.strip_prefix("include")?;
      let name = rest
         .trim_start()
         .strip_prefix('"')
         .filter(|_| rest.starts_with(char::is_whitespace))?;
      name
         .split_once('"')
         .map(|(name, _)| name)
         .filter(|name| !name.is_empty())
   })
}

/// What ties a game's folder to files outside it: manifests' paths and included files that lead out, and libraries
/// that not every game can link.
pub fn outside_paths(folder: &Path) -> Vec<String> {
   let game = resolved(folder);
   let leaves = |base: &Path, path: &str| climbs(path) && !resolved(&base.join(path)).starts_with(&game);
   let mut problems = Vec::new();

   for file in files_in(&game) {
      let shown = file.to_string_lossy();
      let path = game.join(&file);
      let ending = file.extension().unwrap_or_default();

      if ending == "json" {
         let mut data = match json::load_any(&path) {
            Ok(data) => data,
            Err(problem) => {
               problems.push(format!("{shown}: cannot read it ({problem})"));
               continue;
            }
         };
         let base = base_of(&game, &file);
         change_texts(&mut data, &mut |text| {
            let is_short = text.chars().count() <= LONGEST_PATH;
            let is_elsewhere = is_short && is_absolute(text) && Path::new(text).exists();

            if is_elsewhere || (is_relative(text) && leaves(&base, text)) {
               problems.push(format!("{shown}: {text} leads out of the game folder"));
            }

            None
         });
      } else if SOURCE_ENDINGS.iter().any(|known| ending == *known) {
         let text = fs::read(&path).unwrap_or_default();
         let base = path.parent().unwrap_or(&game);

         for name in included(&String::from_utf8_lossy(&text)).filter(|name| leaves(base, name)) {
            problems.push(format!(
               "{shown}: #include \"{name}\" leads out of the game folder"
            ));
         }
      }
   }

   let Ok(project) = json::load_any(&game.join(PROJECT_FILE)) else {
      problems.push(format!("{PROJECT_FILE}: missing or unreadable"));
      return problems;
   };
   let libraries = match project.get("libraries") {
      None => Vec::new(),
      Some(Json::Array(libraries)) => libraries.clone(),
      Some(library) => vec![library.clone()],
   };

   for library in libraries {
      if !library
         .as_text()
         .is_some_and(|name| GAME_LIBRARIES.contains(&name))
      {
         problems.push(format!(
            "{PROJECT_FILE}: library {} is not one the engine links for any game ({})",
            repr(&library),
            GAME_LIBRARIES.join(", ")
         ));
      }
   }

   problems
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn finds_included_files() {
      let text = "#include \"../a.h\"\n  # include  \"b.h\" // c\n#include <c.h>\n#include\"d.h\"\n";
      assert_eq!(included(text).collect::<Vec<_>>(), ["../a.h", "b.h"]);
   }
}

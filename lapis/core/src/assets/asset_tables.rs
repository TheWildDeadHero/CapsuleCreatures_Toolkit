//! The files a manifest is made of: the manifests it includes, its text tables with their languages, and its fonts.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use crate::compilers::assets::includes::{TEXT_TABLE_SCHEMA, choose_language, expand};
use crate::compilers::assets::table_text::FitReport;
use crate::compilers::assets::{AssetSources, compile_manifest};
use crate::compilers::field_placeholders::FieldPlaceholders;
use crate::compilers::font_compiler::system_message;
use crate::compilers::manifest_paths::{is_absolute, relative_to_folder, resolved};
use crate::compilers::text_encoder::CodePage;
use crate::documents::{ASSETS_SCHEMA, DocumentRef};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, plain, repr_text};
use crate::refuse;

/// The lists of files a manifest has, and the schema of each one's files.
pub const FILE_LISTS: [(&str, &str); 2] = [("includes", ASSETS_SCHEMA), ("text_tables", TEXT_TABLE_SCHEMA)];
/// The settings that choose a build's language.
pub const LANGUAGE_KEYS: [&str; 2] = ["language", "fallback_language"];
/// The language of tables that every build takes.
pub const EVERY_LANGUAGE: &str = "";

/// Text tables that are open, by their full path.
pub type OpenTables = IndexMap<PathBuf, DocumentRef>;

fn schema_of_list(list: &str) -> Outcome<&'static str> {
   match FILE_LISTS.iter().find(|(name, _)| *name == list) {
      Some((_, schema)) => Ok(schema),
      None => refuse!("{} is not one of includes, text_tables", repr_text(list)),
   }
}

/// Reads JSON; the message of a failure is only its reason.
pub fn read_json(path: &Path) -> Outcome<Json> {
   let bytes = std::fs::read(path).map_err(|e| StudioError::new(system_message(&e, path)))?;

   match String::from_utf8(bytes) {
      Ok(text) => json::parse(&text),
      Err(_) => refuse!("not UTF-8 text"),
   }
}

/// The files of one of the manifest's lists.
pub fn entries(manifest: &Json, list: &str) -> Vec<String> {
   manifest.entries(list).iter().map(plain).collect()
}

/// Adds a file to a list, checked with everything it brings. Gives the path as the manifest writes it.
pub fn add_entry(manifest: &mut Json, file: &Path, list: &str, path: &str) -> Outcome<String> {
   let schema = schema_of_list(list)?;
   let folder = file.parent().unwrap_or(Path::new("."));
   let relative = if is_absolute(path) {
      relative_to_folder(&resolved(Path::new(path)), folder)
   } else {
      posix(path)
   };
   let mut have = entries(manifest, list);

   if have.contains(&relative) {
      refuse!("{relative} is in {list} already");
   }

   let full = folder.join(&relative);
   let data = read_json(&full).and_then(|data| match data.as_object() {
      Some(_) => Ok(data),
      None => refuse!("not an object"),
   });
   let data = data.map_err(|problem| StudioError::new(format!("cannot read {relative}: {problem}")))?;

   if data.text("schema") != Some(schema) {
      refuse!("{relative} is not a {schema} file");
   }

   if list == "includes" && reaches(&resolved(&full), &resolved(file), &mut HashSet::new()) {
      refuse!("includes: {relative} includes this manifest (a cycle)");
   }

   have.push(relative.clone());
   manifest.set(list, Json::array(have));
   expand(manifest, folder)?;
   Ok(relative)
}

/// A relative path as Python's `Path(...).as_posix()` writes it: without "." and doubled separators.
pub fn posix(path: &str) -> String {
   let parts: Vec<&str> = path
      .split('/')
      .filter(|part| !part.is_empty() && *part != ".")
      .collect();
   let root = if path.starts_with('/') { "/" } else { "" };

   if parts.is_empty() && root.is_empty() {
      ".".to_string()
   } else {
      format!("{root}{}", parts.join("/"))
   }
}

fn reaches(path: &Path, target: &Path, seen: &mut HashSet<PathBuf>) -> bool {
   if path == target {
      return true;
   }

   if !seen.insert(path.to_path_buf()) {
      return false;
   }

   let folder = path.parent().unwrap_or(Path::new("."));
   let data = read_json(path).unwrap_or_default();
   let mut included = entries(&data, "includes").into_iter();
   included.any(|entry| reaches(&resolved(&folder.join(entry)), target, seen))
}

/// Takes a file off a list.
pub fn remove_entry(manifest: &mut Json, list: &str, path: &str) -> Outcome<()> {
   let mut have = entries(manifest, list);
   let place = place_in(&have, list, path)?;
   have.remove(place);

   if have.is_empty() {
      manifest.remove(list);
   } else {
      manifest.set(list, Json::array(have));
   }

   Ok(())
}

/// Moves a file up or down in a list.
pub fn move_entry(manifest: &mut Json, list: &str, path: &str, distance: i64) -> Outcome<()> {
   let mut have = entries(manifest, list);
   let place = place_in(&have, list, path)?;
   let target = (place as i64 + distance).clamp(0, have.len() as i64 - 1) as usize;
   let entry = have.remove(place);
   have.insert(target, entry);
   manifest.set(list, Json::array(have));
   Ok(())
}

fn place_in(have: &[String], list: &str, path: &str) -> Outcome<usize> {
   schema_of_list(list)?;

   match have.iter().position(|entry| entry == path) {
      Some(place) => Ok(place),
      None => refuse!("{path} is not in {list}"),
   }
}

/// A text table a manifest uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableRef {
   /// Its file.
   pub path: PathBuf,
   /// Its path from the manifest.
   pub label: String,
   /// Its language, or nothing.
   pub language: String,
   /// The manifest that lists it.
   pub owner: PathBuf,
   /// Whether a manifest lists it; the others are translations found beside one.
   pub is_listed: bool,
}

/// The text tables of a manifest and of the ones it includes.
pub fn tables(manifest: &Json, file: &Path) -> Vec<TableRef> {
   let file = resolved(file);
   let folder = file.parent().unwrap_or(Path::new(".")).to_path_buf();
   let mut found = Vec::new();
   let mut seen = HashSet::from([file.clone()]);
   walk_tables(manifest, &file, &folder, &mut seen, &mut found);
   found
}

fn walk_tables(
   manifest: &Json,
   owner: &Path,
   base: &Path,
   seen: &mut HashSet<PathBuf>,
   found: &mut Vec<TableRef>,
) {
   let folder = owner.parent().unwrap_or(Path::new("."));

   for entry in entries(manifest, "text_tables") {
      let path = resolved(&folder.join(entry));
      let language = read_json(&path).unwrap_or_default().get("language").map(plain);
      found.push(TableRef {
         label: relative_to_folder(&path, base),
         path,
         language: language.unwrap_or_default(),
         owner: owner.to_path_buf(),
         is_listed: true,
      });
   }

   for entry in entries(manifest, "includes") {
      let path = resolved(&folder.join(entry));

      if !seen.insert(path.clone()) {
         continue;
      }

      if let Ok(inner) = read_json(&path) {
         walk_tables(&inner, &path, base, seen, found);
      }
   }
}

/// A table's other languages: files of the same name in the folders beside its own.
fn translations(table: &TableRef, base: &Path) -> Vec<TableRef> {
   let name = table.path.file_name().unwrap_or_default();
   let above = table.path.parent().and_then(Path::parent);
   let beside = above.and_then(|folder| std::fs::read_dir(folder).ok());
   let mut candidates: Vec<PathBuf> = beside
      .into_iter()
      .flatten()
      .flatten()
      .map(|entry| entry.path().join(name))
      .filter(|path| path.exists())
      .collect();
   candidates.sort();
   let mut found = Vec::new();

   for path in candidates.iter().map(|path| resolved(path)) {
      let Ok(data) = read_json(&path) else {
         continue;
      };
      let language = data.get("language").map(plain).unwrap_or_default();
      let is_other = path != table.path && !language.is_empty() && language != table.language;

      if is_other && data.text("schema") == Some(TEXT_TABLE_SCHEMA) {
         found.push(TableRef {
            label: relative_to_folder(&path, base),
            path,
            language,
            owner: table.owner.clone(),
            is_listed: false,
         });
      }
   }

   found
}

/// The text tables of a manifest, with their translations.
pub fn table_set(manifest: &Json, file: &Path) -> Vec<TableRef> {
   let listed = tables(manifest, file);
   let folder = file.parent().unwrap_or(Path::new("."));
   let mut all = listed.clone();

   for translation in listed.iter().flat_map(|table| translations(table, folder)) {
      if !all.iter().any(|known| known.path == translation.path) {
         all.push(translation);
      }
   }

   all
}

fn language_of(table: &DocumentRef) -> String {
   table
      .data()
      .get("language")
      .map_or_else(|| EVERY_LANGUAGE.to_string(), plain)
}

/// Every text's key, with the table that has it by language.
pub fn key_matrix(tables: &OpenTables) -> IndexMap<String, BTreeMap<String, PathBuf>> {
   let mut matrix: IndexMap<String, BTreeMap<String, PathBuf>> = IndexMap::new();

   for (path, table) in tables {
      let language = language_of(table);
      let data = table.data();
      let texts = data.get("texts").and_then(Json::as_object);

      for key in texts.into_iter().flatten().map(|(key, _)| key) {
         matrix
            .entry(key.clone())
            .or_default()
            .insert(language.clone(), path.clone());
      }
   }

   matrix
}

/// The languages of open tables, without the tables every build takes.
pub fn table_languages(tables: &OpenTables) -> Vec<String> {
   let mut languages: Vec<String> = tables.values().map(language_of).collect();
   languages.retain(|language| language != EVERY_LANGUAGE);
   languages.sort_unstable();
   languages.dedup();
   languages
}

/// The keys each language lacks.
pub fn missing_translations(tables: &OpenTables) -> IndexMap<String, Vec<String>> {
   let matrix = key_matrix(tables);
   let mut found = IndexMap::new();

   for language in table_languages(tables) {
      let is_missing =
         |by: &BTreeMap<String, PathBuf>| !by.contains_key(&language) && !by.contains_key(EVERY_LANGUAGE);
      let mut missing: Vec<String> = matrix
         .iter()
         .filter(|(_, by)| is_missing(by))
         .map(|(key, _)| key.clone())
         .collect();
      missing.sort_unstable();

      if !missing.is_empty() {
         found.insert(language, missing);
      }
   }

   found
}

/// The keys a language takes from the fallback language.
pub fn fallback_keys(tables: &OpenTables, language: &str, fallback: Option<&str>) -> Vec<String> {
   let Some(fallback) = fallback.filter(|fallback| !fallback.is_empty() && *fallback != language) else {
      return Vec::new();
   };
   let matrix = key_matrix(tables).into_iter().filter(|(_, by)| {
      by.contains_key(fallback) && !by.contains_key(language) && !by.contains_key(EVERY_LANGUAGE)
   });
   let mut keys: Vec<String> = matrix.map(|(key, _)| key).collect();
   keys.sort_unstable();
   keys
}

/// One of the manifest's language settings.
pub fn language_setting<'a>(manifest: &'a Json, key: &str) -> Outcome<Option<&'a str>> {
   if !LANGUAGE_KEYS.contains(&key) {
      refuse!("{} is not one of {}", repr_text(key), LANGUAGE_KEYS.join(", "));
   }

   Ok(manifest.text(key).filter(|language| !language.is_empty()))
}

/// The languages of the texts of a manifest's tables, one entry per text. Open tables count as they are now.
fn text_languages(manifest: &Json, file: &Path, open: &OpenTables) -> Vec<String> {
   let mut found = Vec::new();

   for table in tables(manifest, file) {
      let data = match open.get(&table.path) {
         Some(document) => document.data().clone(),
         None => read_json(&table.path).unwrap_or_default(),
      };
      let count = data
         .get("texts")
         .and_then(Json::as_object)
         .map_or(0, |texts| texts.len());

      if let Some(language) = data.given("language").filter(|_| count > 0) {
         found.push(plain(language));
      }
   }

   found
}

/// The languages a manifest's tables have texts in.
pub fn languages(manifest: &Json, file: &Path, open: &OpenTables) -> Vec<String> {
   let mut languages = text_languages(manifest, file, open);
   languages.sort_unstable();
   languages.dedup();
   languages
}

/// What is wrong with the choice of a build's language; nothing when a build can take it.
pub fn language_problem(
   manifest: &Json,
   file: &Path,
   language: Option<&str>,
   open: &OpenTables,
) -> Option<String> {
   let found = text_languages(manifest, file, open);
   choose_language(found, manifest, language)
      .err()
      .map(|problem| problem.message().to_string())
}

/// The language a build takes; nothing when it cannot take one.
pub fn build_language(
   manifest: &Json,
   file: &Path,
   language: Option<&str>,
   open: &OpenTables,
) -> Option<String> {
   let known = languages(manifest, file, open);
   let asked = language
      .filter(|language| !language.is_empty())
      .or_else(|| language_setting(manifest, "language").ok().flatten());

   match (asked, known.as_slice()) {
      (None, [only]) => Some(only.clone()),
      (asked, known) => known
         .iter()
         .find(|language| Some(language.as_str()) == asked)
         .cloned(),
   }
}

/// Sets or removes one of the manifest's language settings.
pub fn set_language(
   manifest: &mut Json,
   file: &Path,
   key: &str,
   value: Option<&str>,
   open: &OpenTables,
) -> Outcome<()> {
   language_setting(manifest, key)?;
   let Some(value) = value.filter(|value| !value.is_empty()) else {
      manifest.remove(key);
      return Ok(());
   };
   let mut wanted = manifest.clone();
   wanted.set(key, value);

   if let Some(problem) = language_problem(&wanted, file, None, open) {
      refuse!("{problem}");
   }

   *manifest = wanted;
   Ok(())
}

/// The font files a manifest reaches: its font assets by key, then the tables' own ones.
pub fn fonts(manifest: &Json, file: &Path) -> Vec<(String, PathBuf)> {
   let folder = file.parent().unwrap_or(Path::new("."));
   let mut found: Vec<(String, PathBuf)> = Vec::new();
   let mut add = |label: String, path: PathBuf| {
      if !found.iter().any(|(_, known)| *known == path) {
         found.push((label, path));
      }
   };

   for (key, path) in font_assets(manifest, folder) {
      add(key, path);
   }

   for table in tables(manifest, file) {
      let data = read_json(&table.path).unwrap_or_default();
      let own = table.path.parent().unwrap_or(Path::new("."));

      for (name, path) in data.get("fonts").and_then(Json::as_object).into_iter().flatten() {
         add(format!("table font {name}"), resolved(&own.join(plain(path))));
      }
   }

   found
}

/// The font assets of a manifest and of the ones it includes.
fn font_assets(manifest: &Json, folder: &Path) -> Vec<(String, PathBuf)> {
   let merged = expand(manifest, folder).map_or_else(|_| manifest.clone(), |(merged, _)| merged);
   super::manifest::of_kind(&merged, "font")
      .filter_map(|font| {
         let key = plain(font.get("key").unwrap_or(&Json::Null));
         Some((key, resolved(&folder.join(font.text("font")?))))
      })
      .collect()
}

/// The keys of the fonts a manifest's text boxes can name.
pub fn font_keys(manifest: &Json, folder: &Path) -> Vec<String> {
   const PREFIX: &str = "font:";
   let mut keys: Vec<String> = super::manifest::of_kind(manifest, "font")
      .map(|font| plain(font.get("key").unwrap_or(&Json::Null)))
      .collect();
   let mut files = Vec::new();

   for (key, path) in font_assets(manifest, folder) {
      if files.contains(&path) {
         continue;
      }

      files.push(path);

      if key.starts_with(PREFIX) {
         keys.push(key);
      }
   }

   let mut seen = HashSet::new();
   keys.retain(|key| seen.insert(key.clone()));
   keys
}

/// How the texts of a manifest's tables fit their boxes, and how many assets the manifest has.
pub fn fit_report(
   manifest: &Json,
   folder: &Path,
   page: &CodePage,
   field: Option<&FieldPlaceholders>,
   language: Option<&str>,
) -> Outcome<(FitReport, usize)> {
   let sources = AssetSources {
      field,
      language: language.filter(|language| !language.is_empty()),
      ..AssetSources::new(Some(folder), page)
   };
   let compiled = compile_manifest(manifest, &sources)?;
   Ok((compiled.fit, compiled.entries.len()))
}

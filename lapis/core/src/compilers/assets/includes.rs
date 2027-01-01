//! A manifest with the manifests it includes merged in, and its text tables.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::super::font_compiler::system_message;
use super::super::manifest_paths::{is_absolute, relative_to_folder, resolved};
use super::super::manifests::{check_keys, shown, strip};
use super::AssetKind;
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, JsonObject, plain, repr, repr_text};
use crate::refuse;

/// Keys of a manifest.
const TOP_KEYS: [&str; 8] = [
   "schema",
   "id",
   "palettes",
   "assets",
   "includes",
   "text_tables",
   "language",
   "fallback_language",
];

/// Schema of a text table.
pub const TEXT_TABLE_SCHEMA: &str = "capsule.texts/1";

/// Keys of a text table.
const TEXT_TABLE_KEYS: [&str; 6] = ["schema", "language", "box", "fonts", "texts", "editor"];

/// Keys of a text table's box.
const BOX_KEYS: [&str; 3] = ["font", "width", "lines"];

/// How a table's text is broken into lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
   /// It keeps its own breaks.
   Original,
   /// It is broken at spaces, where its box ends.
   Auto,
}

impl Wrap {
   /// The way of a text that names none.
   pub const DEFAULT: Self = Self::Auto;

   /// Every way, in the order messages list them.
   pub const ALL: [Self; 2] = [Self::Original, Self::Auto];

   /// The name in a manifest.
   pub fn name(self) -> &'static str {
      match self {
         Self::Original => "original",
         Self::Auto => "auto",
      }
   }

   /// The way a text's entry names; nothing for an unknown one.
   pub fn of(entry: &Json) -> Option<Self> {
      match entry.get("wrap") {
         None => Some(Self::DEFAULT),
         Some(name) => Self::ALL
            .into_iter()
            .find(|wrap| Some(wrap.name()) == name.as_text()),
      }
   }
}

/// A text of a text table.
#[derive(Clone, Debug)]
pub struct TableText {
   /// The asset's key.
   pub key: String,
   /// The text.
   pub text: String,
   /// How it is broken into lines.
   pub wrap: Wrap,
   /// The name of its font among the table's.
   pub font: Option<String>,
   /// The table's box.
   pub text_box: Option<Rc<Json>>,
   /// The table's fonts: names and files.
   pub fonts: Rc<IndexMap<String, PathBuf>>,
   /// The table's file name, for messages.
   pub table: String,
   /// The table's language; a table without one is part of every build.
   pub language: Option<String>,
}

/// Merges a manifest's includes into it and reads its text tables. The images of the included assets are named
/// relative to this manifest's folder.
pub fn expand(manifest: &Json, folder: &Path) -> Outcome<(Json, Vec<TableText>)> {
   let (mut merged, own_count, texts) = expand_inner(manifest, folder, &mut Vec::new())?;

   // The manifest's own paths stay as they are written, and are checked that way.
   for asset in merged.list_or_new("assets").iter_mut().skip(own_count) {
      change_paths(asset, &|path| {
         is_absolute(path).then(|| relative_to_folder(Path::new(path), folder))
      });
   }

   Ok((merged, texts))
}

/// Python's `value or []`, as the entries of a list.
fn entries_of<'a>(manifest: &'a Json, key: &str) -> Outcome<&'a [Json]> {
   match manifest.get(key) {
      Some(Json::Array(entries)) => Ok(entries),
      Some(other) if other.is_true() => refuse!("manifest: {key} is a list"),
      _ => Ok(&[]),
   }
}

/// Reads a JSON file; the message of a failure is only its reason.
fn read_json(path: &Path) -> Outcome<Json> {
   let text = std::fs::read_to_string(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
   json::parse(&text)
}

/// The merged manifest with the full paths of the included images, how many of its assets are its own, and the
/// texts of the tables.
fn expand_inner(
   manifest: &Json,
   folder: &Path,
   seen: &mut Vec<PathBuf>,
) -> Outcome<(Json, usize, Vec<TableText>)> {
   let mut merged = strip(manifest);
   check_keys(Some(&merged), &TOP_KEYS, "manifest")?;
   let mut palettes: JsonObject = match merged.get("palettes") {
      None => JsonObject::new(),
      Some(Json::Object(palettes)) => palettes.clone(),
      Some(_) => refuse!("manifest: palettes is an object of name -> colors"),
   };
   let mut assets: Vec<Json> = match merged.get("assets") {
      None => Vec::new(),
      Some(Json::Array(assets)) => assets.clone(),
      // What Python's list() makes of them; their entries are refused when it is their turn.
      Some(Json::Object(own)) => own.keys().map(|key| key.as_str().into()).collect(),
      Some(Json::Text(text)) => text.chars().map(|one| one.to_string().into()).collect(),
      Some(_) => refuse!("manifest: assets is a list"),
   };
   let own_count = assets.len();
   let mut texts = Vec::new();

   for relative in entries_of(&merged, "includes")? {
      let relative = plain(relative);
      let path = resolved(&folder.join(&relative));

      if seen.contains(&path) {
         refuse!("includes: {relative} is included twice (or includes itself)");
      }

      seen.push(path.clone());
      let inner =
         read_json(&path).map_err(|e| StudioError::new(format!("includes: cannot read {relative} ({e})")))?;
      let inner_folder = path.parent().unwrap_or(Path::new(""));
      let (inner, _, more) = expand_inner(&inner, inner_folder, seen)?;

      for (name, palette) in inner
         .get("palettes")
         .and_then(Json::as_object)
         .into_iter()
         .flatten()
      {
         if palettes.contains_key(name) {
            refuse!(
               "includes: {relative}: palette {} is defined twice",
               repr_text(name)
            );
         }

         palettes.insert(name.clone(), palette.clone());
      }

      for asset in inner.entries("assets") {
         let mut asset = asset.clone();
         change_paths(&mut asset, &|path| {
            Some(resolved(&inner_folder.join(path)).to_string_lossy().into_owned())
         });
         assets.push(asset);
      }

      texts.extend(more);
   }

   for relative in entries_of(&merged, "text_tables")? {
      texts.extend(load_text_table(&resolved(&folder.join(plain(relative))))?);
   }

   merged.remove("includes");
   merged.remove("text_tables");
   merged.set("palettes", palettes);
   merged.set("assets", assets);
   Ok((merged, own_count, texts))
}

/// Changes the file paths of an asset, wherever they are in it.
fn change_paths(value: &mut Json, change: &dyn Fn(&str) -> Option<String>) {
   let kind = AssetKind::of(value);

   // A text box style names a font asset where others name a file.
   let holds_path = |key: &str| match key {
      "image" => true,
      "data" => matches!(kind, Some(AssetKind::Tiles | AssetKind::Tilemap)),
      "font" => !matches!(
         kind,
         Some(AssetKind::Tiles | AssetKind::Tilemap | AssetKind::TextBox)
      ),
      _ => false,
   };

   match value {
      Json::Object(entries) => {
         for (key, entry) in entries {
            match entry {
               Json::Text(path) if holds_path(key) => {
                  if let Some(changed) = change(path) {
                     *path = changed;
                  }
               }
               other => change_paths(other, change),
            }
         }
      }
      Json::Array(values) => values.iter_mut().for_each(|value| change_paths(value, change)),
      _ => {}
   }
}

/// Reads the texts of a text table file.
pub fn load_text_table(path: &Path) -> Outcome<Vec<TableText>> {
   let name = path.file_name().unwrap_or_default().to_string_lossy();
   let table =
      read_json(path).map_err(|e| StudioError::new(format!("text_tables: cannot read {name} ({e})")))?;
   read_text_table(&table, path)
}

/// Reads the texts of a text table whose fonts are named relative to its file.
pub fn read_text_table(table: &Json, path: &Path) -> Outcome<Vec<TableText>> {
   let name = path.file_name().unwrap_or_default().to_string_lossy();
   let folder = path.parent().unwrap_or(Path::new(""));

   if table.text("schema") != Some(TEXT_TABLE_SCHEMA) {
      refuse!("{name}: schema must be '{TEXT_TABLE_SCHEMA}'");
   }

   check_keys(Some(table), &TEXT_TABLE_KEYS, &name)?;
   let text_box = table.given("box");

   if let Some(text_box) = text_box {
      if text_box.as_object().is_none() {
         refuse!("{name}: box is {{\"font\", \"width\", \"lines\"}}");
      }

      check_keys(Some(text_box), &BOX_KEYS, &format!("{name}: box"))?;
   }

   if matches!(table.get("language"), Some(Json::Object(_) | Json::Array(_))) {
      refuse!("{name}: language is a text");
   }

   let fonts = match table.get("fonts") {
      Some(Json::Object(fonts)) => fonts
         .iter()
         .map(|(font, file)| (font.clone(), resolved(&folder.join(plain(file)))))
         .collect(),
      Some(other) if other.is_true() => refuse!("{name}: fonts is an object of name -> file"),
      _ => IndexMap::new(),
   };
   let Some(entries) = table.get("texts").and_then(Json::as_object) else {
      refuse!("{name}: texts is an object of key -> text");
   };
   let fonts = Rc::new(fonts);
   let box_font = text_box.and_then(|text_box| text_box.get("font"));
   let text_box = text_box.map(|text_box| Rc::new(text_box.clone()));
   let mut texts = Vec::with_capacity(entries.len());

   for (key, entry) in entries {
      let text = entry.as_text().or_else(|| entry.text("text"));
      let Some(text) = text else {
         refuse!("{name}: {key}: a text or {{\"text\": ...}}");
      };
      let Some(wrap) = Wrap::of(entry) else {
         refuse!(
            "{name}: {key}: wrap is one of {}",
            Wrap::ALL.map(Wrap::name).join(", ")
         );
      };
      let font = entry.get("font").or(box_font).filter(|font| !font.is_null());

      if font.is_some_and(|font| !font.as_text().is_some_and(|font| fonts.contains_key(font))) {
         refuse!(
            "{name}: {key}: font {} is not one of the table's fonts",
            shown(font)
         );
      }

      texts.push(TableText {
         key: key.clone(),
         text: text.to_string(),
         wrap,
         font: font.map(plain),
         text_box: text_box.clone(),
         fonts: fonts.clone(),
         table: name.to_string(),
         language: table.given("language").map(plain),
      });
   }

   Ok(texts)
}

/// The texts of the language a build takes: the one asked for, else the manifest's, else the tables' only one. A key
/// that language lacks takes the text of the manifest's fallback language.
pub fn select_language(
   texts: Vec<TableText>,
   manifest: &Json,
   language: Option<&str>,
) -> Outcome<Vec<TableText>> {
   let languages: Vec<String> = texts.iter().filter_map(|text| text.language.clone()).collect();
   let (chosen, fallback) = choose_language(languages, manifest, language)?;
   let is_kept = |text: &TableText| text.language.is_none() || text.language == chosen;
   let (mut kept, others): (Vec<TableText>, Vec<TableText>) = texts.into_iter().partition(is_kept);

   if fallback.is_some() {
      let have: std::collections::HashSet<String> = kept.iter().map(|text| text.key.clone()).collect();
      let filling = others
         .into_iter()
         .filter(|text| text.language == fallback && !have.contains(&text.key));
      kept.extend(filling);
   }

   Ok(kept)
}

/// The language a build of tables in some languages takes, and the one that fills its gaps.
pub fn choose_language(
   mut languages: Vec<String>,
   manifest: &Json,
   language: Option<&str>,
) -> Outcome<(Option<String>, Option<String>)> {
   languages.sort_unstable();
   languages.dedup();
   let known = languages.join(", ");
   let asked = language
      .filter(|language| !language.is_empty())
      .map(str::to_string);
   let chosen = asked.or_else(|| manifest.given("language").map(plain));

   if chosen.is_none() && languages.len() > 1 {
      refuse!(
         "text_tables of several languages ({known}): name the build's language (the manifest's \"language\" or \
          --language)"
      );
   }

   let chosen = chosen
      .filter(|chosen| !chosen.is_empty())
      .or_else(|| languages.first().cloned());

   if let Some(chosen) = chosen
      .as_ref()
      .filter(|chosen| !languages.is_empty() && !languages.contains(chosen))
   {
      refuse!("no text table is in language {} ({known})", repr_text(chosen));
   }

   let Some(fallback) = manifest.given("fallback_language") else {
      return Ok((chosen, None));
   };
   let name = plain(fallback);

   if chosen.as_ref() == Some(&name) {
      return Ok((chosen, None));
   }

   if !languages.contains(&name) {
      refuse!(
         "fallback_language {} names no text table's language",
         repr(fallback)
      );
   }

   Ok((chosen, Some(name)))
}

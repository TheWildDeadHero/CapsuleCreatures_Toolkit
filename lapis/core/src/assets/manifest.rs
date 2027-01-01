//! The assets of a manifest: finding, adding, renaming and removing them, and compiling them one by one to show what
//! is wrong with each.

use std::path::Path;

use indexmap::IndexMap;

use super::asset_tables;
use crate::compilers::assets::text_box::{CompiledTextBox, compile_text_box};
use crate::compilers::assets::{AssetKind, AssetSources, CompiledAssets, ImagesInMemory, compile_manifest};
use crate::compilers::manifests::{check_keys, reference_key, strip};
use crate::compilers::text_encoder::CodePage;
use crate::documents::{ASSETS_SCHEMA, Document, Images};
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// Where a manifest's files are: its folder, and the images that wait for the next save.
#[derive(Clone, Copy)]
pub struct AssetFiles<'a> {
   /// The manifest's folder.
   pub folder: &'a Path,
   /// The images that are not in files yet.
   pub images: &'a Images,
}

impl<'a> AssetFiles<'a> {
   /// The files of a document.
   pub fn of(document: &'a Document) -> Self {
      Self {
         folder: document.folder(),
         images: document.images(),
      }
   }

   /// A free name for a new image of a manifest.
   pub fn unique_path(&self, manifest: &Json, folder: &str, stem: &str) -> String {
      let used = crate::documents::image_paths(manifest);
      self.images.unique_path(self.folder, folder, stem, &used)
   }
}

/// What compiling one asset gave.
#[derive(Clone, Debug, Default)]
pub struct AssetReport {
   /// What is wrong with it.
   pub error: Option<String>,
   /// The compiled asset; also when it only takes too much room.
   pub compiled: Option<CompiledAssets>,
}

impl AssetReport {
   /// Whether nothing is wrong.
   pub fn is_ok(&self) -> bool {
      self.error.is_none()
   }

   fn failed(problem: impl Into<String>) -> Self {
      Self {
         error: Some(problem.into()),
         compiled: None,
      }
   }

   /// The compiled sprite, if the asset is one.
   pub fn sprite(&self) -> Option<&crate::compilers::assets::sprite::CompiledSprite> {
      self.compiled.as_ref()?.sprites.first()
   }

   /// The compiled sprite, or what is wrong with it.
   pub fn sprite_or_problem(&self) -> Outcome<&crate::compilers::assets::sprite::CompiledSprite> {
      match (&self.error, self.sprite()) {
         (Some(problem), _) => refuse!("{problem}"),
         (None, Some(sprite)) => Ok(sprite),
         (None, None) => refuse!("invalid"),
      }
   }

   /// The compiled text box style, if the asset is one.
   pub fn text_box(&self) -> Option<&CompiledTextBox> {
      self.compiled.as_ref()?.text_boxes.first()
   }
}

/// The place of an asset in the manifest's list.
pub fn place(manifest: &Json, key: &str) -> Option<usize> {
   let is_it = |asset: &Json| asset.text("key") == Some(key);
   manifest.entries("assets").iter().position(is_it)
}

/// An asset by its key.
pub fn find<'a>(manifest: &'a Json, key: &str) -> Option<&'a Json> {
   manifest.entries("assets").get(place(manifest, key)?)
}

/// An asset by its key, or a refusal.
pub fn get<'a>(manifest: &'a Json, key: &str) -> Outcome<&'a Json> {
   find(manifest, key).ok_or_else(|| missing(key))
}

/// An asset by its key, to change it.
pub fn get_mut<'a>(manifest: &'a mut Json, key: &str) -> Outcome<&'a mut Json> {
   let place = place(manifest, key).ok_or_else(|| missing(key))?;
   let assets = manifest.list_mut("assets");
   assets
      .and_then(|assets| assets.get_mut(place))
      .ok_or_else(|| missing(key))
}

fn missing(key: &str) -> StudioError {
   StudioError::new(format!("no asset {}", repr_text(key)))
}

/// The assets of a kind.
pub fn of_kind<'a>(manifest: &'a Json, kind: &'a str) -> impl Iterator<Item = &'a Json> {
   let assets = manifest.entries("assets").iter();
   assets.filter(move |asset| asset.text("kind") == Some(kind))
}

/// The number the game knows a key by.
pub fn hash_of(key: Option<&Json>) -> Outcome<u32> {
   reference_key(key, "asset")
}

/// Refuses a key that is not a key, or that another asset has. The asset at `ignore` may have it.
pub fn check_new_key(manifest: &Json, key: Option<&Json>, ignore: Option<usize>) -> Outcome<()> {
   let hash = hash_of(key)?;
   let others = manifest.entries("assets").iter().enumerate();

   for (_, other) in others.filter(|(place, _)| Some(*place) != ignore) {
      if hash_of(other.get("key")).is_ok_and(|known| known == hash) {
         let shown = |key: Option<&Json>| repr(key.unwrap_or(&Json::Null));
         refuse!(
            "{} is the same key as existing {}",
            shown(key),
            shown(other.get("key"))
         );
      }
   }

   Ok(())
}

/// Adds an asset at a place, or at the end.
pub fn add(manifest: &mut Json, asset: Json, place: Option<usize>) -> Outcome<()> {
   check_new_key(manifest, asset.get("key"), None)?;
   let assets = manifest.list_or_new("assets");
   let place = place.map_or(assets.len(), |place| place.min(assets.len()));
   assets.insert(place, asset);
   Ok(())
}

/// Removes an asset.
pub fn remove(manifest: &mut Json, key: &str) -> Outcome<()> {
   let Some(place) = place(manifest, key) else {
      return Err(missing(key));
   };
   manifest.list_or_new("assets").remove(place);
   Ok(())
}

/// Gives an asset another key, in the manifest's lists too.
pub fn rename(manifest: &mut Json, old: &str, new: &str) -> Outcome<()> {
   let Some(place) = place(manifest, old) else {
      return Err(missing(old));
   };
   check_new_key(manifest, Some(&new.into()), Some(place))?;
   let assets = manifest.list_or_new("assets");
   assets[place].set("key", new);

   for list in assets
      .iter_mut()
      .filter(|asset| asset.text("kind") == Some("list"))
   {
      let items = list.entries("items").iter().map(|item| {
         if item.as_text() == Some(old) {
            new.into()
         } else {
            item.clone()
         }
      });
      let items = Json::Array(items.collect());
      list.set("items", items);
   }

   Ok(())
}

/// Compiles one asset of a manifest as the game's build does.
pub fn compile(manifest: &Json, asset: &Json, files: &AssetFiles, page: &CodePage) -> AssetReport {
   if asset.text("kind") == Some(AssetKind::TextBox.name()) {
      return compile_style(manifest, asset, files);
   }

   let single = Json::object([
      ("schema", ASSETS_SCHEMA.into()),
      (
         "palettes",
         manifest
            .get("palettes")
            .cloned()
            .unwrap_or_else(|| Json::object([])),
      ),
      ("assets", Json::Array(vec![asset.clone()])),
   ]);
   let pending: ImagesInMemory = files.images.pending();
   let sources = AssetSources {
      images: Some(&pending),
      ..AssetSources::new(Some(files.folder), page)
   };

   let compiled = match compile_manifest(&single, &sources) {
      Ok(compiled) => compiled,
      Err(problem) => return AssetReport::failed(without_place(problem.message())),
   };
   let limit = engine::sprite_tiles_per_slot();
   let tiles = compiled.sprites.first().map_or(0, |sprite| sprite.tiles_total);
   let error = (tiles as i64 > limit).then(|| {
      format!("frames use {tiles} tiles; a sprite slot holds {limit} (fewer frames, or a smaller size)")
   });
   AssetReport {
      error,
      compiled: Some(compiled),
   }
}

/// A message without the "asset 0 (key): " it starts with.
fn without_place(message: &str) -> &str {
   let inner = message
      .starts_with("asset 0 (")
      .then(|| message.split_once(')'))
      .flatten();
   let rest = inner.map_or(message, |(_, rest)| rest.trim_start_matches([' ', ':']));
   if rest.is_empty() { "invalid" } else { rest }
}

/// Compiles a text box style by itself.
pub fn compile_text_box_style(style: &Json, folder: &Path) -> Outcome<CompiledTextBox> {
   let at = plain(style.get("key").unwrap_or(&Json::Null));
   let bare = strip(style);
   check_keys(Some(&bare), AssetKind::TextBox.keys(), &at)?;
   compile_text_box(&bare, Some(folder), &at)
}

fn compile_style(manifest: &Json, style: &Json, files: &AssetFiles) -> AssetReport {
   let compiled = match compile_text_box_style(style, files.folder) {
      Ok(compiled) => compiled,
      Err(problem) => return AssetReport::failed(problem.message()),
   };
   let known = asset_tables::font_keys(manifest, files.folder);
   let own = plain(style.get("font").unwrap_or(&Json::Null));
   let controls = control_fonts(style).into_iter().map(|(_, font)| font);
   let missing: Vec<String> = std::iter::once(own)
      .chain(controls)
      .filter(|key| !known.contains(key))
      .collect();
   let error =
      (!missing.is_empty()).then(|| format!("names {}: no font asset of this manifest", missing.join(", ")));
   AssetReport {
      error,
      compiled: Some(CompiledAssets {
         text_boxes: vec![compiled],
         ..CompiledAssets::default()
      }),
   }
}

/// The fonts a style's Font controls name, by number.
pub fn control_fonts(style: &Json) -> Vec<(i64, String)> {
   let table = style.get("fonts").and_then(Json::as_object);
   let numbered = table.into_iter().flatten().filter_map(|(number, font)| {
      let is_number = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
      Some((is_number.then(|| number.parse().ok()).flatten()?, plain(font)))
   });
   numbered.collect()
}

/// What is wrong with a manifest's keys, and a report per asset.
pub type Findings = (Vec<String>, IndexMap<String, AssetReport>);

/// Compiles every asset. A key several assets have is reported once, for the last of them.
pub fn validate(manifest: &Json, files: &AssetFiles, page: &CodePage) -> Findings {
   let mut reports = IndexMap::new();
   let mut problems = Vec::new();
   let mut seen: IndexMap<u32, String> = IndexMap::new();

   for asset in manifest.entries("assets") {
      let key = asset.get("key").unwrap_or(&Json::Null);
      reports.insert(plain(key), compile(manifest, asset, files, page));

      if let Ok(hash) = hash_of(Some(key)) {
         if let Some(known) = seen.get(&hash) {
            problems.push(format!("{} has the same key as {known}", repr(key)));
         }

         seen.insert(hash, repr(key));
      }
   }

   (problems, reports)
}

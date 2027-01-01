//! The manifests a scripts manifest names besides its battle and its bestiary: what they hold that scripts name.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::super::assets;
use super::super::font_compiler::system_message;
use super::super::manifests::asset_key;
use super::super::world::rules::is_truthy;
use super::world_data::{StateName, WorldData, state_uses, vehicle_names};
use crate::error::{Outcome, StudioError};
use crate::json::{self, Json, JsonObject};

/// The kinds of a game's assets by key.
pub type AssetKinds = HashMap<u32, Option<String>>;

/// What scripts can name besides their own declarations.
#[derive(Clone, Debug, Default)]
pub struct Surroundings {
   /// The assets; without them keys are not checked.
   pub assets: Option<AssetKinds>,
   /// The maps; without them names are not checked.
   pub maps: Option<HashSet<String>>,
   /// The vehicles of the world, in order.
   pub vehicles: Option<Vec<String>>,
   /// The world's other names.
   pub world: Option<WorldData>,
   /// The flags and variables the world's events and objects use.
   pub world_uses: HashSet<StateName>,
   /// The game's bestiary; without it the manifest's own is read.
   pub bestiary: Option<PathBuf>,
   /// What is wrong with the world, reported before anything else.
   pub errors: Vec<String>,
}

/// A manifest that cannot be read.
#[derive(Clone, Debug)]
pub struct Unreadable {
   /// The key that names it.
   pub key: &'static str,
   /// Why.
   pub error: StudioError,
}

impl Surroundings {
   /// Reads the assets and the world a scripts manifest names.
   pub fn read(manifest: &Json, folder: &Path) -> Result<Self, Unreadable> {
      let mut found = Self::default();

      if let Some(path) = named(manifest, folder, "assets")? {
         let kinds = asset_kinds(&path).map_err(|error| Unreadable { key: "assets", error })?;
         found.assets = Some(kinds);
      }

      if let Some(path) = named(manifest, folder, "world")? {
         let unreadable = |error| Unreadable { key: "world", error };
         let world = load(&path).map_err(unreadable)?;
         let maps = world.get("maps").and_then(Json::as_object);
         found.maps = Some(maps.into_iter().flat_map(JsonObject::keys).cloned().collect());
         found.world_uses = state_uses(&world, path.parent().unwrap_or(folder)).0;
         found.vehicles = Some(vehicle_names(&world));

         match WorldData::load(&path) {
            Ok(world) => found.world = Some(world),
            Err(e) => found.errors.push(e.message().to_string()),
         }
      }

      Ok(found)
   }
}

/// The path a key of a manifest names.
fn named(manifest: &Json, folder: &Path, key: &'static str) -> Result<Option<PathBuf>, Unreadable> {
   match manifest.get(key) {
      Some(Json::Text(name)) if !name.is_empty() => Ok(Some(folder.join(name))),
      value if !is_truthy(value) => Ok(None),
      _ => Err(Unreadable {
         key,
         error: StudioError::new(format!("{key} must name a manifest")),
      }),
   }
}

/// Reads a manifest; the message of a failure is only its reason.
pub fn load(path: &Path) -> Outcome<Json> {
   let text = fs::read_to_string(path).map_err(|e| StudioError::new(system_message(&e, path)))?;
   json::parse(&text)
}

/// The kinds of the assets a manifest lists, with those of the manifests it includes and its text tables.
pub fn asset_kinds(path: &Path) -> Outcome<AssetKinds> {
   let (merged, texts) = assets::expand(&load(path)?, path.parent().unwrap_or(Path::new("")))?;
   let mut kinds = AssetKinds::new();
   let mut add = |key: &str, kind: Option<&str>| {
      if let Some((name_space, name)) = key.split_once(':')
         && let Ok(key) = asset_key(name_space, name, "asset")
      {
         kinds.insert(key, kind.map(str::to_string));
      }
   };

   for asset in merged.entries("assets") {
      if let Some(key) = asset.text("key") {
         add(key, asset.text("kind"));
      }
   }

   for text in &texts {
      add(&text.key, Some("text"));
   }

   Ok(kinds)
}

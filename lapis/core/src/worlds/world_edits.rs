//! Changes of a world that touch several of its files: new maps and tilesets, and tilesets whose maps follow.

use std::path::Path;

use super::World;
use super::format::{
   CHUNK, DEFAULT_CELL, DEFAULT_LAYERS, LAYER_CONTENT, LayerSpec, MAP_SCHEMA, MAX_LAYERS, TILESET_SCHEMA,
   WORLD_SCHEMA,
};
use super::regions::{self, LevelKind};
use super::{map_dictionary, map_groups, map_layers, tilesets};
use crate::documents::{Document, DocumentRef};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// Where the start position lands on the first map of a world, x and y.
const NEW_START: i64 = 3;

/// Characters a tileset's or map's name cannot have: names are written "tileset/metatile" and "map:event".
const NAME_SEPARATORS: [char; 2] = ['/', ':'];

/// What a new map starts with.
#[derive(Clone, Debug)]
pub struct NewMap {
   /// The tilesets it draws from.
   pub tilesets: Vec<String>,
   /// Its tile layers.
   pub layers: Vec<LayerSpec>,
   /// A "tileset/metatile" that its first chunk and its border show on the back layer.
   pub fill: Option<String>,
   /// The map group it goes in; empty for none.
   pub group: Vec<String>,
   /// The subregion of the world's tree it goes in. Without one it goes where the start map is, or into the first
   /// subregion: every map of a world with a tree is in one.
   pub subregion: Option<String>,
}

impl Default for NewMap {
   fn default() -> Self {
      Self {
         tilesets: Vec::new(),
         layers: DEFAULT_LAYERS.to_vec(),
         fill: None,
         group: Vec::new(),
         subregion: None,
      }
   }
}

impl World {
   /// Starts a new, empty world file, written at once. Its folder is the world's.
   pub fn create(path: &Path, id: &str) -> Outcome<Self> {
      if path.exists() {
         refuse!("{} already exists", path.display());
      }

      let document = Document::empty(path, WORLD_SCHEMA)?;
      document.edit("New world", |world| {
         world.set("id", id);
         Ok(())
      })?;
      document.save()?;
      Self::open(path)
   }

   /// Lists a new tileset or map in the world and makes its document, written with the next save.
   fn add_file(
      &self,
      kind: &str,
      name: &str,
      schema: &str,
      mut data: Json,
      also: impl FnOnce(&mut Json) -> Outcome<()>,
   ) -> Outcome<DocumentRef> {
      let one = kind.trim_end_matches('s');

      if name.is_empty() || name.contains(NAME_SEPARATORS) {
         refuse!("names have no '/' or ':'");
      }

      if self.file.data().get(kind).is_some_and(|listed| listed.has(name)) {
         refuse!("the world already has a {one} {}", repr_text(name));
      }

      let relative = format!("{kind}/{name}.json");
      let path = self.resolve(&relative);

      if self.open_document(&path).is_some() || path.exists() {
         refuse!("{relative} already exists");
      }

      self.file.edit(&format!("Add {one}"), |world| {
         world.object_or_new(kind).set(name, relative.as_str());
         also(world)
      })?;
      data.set("id", name);
      self.start_document(&path, schema, data)
   }

   /// Makes the document of a file that does not exist yet, written with the next save.
   fn start_document(&self, path: &Path, schema: &str, data: Json) -> Outcome<DocumentRef> {
      let document = Document::new(data, path, schema)?;
      document.group_edits();
      document.mark_unsaved();
      Ok(self.workspace().adopt(document, self.owner()))
   }

   /// Makes a new document of any schema among the world's files (what an import brings along).
   pub fn adopt_file(&self, path: &Path, schema: &str, data: Json) -> Outcome<DocumentRef> {
      if self.open_document(path).is_some() || path.exists() {
         let name = path.file_name().unwrap_or_default().to_string_lossy();
         refuse!("{name} already exists");
      }

      self.start_document(path, schema, data)
   }

   /// Adds an empty tileset.
   pub fn add_tileset(&self, name: &str) -> Outcome<DocumentRef> {
      self.add_file("tilesets", name, TILESET_SCHEMA, new_tileset(name), |_| Ok(()))
   }

   /// Adds a map. A world without a start position gets one on it, so it compiles.
   pub fn add_map(&self, name: &str, mut start: NewMap) -> Outcome<DocumentRef> {
      if !start.group.is_empty() && !map_groups::exists(&self.file.data(), &start.group) {
         refuse!("no map group {}", repr_text(&start.group.join("/")));
      }

      let subregion = self.subregion_for(start.subregion.as_deref())?;
      let known = self.tileset_names();

      if let Some(unknown) = start.tilesets.iter().find(|t| !known.contains(t)) {
         refuse!("the world has no tileset {}", repr_text(unknown));
      }

      if let Some(fill) = &start.fill {
         let tileset = map_dictionary::tileset_of(fill).to_string();

         if !start.tilesets.contains(&tileset) {
            start.tilesets.push(tileset);
         }
      }

      let shares_bg = |(i, layer): (usize, &LayerSpec)| start.layers[..i].iter().any(|l| l.bg == layer.bg);

      if start.layers.len() > MAX_LAYERS || start.layers.iter().enumerate().any(shares_bg) {
         refuse!("a map has up to four tile layers, each on its own BG");
      }

      let mut data = new_map(name, &start.tilesets, &start.layers);

      if let Some(fill) = &start.fill {
         fill_new_map(&mut data, fill)?;
      }

      self.add_file("maps", name, MAP_SCHEMA, data, |world| {
         if world.get("start").and_then(Json::as_object).is_none() {
            world.set(
               "start",
               Json::object([
                  ("map", name.into()),
                  ("x", NEW_START.into()),
                  ("y", NEW_START.into()),
                  ("facing", "down".into()),
               ]),
            );
         }

         if !start.group.is_empty() {
            map_groups::move_map(world, name, &start.group, None)?;
         }

         match &subregion {
            Some(subregion) => regions::move_map(world, name, subregion, None),
            None => Ok(()),
         }
      })
   }

   /// The subregion a new map goes in: the one asked for, or with a tree the start map's, else the first.
   fn subregion_for(&self, asked: Option<&str>) -> Outcome<Option<String>> {
      let world = self.file.data();

      if let Some(asked) = asked {
         if regions::find(&world, LevelKind::Subregion, asked).is_none() {
            refuse!("no subregion {}", repr_text(asked));
         }

         return Ok(Some(asked.to_string()));
      }

      let start = world.get("start").and_then(|start| start.text("map"));
      let of_start = start.and_then(|map| regions::subregion_of(&world, map));
      let first = || {
         regions::level_names(&world, LevelKind::Subregion)
            .into_iter()
            .next()
      };
      Ok(of_start.or_else(first))
   }

   /// Runs a change of a tileset as one step, with the maps it renumbers: the cells of a map whose dictionary is
   /// every metatile of its tilesets are positions, so they follow when metatiles are added, removed or moved.
   /// Refused when a metatile that goes is painted on such a map. Gives what the change gave, and the maps renumbered.
   pub fn edit_tileset<T>(
      &self,
      tileset: &str,
      label: &str,
      change: impl FnOnce(&DocumentRef) -> Outcome<T>,
   ) -> Outcome<(T, Vec<String>)> {
      let document = self.tileset(tileset)?;
      let before = self.metatile_names(tileset);
      document.step(label, || {
         let result = change(&document)?;
         let renumbered = self.follow_metatile_order(tileset, &before)?;
         Ok((result, renumbered))
      })
   }

   /// Renumbers the cells of the maps that index a tileset's metatiles by position, after a change of their order.
   /// Gives the maps' names.
   fn follow_metatile_order(&self, tileset: &str, before: &[String]) -> Outcome<Vec<String>> {
      let mut renumbered = Vec::new();

      if before == self.metatile_names(tileset) {
         return Ok(renumbered);
      }

      for name in self.map_names() {
         let head = self.map_head(&name);

         if head.uses_all && head.tilesets.iter().any(|used| used == tileset) {
            self.map(&name)?.edit("Follow tileset", |map| {
               map_dictionary::follow_order(map, tileset, before, &|t| self.metatile_names(t))
            })?;
            renumbered.push(name);
         }
      }

      Ok(renumbered)
   }

   /// Renames a metatile in its tileset and on every map that lists it, as one step. Gives the maps changed.
   pub fn rename_metatile(&self, tileset: &str, old: &str, new: &str) -> Outcome<Vec<String>> {
      const LABEL: &str = "Rename metatile";
      let document = self.tileset(tileset)?;
      let (old_name, new_name) = (format!("{tileset}/{old}"), format!("{tileset}/{new}"));
      let mut changed = Vec::new();
      document.step(LABEL, || {
         document.edit(LABEL, |data| tilesets::rename_metatile(data, old, new))?;

         for name in self.map_names() {
            let map = self.map(&name)?;

            if map_dictionary::lists(&map.data(), &old_name) {
               map.edit(LABEL, |data| {
                  map_dictionary::rename(data, &old_name, &new_name);
                  Ok(())
               })?;
               changed.push(name);
            }
         }

         Ok(())
      })?;
      Ok(changed)
   }
}

/// The manifest of a new, blank map.
pub(super) fn new_map(name: &str, tilesets: &[String], layers: &[LayerSpec]) -> Json {
   let listed = layers.iter().map(|layer| {
      Json::object([
         ("bg", layer.bg.into()),
         ("priority", layer.priority.into()),
         ("content", LAYER_CONTENT.into()),
         ("purpose", layer.purpose.into()),
      ])
   });
   let empty_patterns = layers.iter().map(|_| Json::Array(vec![Json::Null]));

   Json::object([
      ("schema", MAP_SCHEMA.into()),
      ("id", name.into()),
      ("tilesets", Json::array(tilesets.iter().cloned())),
      ("layers", Json::array(listed)),
      ("metatiles", Json::Array(Vec::new())),
      ("chunks", Json::Array(Vec::new())),
      (
         "border",
         Json::object([
            ("size", Json::array([1, 1])),
            ("layers", Json::array(empty_patterns)),
         ]),
      ),
   ])
}

/// Paints one metatile on the back layer of a new map's first chunk and border.
fn fill_new_map(map: &mut Json, fill: &str) -> Outcome<()> {
   let Some(&back) = map_layers::draw_order(map).first() else {
      refuse!("a filled map needs a tile layer");
   };
   let grid = |value: Json| Json::array((0..CHUNK).map(|_| Json::Array(vec![value.clone(); CHUNK])));
   let grids =
      (0..map_layers::count(map)).map(|layer| grid(if layer == back { 0.into() } else { Json::Null }));
   let patterns = (0..map_layers::count(map))
      .map(|layer| Json::Array(vec![if layer == back { 0.into() } else { Json::Null }]));
   let chunk = Json::object([
      ("at", Json::array([0, 0])),
      ("cells", grid(DEFAULT_CELL.into())),
      ("layers", Json::array(grids)),
   ]);
   let border = Json::object([("size", Json::array([1, 1])), ("layers", Json::array(patterns))]);

   map.set("metatiles", Json::array([fill]));
   map.set("chunks", Json::Array(vec![chunk]));
   map.set("border", border);
   Ok(())
}

/// The manifest of a new, empty tileset.
pub(super) fn new_tileset(name: &str) -> Json {
   Json::object([
      ("schema", TILESET_SCHEMA.into()),
      ("id", name.into()),
      ("sheets", Json::Array(Vec::new())),
      ("metatiles", Json::Array(Vec::new())),
   ])
}

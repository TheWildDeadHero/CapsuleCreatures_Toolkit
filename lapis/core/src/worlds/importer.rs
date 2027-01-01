//! Imports maps and tilesets from another world, with what they need: their tilesets and sheet images, the behaviors
//! and movement modes their cells use, the names they give their objects and themselves, and their map groups.
//!
//! A tileset the world already has is used as it is; another one of the same name gets a new name, and the maps
//! follow. What the world defines itself stays: the import only adds. The imported files are written with the next
//! save, and the additions to the world are one undo step.

use std::path::Path;

use indexmap::IndexMap;

use super::field::modes;
use super::field::names::NameList;
use super::format::{AttributeField, CHUNK, DEFAULT_BEHAVIOR, MAP_SCHEMA, MAX_BEHAVIORS, TILESET_SCHEMA};
use super::map_dictionary::distinct;
use super::{Cell, World, import_events, map_cells, map_dictionary, map_groups, script_names};
use crate::compilers::script_names::ScriptNames;
use crate::compilers::world::rules::{self, MAX_VEHICLE_CLASSES, is_truthy};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::map_contents::{encounters, locations, objects, override_sets};
use crate::refuse;

/// The number a taken name gets first: "name_2".
const FIRST_COPY: usize = 2;

/// Where a new start position lands on a map without a painted cell to stand on.
const FALLBACK_START: Cell = Cell::new(3, 3);

const SHEET_FOLDER: &str = "sheets";

/// Where an imported tileset goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TilesetPlace {
   /// Its name in this world.
   pub name: String,
   /// Whether this world has the same one already.
   pub is_reused: bool,
}

/// What an import would do.
#[derive(Clone, Debug, Default)]
pub struct ImportPlan {
   /// The maps, with the names they get.
   pub maps: IndexMap<String, String>,
   /// The tilesets, with where they go.
   pub tilesets: IndexMap<String, TilesetPlace>,
   /// The behaviors the world gets.
   pub behaviors: Vec<String>,
   /// The movement modes it gets.
   pub modes: Vec<String>,
   /// The map tags and object kinds it gets.
   pub names: Vec<(NameList, Vec<String>)>,
   /// What is worth knowing.
   pub notes: Vec<String>,
}

fn list_label(list: NameList) -> String {
   list.key().replace('_', " ")
}

impl ImportPlan {
   /// The plan as lines of text.
   pub fn lines(&self) -> Vec<String> {
      let tilesets = self.tilesets.iter().map(|(name, place)| {
         let becomes = if place.is_reused {
            "reused".to_string()
         } else {
            format!("imported as {}", place.name)
         };
         format!("tileset {name}: {becomes}")
      });
      let maps = self
         .maps
         .iter()
         .map(|(name, new)| format!("map {name}: imported as {new}"));
      let behaviors = self
         .behaviors
         .iter()
         .map(|name| format!("behavior {name}: added"));
      let modes = self
         .modes
         .iter()
         .map(|name| format!("vehicle class {name}: added"));
      let names = self.names.iter().flat_map(|(list, names)| {
         names
            .iter()
            .map(|name| format!("{} {name}: added", list_label(*list)))
      });
      tilesets
         .chain(maps)
         .chain(behaviors)
         .chain(modes)
         .chain(names)
         .chain(self.notes.iter().cloned())
         .collect()
   }

   /// What was imported, as one line.
   fn report(&self) -> String {
      let renamed = |what: &str, name: &str, new: &str| match name == new {
         true => format!("{what} {name}"),
         false => format!("{what} {name} as {new}"),
      };
      let mut parts: Vec<String> = Vec::new();
      let new_tilesets = self.tilesets.iter().filter(|(_, place)| !place.is_reused);
      parts.extend(new_tilesets.map(|(name, place)| renamed("tileset", name, &place.name)));
      parts.extend(self.maps.iter().map(|(name, new)| renamed("map", name, new)));

      let mut list = |what: &str, names: &[String]| {
         if !names.is_empty() {
            parts.push(format!("{what} {}", names.join(", ")));
         }
      };
      list("behaviors", &self.behaviors);
      list("vehicle classes", &self.modes);

      for (names, added) in &self.names {
         list(&list_label(*names), added);
      }

      if parts.is_empty() {
         "imported: nothing new".to_string()
      } else {
         format!("imported: {}", parts.join("; "))
      }
   }
}

/// What an area needs to bring its part of imported maps along.
pub struct ImportContext<'a> {
   /// The world that gets the maps.
   pub world: &'a World,
   /// The world they come from.
   pub source: &'a World,
   /// The imported maps, with their new names.
   pub maps: &'a IndexMap<String, String>,
   /// The new maps' manifests by their new names, not in documents yet: the parts change them.
   pub new_maps: &'a mut IndexMap<String, Json>,
   /// The names of this world's scripts, or why there are none.
   pub names: &'a Outcome<ScriptNames>,
}

/// Brings an area's part of imported maps along, and gives lines for the report.
pub type ImportPart = fn(&mut ImportContext) -> Outcome<Vec<String>>;

/// The areas' parts in the order they run: encounters, events, objects, override sets, locations. An area that keeps
/// things in maps adds its own.
pub const PARTS: &[ImportPart] = &[
   encounters::import,
   import_events::import,
   objects::import,
   override_sets::import,
   locations::import,
];

/// Works out what an import would do.
pub fn plan(world: &World, source: &World, maps: &[String], tilesets: &[String]) -> Outcome<ImportPlan> {
   if source.file().path() == world.file().path() {
      refuse!("that is the world already open");
   }

   let (source_maps, source_tilesets) = (source.map_names(), source.tileset_names());
   let unknown = maps
      .iter()
      .find(|map| !source_maps.contains(map))
      .or_else(|| tilesets.iter().find(|tileset| !source_tilesets.contains(tileset)));

   if let Some(unknown) = unknown {
      refuse!("the source world has no map or tileset {}", repr_text(unknown));
   }

   let mut needed = distinct(tilesets.iter().cloned());
   let mut used_behaviors = Vec::new();
   let source_behaviors = source.behavior_names();

   for name in maps {
      let map = source.map(name)?;
      let data = map.data();
      needed.extend(map_dictionary::tilesets(&data, &source_tilesets));
      let named = data.entries("metatiles").iter().filter_map(Json::as_text);
      needed.extend(
         named
            .map(|metatile| map_dictionary::tileset_of(metatile).to_string())
            .filter(|tileset| source_tilesets.contains(tileset)),
      );
      used_behaviors.extend(map_dictionary::behaviors(&data, &source_behaviors));
   }

   let mut plan = ImportPlan::default();
   plan_tilesets(world, source, distinct(needed), &mut plan)?;
   plan_maps(world, maps, &mut plan);
   plan_behaviors(world, source, &distinct(used_behaviors), &mut plan)?;
   plan_names(world, source, maps, &mut plan)?;

   if !maps.is_empty() && level_rules(source) != level_rules(world) {
      plan.notes.push(
         "elevation levels differ between the worlds (meets, on arrive or priority); this world's are kept"
            .to_string(),
      );
   }

   Ok(plan)
}

fn plan_tilesets(world: &World, source: &World, needed: Vec<String>, plan: &mut ImportPlan) -> Outcome<()> {
   let own = world.tileset_names();
   let mut taken = own.clone();

   for name in needed {
      let clashes = own.contains(&name);

      if clashes && is_same_tileset(&world.tileset(&name)?, &source.tileset(&name)?) {
         plan.notes.push(format!(
            "tileset {name}: the world already has the same one; reused"
         ));
         let place = TilesetPlace {
            name: name.clone(),
            is_reused: true,
         };
         plan.tilesets.insert(name, place);
         continue;
      }

      let new = free_name(&name, &taken, world, "tilesets");

      if clashes {
         let shown = repr_text(&name);
         plan.notes.push(format!(
            "tileset {name}: the world has a different {shown}; imported as {}",
            repr_text(&new)
         ));
      }

      taken.push(new.clone());
      let place = TilesetPlace {
         name: new,
         is_reused: false,
      };
      plan.tilesets.insert(name, place);
   }

   Ok(())
}

fn plan_maps(world: &World, maps: &[String], plan: &mut ImportPlan) {
   let mut taken = world.map_names();

   for name in maps {
      let new = free_name(name, &taken, world, "maps");

      if new != *name {
         let (shown, new) = (repr_text(name), repr_text(&new));
         plan.notes.push(format!(
            "map {name}: the world already has a map {shown}; imported as {new}"
         ));
      }

      taken.push(new.clone());
      plan.maps.insert(name.clone(), new);
   }
}

fn plan_behaviors(world: &World, source: &World, used: &[String], plan: &mut ImportPlan) -> Outcome<()> {
   let (theirs, ours) = (source.file().data(), world.file().data());
   let modes = modes::names(&ours);

   for name in used {
      let given = behavior(&theirs, name);

      if let Some(own) = behavior(&ours, name) {
         let differs = match given {
            Some(given) => given != own,
            None => *own != named_only(name),
         };

         if differs {
            plan.notes.push(format!(
               "behavior {name}: kept this world's definition (the source's differs)"
            ));
         }

         continue;
      }

      plan.behaviors.push(name.clone());

      for mode in given.map(|given| given.entries("passable")).unwrap_or_default() {
         if let Some(mode) = mode.as_text()
            && !modes.iter().chain(&plan.modes).any(|known| known == mode)
         {
            plan.modes.push(mode.to_string());
         }
      }
   }

   let modes = modes.len() + plan.modes.len();

   if modes > MAX_VEHICLE_CLASSES {
      refuse!("the world would need {modes} vehicle classes; at most {MAX_VEHICLE_CLASSES}");
   }

   if world.behavior_names().len() + plan.behaviors.len() > MAX_BEHAVIORS {
      refuse!("the world would have more than {MAX_BEHAVIORS} behaviors");
   }

   Ok(())
}

/// The map tags and object kinds that the maps name and the world lacks.
fn plan_names(world: &World, source: &World, maps: &[String], plan: &mut ImportPlan) -> Outcome<()> {
   for list in [NameList::MapTags, NameList::ObjectKinds] {
      let known = list.of(&world.file().data());
      let mut named = Vec::new();

      for name in maps {
         let map = source.map(name)?;
         let data = map.data();

         if list == NameList::MapTags {
            let tags = data.entries("tags").iter().filter_map(Json::as_text);
            named.extend(tags.map(str::to_string));
         } else {
            let objects = data.entries("objects").iter();
            named.extend(
               objects
                  .filter_map(|object| object.text("kind"))
                  .map(str::to_string),
            );
         }
      }

      let mut added = distinct(named);
      added.retain(|name| !known.contains(name));
      plan.names.push((list, added));
   }

   Ok(())
}

fn behavior<'a>(world: &'a Json, name: &str) -> Option<&'a Json> {
   let behaviors = world.entries("behaviors").iter().rev();
   behaviors
      .into_iter()
      .find(|behavior| behavior.text("name") == Some(name))
}

fn named_only(name: &str) -> Json {
   Json::object([("name", name.into())])
}

/// The levels as the engine takes them, however each world writes them.
fn level_rules(world: &World) -> Option<Vec<(i64, bool, i64)>> {
   let levels = rules::read_elevations(&world.file().data()).ok()?;
   let rule = |level: rules::Elevation| (level.meets, level.keeps, level.priority);
   Some(levels.into_iter().map(rule).collect())
}

/// A name neither the world nor a file in its default place has.
fn free_name(name: &str, taken: &[String], world: &World, kind: &str) -> String {
   let is_free = |name: &String| {
      let file = world.file().folder().join(kind).join(format!("{name}.json"));
      !taken.contains(name) && !file.exists()
   };
   let numbered = (FIRST_COPY..).map(|number| format!("{name}_{number}"));
   let mut names = std::iter::once(name.to_string()).chain(numbered);
   names.find(is_free).expect("some number is free")
}

/// Whether two tilesets have the same content and the same pixels, whatever they and their images are called.
fn is_same_tileset(a: &DocumentRef, b: &DocumentRef) -> bool {
   let content = |document: &DocumentRef| {
      let mut data = document.data().clone();
      data.remove("id");
      data.remove("editor");

      for sheet in data.list_mut("sheets").into_iter().flatten() {
         if sheet.has("image") {
            sheet.set("image", Json::Null);
         }
      }

      data
   };
   let images = |document: &DocumentRef| -> Vec<_> {
      let data = document.data();
      let paths = data
         .entries("sheets")
         .iter()
         .filter_map(|sheet| sheet.text("image"));
      paths
         .map(|path| document.images().get(document.folder(), path))
         .collect()
   };
   content(a) == content(b) && images(a) == images(b)
}

/// Imports maps and tilesets, and gives lines that say what came along.
pub fn run(world: &World, source: &World, maps: &[String], tilesets: &[String]) -> Outcome<Vec<String>> {
   let plan = plan(world, source, maps, tilesets)?;
   let mut new_maps = IndexMap::new();

   for (name, new) in &plan.maps {
      new_maps.insert(new.clone(), new_map(source, name, new, &plan)?);
   }

   let file = world.file().clone();
   let lines = file.step("Import", || {
      let groups: Vec<(String, Vec<String>)> = plan
         .maps
         .iter()
         .filter_map(|(name, new)| Some((new.clone(), map_groups::group_of(&source.file().data(), name)?)))
         .collect();
      file.edit("Import", |data| {
         let theirs = source.file().data();
         add_definitions(data, &theirs, &plan);
         list_files(data, &plan);
         groups
            .iter()
            .filter(|(_, path)| !path.is_empty())
            .try_for_each(|(map, path)| put_in_group(data, map, path))?;
         start_on_first_map(data, &new_maps);
         Ok(())
      })?;

      for (name, place) in plan.tilesets.iter().filter(|(_, place)| !place.is_reused) {
         import_tileset(world, source, name, &place.name)?;
      }

      let names = script_names::of(world);
      let mut context = ImportContext {
         world,
         source,
         maps: &plan.maps,
         new_maps: &mut new_maps,
         names: &names,
      };
      let mut lines = Vec::new();

      for part in PARTS {
         lines.extend(part(&mut context)?);
      }

      for (name, data) in new_maps {
         let path = world.file().folder().join(format!("maps/{name}.json"));
         world.adopt_file(&path, MAP_SCHEMA, data)?;
      }

      Ok(lines)
   })?;

   let mut report = vec![plan.report()];
   report.extend(plan.notes);
   report.extend(lines);
   Ok(report)
}

/// A map of the source as it is in this world.
fn new_map(source: &World, name: &str, new: &str, plan: &ImportPlan) -> Outcome<Json> {
   let mut data = source.map(name)?.data().clone();
   let renamed = |tileset: &str| match plan.tilesets.get(tileset) {
      Some(place) => place.name.clone(),
      None => tileset.to_string(),
   };
   data.set("id", new);

   if !map_dictionary::uses_all(&data) {
      for metatile in data.list_or_new("metatiles") {
         if let Some((tileset, name)) = metatile.as_text().and_then(|text| text.split_once('/')) {
            *metatile = format!("{}/{name}", renamed(tileset)).into();
         }
      }
   }

   for tileset in data.list_mut("tilesets").into_iter().flatten() {
      if let Some(name) = tileset.as_text() {
         *tileset = renamed(name).into();
      }
   }

   // Without a list of its own a map's cells have the first behavior of its world, which may be another here.
   if !is_truthy(data.get("behaviors")) {
      let first = source.behavior_names().into_iter().next();
      data.set(
         "behaviors",
         Json::array([first.unwrap_or_else(|| DEFAULT_BEHAVIOR.to_string())]),
      );
   }

   Ok(data)
}

/// Adds the movement modes, behaviors and names the world lacks.
fn add_definitions(world: &mut Json, source: &Json, plan: &ImportPlan) {
   if !plan.modes.is_empty() {
      let mut modes = match world.list("vehicle_classes") {
         Some(listed) if !listed.is_empty() => listed.clone(),
         _ => modes::names(world).into_iter().map(Json::from).collect(),
      };
      let known = modes::names(source);
      let given = |name: &String| {
         let place = known.iter().position(|known| known == name);
         let mode = place.and_then(|place| source.entries("vehicle_classes").get(place));
         mode.cloned().unwrap_or_else(|| name.as_str().into())
      };
      modes.extend(plan.modes.iter().map(given));
      world.set("vehicle_classes", Json::Array(modes));
   }

   if !plan.behaviors.is_empty() {
      if !world.has("behaviors") {
         world.set("behaviors", Json::array([named_only(DEFAULT_BEHAVIOR)]));
      }

      let given = |name: &String| {
         behavior(source, name)
            .cloned()
            .unwrap_or_else(|| named_only(name))
      };
      world
         .list_or_new("behaviors")
         .extend(plan.behaviors.iter().map(given));
   }

   for (list, names) in plan.names.iter().filter(|(_, names)| !names.is_empty()) {
      world
         .list_or_new(list.key())
         .extend(names.iter().map(|name| Json::from(name.as_str())));
   }
}

fn list_files(world: &mut Json, plan: &ImportPlan) {
   let new_tilesets = plan.tilesets.values().filter(|place| !place.is_reused);

   for place in new_tilesets {
      let path = format!("tilesets/{}.json", place.name);
      world.object_or_new("tilesets").set(&place.name, path);
   }

   for name in plan.maps.values() {
      world.object_or_new("maps").set(name, format!("maps/{name}.json"));
   }
}

/// Puts a map into the group it had, making the groups the world lacks.
fn put_in_group(world: &mut Json, map: &str, path: &[String]) -> Outcome<()> {
   for depth in 1..=path.len() {
      if !map_groups::exists(world, &path[..depth]) {
         map_groups::add(world, &path[..depth - 1], &path[depth - 1])?;
      }
   }

   map_groups::move_map(world, map, path, None)
}

/// Gives a world without a start position one on its first imported map.
fn start_on_first_map(world: &mut Json, new_maps: &IndexMap<String, Json>) {
   let has_start = world.get("start").and_then(Json::as_object).is_some();
   let Some((name, map)) = new_maps.first().filter(|_| !has_start) else {
      return;
   };
   let cell = free_cell(map);
   world.set(
      "start",
      Json::object([
         ("map", name.as_str().into()),
         ("x", i64::from(cell.x).into()),
         ("y", i64::from(cell.y).into()),
         ("facing", "down".into()),
      ]),
   );
}

/// A painted cell of a map that can be stood on.
fn free_cell(map: &Json) -> Cell {
   for chunk in map_cells::chunks(map) {
      let Some(at) = map_cells::position(chunk) else {
         continue;
      };

      for (y, row) in chunk.entries("cells").iter().enumerate() {
         let row = row.as_array().map(Vec::as_slice).unwrap_or_default();
         let is_free = |cell: &Json| {
            let value = cell.as_integer();
            value.is_some_and(|value| AttributeField::Collision.get(value) == 0)
         };

         if let Some(x) = row.iter().position(is_free) {
            let side = CHUNK as i32;
            return Cell::new(at.x * side + x as i32, at.y * side + y as i32);
         }
      }
   }

   FALLBACK_START
}

/// Makes the document of an imported tileset, with its sheet images under free names.
fn import_tileset(world: &World, source: &World, name: &str, new: &str) -> Outcome<()> {
   let from = source.tileset(name)?;
   let path = world.file().folder().join(format!("tilesets/{new}.json"));
   let mut data = from.data().clone();
   let mut images = Vec::new();
   data.set("id", new);

   for (i, sheet) in data.list_mut("sheets").into_iter().flatten().enumerate() {
      let Some(image) = sheet.text("image").map(str::to_string) else {
         continue;
      };
      let is_indexed = is_truthy(sheet.get("indexed"));
      let Some(pixels) = from.images().get(from.folder(), &image) else {
         refuse!("tileset {name}: cannot read the sheet image {image}");
      };
      sheet.remove("image");
      images.push((i, image, pixels, is_indexed));
   }

   let document = world.adopt_file(&path, TILESET_SCHEMA, data)?;

   for (i, image, pixels, is_indexed) in images {
      let stem = Path::new(&image)
         .file_stem()
         .unwrap_or_default()
         .to_string_lossy();
      let used = crate::documents::image_paths(&document.data());
      let place = document
         .images()
         .unique_path(document.folder(), SHEET_FOLDER, &stem, &used);

      if is_indexed {
         // The palette of an indexed image is part of it, so its file is copied as it is.
         super::tilesets::copy_sheet(&from.folder().join(&image), &document.folder().join(&place))?;
      } else {
         document.images().add(&place, (*pixels).clone());
      }

      document.edit("Import", |data| {
         data.list_or_new("sheets")[i].set("image", place.as_str());
         Ok(())
      })?;
   }

   document.forget_steps();
   document.mark_unsaved();
   Ok(())
}

//! Wild encounters: the world's settings (methods, conditions, battle data), each map's encounter file and the file of
//! shared tables. The functions that take a manifest change it in place, inside a step of its document; the ones that
//! take the world open or make files.

mod findings;
mod following;
mod importing;
mod tables;

pub use findings::{Share, describe_slot, diagnostics, shares, slot_cells, slot_tables, weight_under};
pub use following::{Kind, remove, rename};
pub use importing::import;
pub use tables::{
   DEFAULT_RATE, EntryFields, TableChange, add_entry, add_shared, add_table, check_rate, entry_count,
   format_modifiers, format_rate, label, link_shared, move_entry, parse_modifiers, remove_entry,
   remove_table, set_entry, set_shared_rate, set_table, table, tables,
};

use std::path::PathBuf;

use super::{shown_plainly, tidied};
use crate::compilers::encounter_compiler::{DEFAULT_METHOD, SCHEMA, Species};
pub use crate::compilers::encounter_compiler::{
   MAX_CONDITIONS, MAX_ENTRIES, MAX_METHODS, MAX_SLOTS, TRIGGERS,
};
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::compilers::world::rules::vehicle_names;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::python_text::stripped;
use crate::refuse;
use crate::worlds::World;

/// The folder of new encounter files, beside the world file.
const FOLDER: &str = "encounters";

/// The file of shared tables a world gets, beside the world file.
const SHARED_FILE: &str = "encounters/shared.json";

/// The highest level without battle data.
const LEVEL_MAX_WITHOUT_BATTLE: i64 = 100;

/// The world's key of its methods.
const METHODS: &str = "encounter_methods";

/// The world's key of its conditions.
const CONDITIONS: &str = "encounter_conditions";

/// The trigger of methods that steps start, and of one that names none.
const STEP: &str = TRIGGERS[0];

// -- the world's settings ---------------------------------------------------------------------------------------------

/// The world's methods, or the one a world without its own has.
pub fn methods(world: &Json) -> Vec<Json> {
   match world.list(METHODS) {
      Some(methods) => methods.clone(),
      None => vec![default_method()],
   }
}

fn default_method() -> Json {
   Json::object([("name", DEFAULT_METHOD.into()), ("trigger", STEP.into())])
}

/// The methods' names, in their order.
pub fn method_names(world: &Json) -> Vec<String> {
   methods(world)
      .iter()
      .map(|method| shown_plainly(method.get("name")))
      .collect()
}

/// A method's trigger.
pub fn trigger_of(method: &Json) -> String {
   method.get("trigger").map_or(STEP.to_string(), plain)
}

/// The names of the methods that steps start.
pub fn step_methods(world: &Json) -> Vec<String> {
   methods(world)
      .iter()
      .filter(|method| trigger_of(method) == STEP)
      .map(|method| shown_plainly(method.get("name")))
      .collect()
}

/// The world's conditions, in the order of their bits.
pub fn conditions(world: &Json) -> Vec<String> {
   world.entries(CONDITIONS).iter().map(plain).collect()
}

/// The world's own list of methods; a world without one gets it.
fn methods_mut(world: &mut Json) -> &mut Vec<Json> {
   if world.list(METHODS).is_none() {
      world.set(METHODS, Json::Array(vec![default_method()]));
   }

   world.list_or_new(METHODS)
}

/// Which movement modes start a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vehicles<'a> {
   /// The ones it has now.
   Same,
   /// Every one.
   All,
   /// These.
   Named(&'a [String]),
}

/// Adds a method. With no movement modes, every one starts it.
pub fn add_method(world: &mut Json, name: &str, trigger: &str, vehicles: Option<&[String]>) -> Outcome<()> {
   let classes = vehicle_names(world);
   let methods = methods_mut(world);

   if stripped(name).is_empty() {
      refuse!("a method needs a name");
   }

   if methods.iter().any(|method| method.text("name") == Some(name)) {
      refuse!("there is a method {} already", repr_text(name));
   }

   if methods.len() >= MAX_METHODS {
      refuse!("a world has up to {MAX_METHODS} methods");
   }

   let mut method = Json::object([("name", name.into())]);
   set_method_fields(&mut method, trigger, vehicles, &classes)?;
   methods.push(method);
   Ok(())
}

fn set_method_fields(
   method: &mut Json,
   trigger: &str,
   vehicles: Option<&[String]>,
   classes: &[String],
) -> Outcome<()> {
   if !TRIGGERS.contains(&trigger) {
      refuse!("a method's trigger is {}", TRIGGERS.join(" or "));
   }

   method.set("trigger", trigger);
   method.remove("vehicles");
   let Some(vehicles) = vehicles else {
      return Ok(());
   };

   if trigger != STEP {
      refuse!("vehicles apply to step methods only");
   }

   if let Some(unknown) = vehicles.iter().find(|vehicle| !classes.contains(vehicle)) {
      refuse!(
         "no vehicle class {} (the world's: {})",
         repr_text(unknown),
         classes.join(", ")
      );
   }

   method.set("vehicles", Json::array(vehicles.iter().cloned()));
   Ok(())
}

/// Changes a method's trigger, or the movement modes that start it.
pub fn set_method(world: &mut Json, name: &str, trigger: Option<&str>, vehicles: Vehicles) -> Outcome<()> {
   let classes = vehicle_names(world);
   let mut methods = methods_mut(world).iter_mut();
   let Some(method) = methods.find(|method| method.text("name") == Some(name)) else {
      refuse!("no method {}", repr_text(name));
   };
   let trigger = match trigger.filter(|trigger| !trigger.is_empty()) {
      Some(trigger) => trigger.to_string(),
      None => trigger_of(method),
   };
   let own: Option<Vec<String>> = method
      .list("vehicles")
      .filter(|_| trigger == STEP)
      .map(|own| own.iter().map(plain).collect());
   let vehicles = match vehicles {
      Vehicles::Same => own.as_deref(),
      Vehicles::All => None,
      Vehicles::Named(vehicles) => Some(vehicles),
   };
   set_method_fields(method, &trigger, vehicles, &classes)
}

/// Adds a condition.
pub fn add_condition(world: &mut Json, name: &str) -> Outcome<()> {
   let conditions = world.list_or_new(CONDITIONS);

   if stripped(name).is_empty() {
      refuse!("a condition needs a name");
   }

   if conditions
      .iter()
      .any(|condition| condition.as_text() == Some(name))
   {
      refuse!("there is a condition {} already", repr_text(name));
   }

   if conditions.len() >= MAX_CONDITIONS {
      refuse!("a world has up to {MAX_CONDITIONS} conditions (one bit each)");
   }

   conditions.push(name.into());
   Ok(())
}

/// Names the battle manifest the species come from, by its path from the world file; none: the world has none.
pub fn set_battle(world: &mut Json, path: Option<&str>) {
   match path {
      Some(path) => world.set("battle", tidied(path)),
      None => {
         world.remove("battle");
      }
   }
}

/// The species encounters may name, in the order of their numbers, and the highest level.
pub fn species(world: &World) -> Outcome<(Vec<String>, i64)> {
   let named = world.file().data().text("battle").map(str::to_string);
   let Some(battle) = named else {
      return Ok((Vec::new(), LEVEL_MAX_WITHOUT_BATTLE));
   };
   let path = world.file().folder().join(battle);
   let species = Species::load(&path, world.current_sources())?;
   Ok((species.names, species.level_max))
}

// -- files ------------------------------------------------------------------------------------------------------------

/// Opens an encounter file with the world's documents. One that does not exist yet starts without tables.
fn open(world: &World, path: &std::path::Path) -> Outcome<DocumentRef> {
   let document = world.open_file(path, SCHEMA)?;
   let is_started = !path.exists() && document.data().entries("tables").is_empty();

   // A new file has its name before its tables.
   if is_started && document.data().has("id") {
      document.edit("Start", |file| {
         if let Some(tables) = file.remove("tables") {
            file.set("tables", tables);
         }

         Ok(())
      })?;
   }

   Ok(document)
}

/// A map's encounter file.
pub fn map_file(world: &World, map: &str) -> Option<PathBuf> {
   let file = world.map_head(map).encounters?;
   let path = world.file_of("maps", map)?;
   Some(resolved(&path.parent()?.join(file)))
}

/// A map's encounters; nothing for a map without a file of them.
pub fn map_document(world: &World, map: &str) -> Outcome<Option<DocumentRef>> {
   map_file(world, map).map(|path| open(world, &path)).transpose()
}

/// A map's encounters; a map without a file of them gets one, as a step of the map.
pub fn map_document_or_new(world: &World, map: &str) -> Outcome<DocumentRef> {
   if let Some(document) = map_document(world, map)? {
      return Ok(document);
   }

   let document = world.map(map)?;
   let folder = world.file().folder().join(FOLDER);
   let is_taken = |path: &PathBuf| path.exists() || world.documents().iter().any(|open| open.path() == path);
   let numbered = (1..).map(|number| format!("{map}_{number}.json"));
   let mut names = std::iter::once(format!("{map}.json")).chain(numbered);
   let path = names
      .find_map(|name| Some(resolved(&folder.join(name))).filter(|path| !is_taken(path)))
      .expect("some number is free");
   let relative = relative_to_folder(&path, document.folder());
   document.edit("Add encounters", |map| {
      map.set("encounters", relative);
      Ok(())
   })?;
   open(world, &path)
}

/// The file of the shared tables.
pub fn shared_file(world: &World) -> Option<PathBuf> {
   let file = world.file().data().text("encounter_tables")?.to_string();
   Some(resolved(&world.file().folder().join(file)))
}

/// The shared tables; nothing for a world without a file of them.
pub fn shared_document(world: &World) -> Outcome<Option<DocumentRef>> {
   shared_file(world).map(|path| open(world, &path)).transpose()
}

/// The shared tables; a world without a file of them gets one, as a step of the world.
pub fn shared_document_or_new(world: &World) -> Outcome<DocumentRef> {
   if let Some(document) = shared_document(world)? {
      return Ok(document);
   }

   world.file().edit("Add shared encounter tables", |world| {
      world.set("encounter_tables", SHARED_FILE);
      Ok(())
   })?;
   open(world, &resolved(&world.file().folder().join(SHARED_FILE)))
}

/// A shared table.
pub fn find_shared(world: &World, name: Option<&Json>) -> Outcome<Option<Json>> {
   let Some(shared) = shared_document(world)? else {
      return Ok(None);
   };
   let data = shared.data();
   Ok(tables(&data)
      .iter()
      .find(|table| table.get("name") == name)
      .cloned())
}

/// The rate and the entries a table rolls with: the shared one's for a table that uses one. A rate of its own counts
/// then, and a missing shared table has no entries.
pub fn rolled_with(world: &World, table: &Json) -> Outcome<(Option<Json>, Vec<Json>)> {
   if !table.has("table") {
      return Ok((table.get("rate").cloned(), table.entries("entries").to_vec()));
   }

   let shared = find_shared(world, table.get("table"))?.unwrap_or_default();
   let rate = table.get("rate").or(shared.get("rate")).cloned();
   Ok((rate, shared.entries("entries").to_vec()))
}

/// Copies the shared table a table uses into it, so that it can be changed on its own.
pub fn unlink_shared(world: &World, document: &DocumentRef, index: i64) -> Outcome<()> {
   let name = table(&document.data(), index)?.get("table").cloned();
   let Some(shared) = find_shared(world, name.as_ref())? else {
      refuse!(
         "no shared table {}",
         crate::compilers::manifests::shown(name.as_ref())
      );
   };
   document.edit("Copy shared table", |file| {
      tables::copy_shared(file, index, &shared)
   })
}

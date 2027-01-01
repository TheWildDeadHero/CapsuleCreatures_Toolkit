//! Encounters of imported maps: their tables come along, shared ones as their own, with the methods, conditions and
//! battle data they need.

use std::path::PathBuf;

use super::{
   DEFAULT_RATE, FOLDER, MAX_CONDITIONS, MAX_METHODS, SCHEMA, add_condition, add_method, conditions,
   map_document, method_names, methods, rolled_with, set_battle, shown_plainly, tables, trigger_of,
};
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::compilers::world::rules::vehicle_names;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;
use crate::worlds::World;
use crate::worlds::importer::ImportContext;

/// The tables of the imported maps by the maps' new names, and the methods and conditions they use.
#[derive(Default)]
struct Brought {
   files: Vec<(String, Vec<Json>)>,
   methods: Vec<String>,
   conditions: Vec<String>,
}

fn add_once(names: &mut Vec<String>, name: String) {
   if !names.contains(&name) {
      names.push(name);
   }
}

impl Brought {
   fn add_file(&mut self, source: &World, map: &str, new: &str) -> Outcome<()> {
      let Some(document) = map_document(source, map)? else {
         return Ok(());
      };
      let mut brought = tables(&document.data()).to_vec();

      for table in &mut brought {
         // The entries of a shared table come along in the table that uses it.
         if table.has("table") {
            let (rate, entries) = rolled_with(source, table)?;
            table.remove("table");
            table.set("rate", rate.unwrap_or(DEFAULT_RATE.into()));
            table.set("entries", Json::Array(entries));
         }

         add_once(&mut self.methods, shown_plainly(table.get("method")));

         for entry in table.entries("entries") {
            let named = entry.entries("requires").iter().chain(entry.entries("excludes"));
            let changing = entry
               .entries("modifiers")
               .iter()
               .filter_map(|modifier| modifier.get("when"));
            named
               .chain(changing)
               .for_each(|name| add_once(&mut self.conditions, plain(name)));
         }
      }

      self.files.push((new.to_string(), brought));
      Ok(())
   }
}

/// The battle manifest a world names.
fn battle_path(world: &World) -> Option<PathBuf> {
   let named = world.file().data().text("battle")?.to_string();
   Some(resolved(&world.file().folder().join(named)))
}

/// Brings the imported maps' encounters along.
pub fn import(context: &mut ImportContext) -> Outcome<Vec<String>> {
   let mut brought = Brought::default();

   for (map, new) in context.maps {
      if let Some(data) = context.new_maps.get_mut(new) {
         data.remove("encounters");
      }

      brought.add_file(context.source, map, new)?;
   }

   if brought.files.is_empty() {
      return Ok(Vec::new());
   }

   let mut line = format!(
      "encounters: tables of {}",
      brought
         .files
         .iter()
         .map(|(new, _)| new.as_str())
         .collect::<Vec<_>>()
         .join(", ")
   );

   for note in add_definitions(context, &brought)? {
      line += &format!("; {note}");
   }

   for (new, tables) in brought.files {
      write_file(context, &new, tables)?;
   }

   Ok(vec![line])
}

/// Gives the world what the tables use and it lacks.
fn add_definitions(context: &ImportContext, brought: &Brought) -> Outcome<Vec<String>> {
   let (world, source) = (context.world, context.source);
   let (own_methods, own_conditions) = {
      let data = world.file().data();
      (method_names(&data), conditions(&data))
   };
   let lacked = |names: &[String], own: &[String]| -> Vec<String> {
      names.iter().filter(|name| !own.contains(name)).cloned().collect()
   };
   let new_methods = lacked(&brought.methods, &own_methods);
   let new_conditions = lacked(&brought.conditions, &own_conditions);

   if own_methods.len() + new_methods.len() > MAX_METHODS {
      refuse!("the world would have more than {MAX_METHODS} encounter methods");
   }

   if own_conditions.len() + new_conditions.len() > MAX_CONDITIONS {
      refuse!("the world would have more than {MAX_CONDITIONS} encounter conditions");
   }

   let theirs = battle_path(source);
   let own = battle_path(world);
   let names_battle = world.file().data().given("battle").is_some();
   let mut lines = Vec::new();
   let battle = match &theirs {
      Some(theirs) if !names_battle => Some(relative_to_folder(theirs, world.file().folder())),
      Some(theirs) if own.as_ref() != Some(theirs) => {
         lines.push(
            "encounters: species are checked against this world's battle data (the source names other)"
               .to_string(),
         );
         None
      }
      _ => None,
   };

   world.file().edit("Import encounters", |data| {
      let classes = vehicle_names(data);
      let their_methods = methods(&source.file().data());

      for name in &new_methods {
         let theirs = their_methods
            .iter()
            .find(|method| method.text("name") == Some(name));
         let trigger = theirs.map_or("step".to_string(), trigger_of);
         let vehicles: Vec<String> = theirs
            .map_or(&[][..], |method| method.entries("vehicles"))
            .iter()
            .map(plain)
            .filter(|class| classes.contains(class))
            .collect();
         add_method(
            data,
            name,
            &trigger,
            (!vehicles.is_empty()).then_some(vehicles.as_slice()),
         )?;
      }

      for name in &new_conditions {
         add_condition(data, name)?;
      }

      if let Some(battle) = &battle {
         set_battle(data, Some(battle));
      }

      Ok(())
   })?;

   if !new_methods.is_empty() {
      lines.push(format!("encounter methods {}", new_methods.join(", ")));
   }

   if !new_conditions.is_empty() {
      lines.push(format!("encounter conditions {}", new_conditions.join(", ")));
   }

   lines.extend(battle.map(|battle| format!("battle data {battle} (from the source world)")));
   Ok(lines)
}

/// Gives a new map a file with its tables, under a name nothing has.
fn write_file(context: &mut ImportContext, new: &str, tables: Vec<Json>) -> Outcome<()> {
   const FIRST_COPY: usize = 2;
   let world = context.world;
   let folder = world.file().folder();
   let is_taken = |path: &PathBuf| path.exists() || world.documents().iter().any(|open| open.path() == path);
   let copies = (FIRST_COPY..).map(|number| format!("{new}_{number}.json"));
   let path = std::iter::once(format!("{new}.json"))
      .chain(copies)
      .map(|name| resolved(&folder.join(FOLDER).join(name)))
      .find(|path| !is_taken(path))
      .expect("some number is free");
   let name = path
      .file_stem()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned();

   // The map goes into the folder of maps.
   if let Some(map) = context.new_maps.get_mut(new) {
      map.set("encounters", relative_to_folder(&path, &folder.join("maps")));
   }

   let file = Json::object([
      ("schema", SCHEMA.into()),
      ("id", name.into()),
      ("tables", Json::Array(tables)),
   ]);
   world.adopt_file(&path, SCHEMA, file)?;
   Ok(())
}

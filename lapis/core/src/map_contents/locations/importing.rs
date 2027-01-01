//! The locations of imported maps: those the world lacks come along with their banner styles and the conditions their
//! previews name. What the world has stays as it is; images and sequences stay where they are.

use super::*;
use crate::compilers::location_compiler::MAX_LOCATIONS;
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::worlds::importer::ImportContext;

/// What comes along.
#[derive(Default)]
struct Import {
   /// The locations by their keys.
   locations: Vec<(String, Json)>,
   styles: Vec<String>,
   conditions: Vec<String>,
}

/// Brings the locations of the imported maps along.
pub fn import(context: &mut ImportContext) -> Outcome<Vec<String>> {
   let (world, source) = (context.world, context.source);
   let theirs = source.file().data();
   let mut wanted: Vec<String> = Vec::new();
   let mut in_none: Vec<&str> = Vec::new();

   for (name, map) in context.new_maps.iter_mut() {
      let Some(key) = map.given(LOCATION).map(plain) else {
         continue;
      };

      if locations(&world.file().data()).any(|(own, _)| *own == key) {
         continue;
      }

      if location(&theirs, &key).is_err() {
         in_none.push(name);
         map.remove(LOCATION);
      } else if !wanted.contains(&key) {
         wanted.push(key);
      }
   }

   let mut lines = Vec::new();

   if !in_none.is_empty() {
      lines.push(format!(
         "locations: maps {} named a location the source lacks; they are in none",
         in_none.join(", ")
      ));
   }

   if wanted.is_empty() {
      return Ok(lines);
   }

   if locations(&world.file().data()).count() + wanted.len() > MAX_LOCATIONS {
      refuse!("the world would have more than {MAX_LOCATIONS} locations");
   }

   let import = collect(world, source, &wanted)?;
   add_to(world, source, &import)?;
   let list = |what: &str, names: &[String]| match names.is_empty() {
      true => String::new(),
      false => format!(" ({what} {})", names.join(", ")),
   };
   lines.push(format!(
      "locations {}{}{}",
      wanted.join(", "),
      list("banner styles", &import.styles),
      list("encounter conditions", &import.conditions)
   ));
   Ok(lines)
}

/// A path of the source as the world names it.
fn moved(world: &World, source: &World, path: &str) -> Json {
   relative_to_folder(
      &resolved(&source.file().folder().join(path)),
      world.file().folder(),
   )
   .into()
}

fn collect(world: &World, source: &World, wanted: &[String]) -> Outcome<Import> {
   let (ours, theirs) = (world.file().data(), source.file().data());
   let known = conditions(&ours);
   let mut import = Import::default();

   for key in wanted {
      let mut location = location(&theirs, key)?.clone();

      if let Some(banner) = location.given("banner").map(plain)
         && style(&ours, &banner).is_none()
         && !import.styles.contains(&banner)
      {
         match style(&theirs, &banner).filter(|style| style.as_object().is_some()) {
            Some(_) => import.styles.push(banner),
            None => {
               location.remove("banner");
            }
         }
      }

      let entries = location
         .get_mut("preview")
         .and_then(|preview| preview.list_mut("sequences"));

      for entry in entries.into_iter().flatten() {
         if let Some(path) = entry.text("sequence").map(str::to_string) {
            entry.set("sequence", moved(world, source, &path));
         }

         for condition in conditions_of(entry) {
            if !known.contains(&condition) && !import.conditions.contains(&condition) {
               import.conditions.push(condition);
            }
         }
      }

      import.locations.push((key.clone(), location));
   }

   Ok(import)
}

fn add_to(world: &World, source: &World, import: &Import) -> Outcome<()> {
   let theirs = source.file().data();
   world.file().edit("Import locations", |data| {
      for name in &import.styles {
         let Some(mut style) = style(&theirs, name).cloned() else {
            continue;
         };

         if let Some(path) = style.text("frame").map(str::to_string) {
            style.set("frame", moved(world, source, &path));
         }

         data.object_or_new(STYLES).set(name, style);
      }

      if !import.conditions.is_empty() {
         let conditions = import.conditions.iter().map(|name| Json::from(name.as_str()));
         data.list_or_new(CONDITIONS).extend(conditions);
      }

      for (key, location) in &import.locations {
         data.object_or_new(LOCATIONS).set(key, location.clone());
      }

      Ok(())
   })
}

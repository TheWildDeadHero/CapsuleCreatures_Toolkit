//! Renaming and removing methods, conditions and shared tables: every file that names them follows.

use super::{
   CONDITIONS, METHODS, conditions, find_shared, map_document, method_names, methods, methods_mut,
   shared_document, tables,
};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::python_text::stripped;
use crate::refuse;
use crate::worlds::World;

/// What encounter files name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
   /// A method.
   Method,
   /// A condition.
   Condition,
   /// A shared table.
   Shared,
}

impl Kind {
   /// Its word in messages.
   pub fn text(self) -> &'static str {
      match self {
         Self::Method => "method",
         Self::Condition => "condition",
         Self::Shared => "shared",
      }
   }

   /// Whether a table names one.
   fn is_in(self, table: &Json, name: &str) -> bool {
      let names = |from: &Json, key: &str| from.text(key) == Some(name);

      match self {
         Self::Method => names(table, "method"),
         Self::Shared => names(table, "table"),
         Self::Condition => table.entries("entries").iter().any(|entry| {
            let lists = |key: &str| {
               entry
                  .entries(key)
                  .iter()
                  .any(|condition| condition.as_text() == Some(name))
            };
            let mut modifiers = entry.entries("modifiers").iter();
            lists("requires") || lists("excludes") || modifiers.any(|modifier| names(modifier, "when"))
         }),
      }
   }

   /// Gives a table another name for one.
   fn follow(self, table: &mut Json, old: &str, new: &str) {
      let follow = |from: &mut Json, key: &str| {
         if from.text(key) == Some(old) {
            from.set(key, new);
         }
      };

      match self {
         Self::Method => follow(table, "method"),
         Self::Shared => follow(table, "table"),
         Self::Condition => {
            for entry in table.list_mut("entries").into_iter().flatten() {
               for key in ["requires", "excludes"] {
                  let listed = entry.list_mut(key).into_iter().flatten();
                  listed
                     .filter(|condition| condition.as_text() == Some(old))
                     .for_each(|condition| *condition = new.into());
               }

               let modifiers = entry.list_mut("modifiers").into_iter().flatten();
               modifiers.for_each(|modifier| follow(modifier, "when"));
            }
         }
      }
   }
}

/// The files that name something, each with its map; the shared tables have none.
fn users(world: &World, kind: Kind, name: &str) -> Outcome<Vec<(Option<String>, DocumentRef)>> {
   let mut files = Vec::new();

   for map in world.map_names() {
      if let Some(document) = map_document(world, &map)? {
         files.push((Some(map), document));
      }
   }

   files.extend(shared_document(world)?.map(|document| (None, document)));
   files.retain(|(_, document)| {
      tables(&document.data())
         .iter()
         .any(|table| kind.is_in(table, name))
   });
   Ok(files)
}

fn shared_names(world: &World) -> Outcome<Vec<String>> {
   let shared = shared_document(world)?;
   let names = shared.map(|shared| {
      let data = shared.data();
      let named = tables(&data).iter().filter_map(|table| table.text("name"));
      named.map(str::to_string).collect()
   });
   Ok(names.unwrap_or_default())
}

/// Renames something everywhere, as a step of each changed document. Gives how many files changed.
pub fn rename(world: &World, kind: Kind, old: &str, new: &str) -> Outcome<usize> {
   let named = kind.text();

   if stripped(new).is_empty() {
      refuse!("names cannot be empty");
   }

   if old == new {
      return Ok(0);
   }

   let names = match kind {
      Kind::Method => method_names(&world.file().data()),
      Kind::Condition => conditions(&world.file().data()),
      Kind::Shared => shared_names(world)?,
   };

   if !names.iter().any(|name| name == old) {
      refuse!("no {named} {}", repr_text(old));
   }

   if names.iter().any(|name| name == new) {
      refuse!("there is a {named} {} already", repr_text(new));
   }

   let users = users(world, kind, old)?;
   let rename_in = |list: &mut Vec<Json>| {
      let own = list.iter_mut().find(|own| own.text("name") == Some(old));
      own.into_iter().for_each(|own| own.set("name", new));
      Ok(())
   };

   match kind {
      Kind::Method => world
         .file()
         .edit("Rename method", |world| rename_in(methods_mut(world)))?,
      Kind::Condition => world.file().edit("Rename condition", |world| {
         let mut conditions = world.list_or_new(CONDITIONS).iter_mut();

         if let Some(own) = conditions.find(|own| own.as_text() == Some(old)) {
            *own = new.into();
         }

         Ok(())
      })?,
      Kind::Shared => {
         if let Some(shared) = shared_document(world)? {
            shared.edit("Rename shared table", |file| {
               rename_in(file.list_or_new("tables"))
            })?;
         }
      }
   }

   for (_, document) in &users {
      document.edit(&format!("Rename {named}"), |file| {
         let tables = file.list_mut("tables").into_iter().flatten();
         tables.for_each(|table| kind.follow(table, old, new));
         Ok(())
      })?;
   }

   Ok(1 + users.len())
}

/// Removes something that no file names, as one step.
pub fn remove(world: &World, kind: Kind, name: &str) -> Outcome<()> {
   let users = users(world, kind, name)?;
   let shown = repr_text(name);

   if !users.is_empty() {
      let places = users.iter().map(|(map, _)| match map {
         Some(map) => format!("map {map}"),
         None => "shared tables".to_string(),
      });
      refuse!(
         "the {} {shown} is used by {}",
         kind.text(),
         places.collect::<Vec<_>>().join(", ")
      );
   }

   let is_named = |own: &Json| own.text("name") == Some(name);

   match kind {
      Kind::Method => {
         let methods = methods(&world.file().data());

         if !methods.iter().any(is_named) {
            refuse!("no method {shown}");
         }

         if methods.len() == 1 {
            refuse!("a world keeps at least one method");
         }

         world.file().edit("Remove method", |world| {
            world.list_or_new(METHODS).retain(|method| !is_named(method));
            Ok(())
         })
      }
      Kind::Condition => {
         if !conditions(&world.file().data()).iter().any(|own| own == name) {
            refuse!("no condition {shown}");
         }

         world.file().edit("Remove condition", |world| {
            let conditions = world.list_or_new(CONDITIONS);

            if let Some(place) = conditions.iter().position(|own| own.as_text() == Some(name)) {
               conditions.remove(place);
            }

            Ok(())
         })
      }
      Kind::Shared => {
         let shared = shared_document(world)?;

         match shared {
            Some(shared) if find_shared(world, Some(&name.into()))?.is_some() => {
               shared.edit("Remove shared table", |file| {
                  file.list_or_new("tables").retain(|table| !is_named(table));
                  Ok(())
               })
            }
            _ => refuse!("no shared table {shown}"),
         }
      }
   }
}

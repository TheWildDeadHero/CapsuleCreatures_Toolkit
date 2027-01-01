//! The names a world gives its objects and maps: kinds of objects, tags of maps and kinds of maps.

use super::{check_field, guarded};
use crate::compilers::world::rules;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::python_text;
use crate::refuse;
use crate::worlds::battle_targets::{self, TargetKind};
use crate::worlds::field::fade_rules;
use crate::worlds::{World, regions};

/// A map's list of tags.
pub(super) const TAGS_KEY: &str = "tags";

/// The kind of a map, and of an object.
pub(super) const KIND_KEY: &str = "kind";

/// A list of names in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameList {
   /// Kinds of objects, for actions on them.
   ObjectKinds,
   /// Tags of maps, for actions on them.
   MapTags,
   /// Kinds of maps, for the fades between them.
   MapKinds,
}

impl NameList {
   /// Every list.
   pub const ALL: [Self; 3] = [Self::ObjectKinds, Self::MapTags, Self::MapKinds];

   /// Its key in the world.
   pub fn key(self) -> &'static str {
      match self {
         Self::ObjectKinds => "object_kinds",
         Self::MapTags => "map_tags",
         Self::MapKinds => "map_kinds",
      }
   }

   /// How the battle's field actions target its names.
   pub fn target(self) -> Option<TargetKind> {
      match self {
         Self::ObjectKinds => Some(TargetKind::Object),
         Self::MapTags => Some(TargetKind::Tag),
         Self::MapKinds => None,
      }
   }

   /// The rules of the world's tree that name its names.
   fn tree_rules(self) -> &'static [&'static str] {
      match self {
         Self::ObjectKinds => &[],
         Self::MapTags => &["tags"],
         Self::MapKinds => &["kind", "fade_rules"],
      }
   }

   /// The names; none while the list is wrong.
   pub fn of(self, world: &Json) -> Vec<String> {
      let read = match self {
         Self::ObjectKinds => rules::object_kinds(world),
         Self::MapTags => rules::map_tags(world),
         Self::MapKinds => rules::map_kinds(world),
      };
      read.unwrap_or_default()
   }

   fn has(self, world: &Json, name: &str) -> bool {
      world
         .entries(self.key())
         .iter()
         .any(|known| known.as_text() == Some(name))
   }
}

/// The world's maps that can be read.
pub(super) fn maps(world: &World) -> Vec<(String, DocumentRef)> {
   let read = |name: String| world.map(&name).ok().map(|map| (name, map));
   world.map_names().into_iter().filter_map(read).collect()
}

fn is_of_kind(entry: &Json, kind: &str) -> bool {
   entry.text(KIND_KEY) == Some(kind)
}

/// What uses a name: maps, objects ("MAP: OBJECT"), fade rules and the battle's field actions.
pub fn users(world: &World, list: NameList, name: &str) -> Vec<String> {
   let mut users = Vec::new();

   for (map, document) in maps(world) {
      let data = document.data();

      match list {
         NameList::ObjectKinds => {
            let objects = data.entries("objects").iter();
            users.extend(objects.filter(|object| is_of_kind(object, name)).map(|object| {
               let name = object.get("name").map_or("None".to_string(), rules::plain_text);
               format!("{map}: {name}")
            }));
         }
         NameList::MapTags if has_tag(&data, name) => users.push(map),
         NameList::MapKinds if is_of_kind(&data, name) => users.push(map),
         _ => {}
      }
   }

   if list == NameList::MapKinds {
      let own = maps(world)
         .into_iter()
         .filter(|(_, document)| fade_rules::are_naming(&document.data(), name));
      users.extend(own.map(|(map, _)| format!("{map} fade rules")));
      users.extend(fade_rules::naming(&world.file().data(), name));
   }

   users.extend(regions::rule_users(&world.file().data(), list.tree_rules(), name));

   if let Some(target) = list.target() {
      users.extend(battle_targets::users(world.file().path(), target, name));
   }

   users
}

fn has_tag(map: &Json, tag: &str) -> bool {
   map.entries(TAGS_KEY)
      .iter()
      .any(|given| given.as_text() == Some(tag))
}

/// Adds a name.
pub fn add(world: &mut Json, list: NameList, name: &str) -> Outcome<()> {
   let name = python_text::stripped(name);

   if name.is_empty() {
      refuse!("a name is needed");
   }

   if list.has(world, name) {
      refuse!("there is already {} in {}", repr_text(name), list.key());
   }

   guarded(world, check_field, |world| {
      world.list_or_new(list.key()).push(name.into());
      Ok(())
   })
}

/// Removes a name that nothing uses.
pub fn remove(world: &World, list: NameList, name: &str) -> Outcome<()> {
   if !list.has(&world.file().data(), name) {
      refuse!("no {} in {}", repr_text(name), list.key());
   }

   let users = users(world, list, name);

   if !users.is_empty() {
      refuse!("{} is used by {}", repr_text(name), users.join(", "));
   }

   world.file().edit(&format!("Remove {name}"), |world| {
      guarded(world, check_field, |world| {
         let names = world.list_or_new(list.key());

         if let Some(found) = names.iter().position(|known| known.as_text() == Some(name)) {
            names.remove(found);
         }

         Ok(())
      })
   })
}

/// Renames a name; the maps and the fade rules follow, as one step. Gives the maps that follow. The battle's field
/// actions follow when the world is saved, so what is on disk always fits together.
pub fn rename(world: &World, list: NameList, old: &str, new: &str) -> Outcome<Vec<String>> {
   let new = python_text::stripped(new);
   let file = world.file();

   if !list.has(&file.data(), old) {
      refuse!("no {} in {}", repr_text(old), list.key());
   }

   if new.is_empty() || (new != old && list.has(&file.data(), new)) {
      refuse!("{} is empty or taken", repr_text(new));
   }

   file.step(&format!("Rename {old}"), || {
      file.edit("Rename", |world| {
         guarded(world, check_field, |world| {
            replace_first(world.list_or_new(list.key()), old, new);
            regions::rename_in_rules(world, list.tree_rules(), old, new);

            if list == NameList::MapKinds {
               fade_rules::rename_kind(world, old, new);
            }

            Ok(())
         })
      })?;
      follow_in_maps(world, list, old, new)
   })
}

fn replace_first(names: &mut [Json], old: &str, new: &str) {
   if let Some(found) = names.iter_mut().find(|name| name.as_text() == Some(old)) {
      *found = new.into();
   }
}

fn follow_in_maps(world: &World, list: NameList, old: &str, new: &str) -> Outcome<Vec<String>> {
   let mut changed = Vec::new();

   for (name, map) in maps(world) {
      let (label, uses) = {
         let data = map.data();

         match list {
            NameList::ObjectKinds => {
               let objects = data.entries("objects");
               (
                  "Rename object kind",
                  objects.iter().any(|object| is_of_kind(object, old)),
               )
            }
            NameList::MapTags => ("Rename map tag", has_tag(&data, old)),
            NameList::MapKinds => {
               let uses = is_of_kind(&data, old) || fade_rules::are_naming(&data, old);
               ("Rename map kind", uses)
            }
         }
      };

      if !uses {
         continue;
      }

      map.edit(label, |data| {
         match list {
            NameList::ObjectKinds => data
               .list_or_new("objects")
               .iter_mut()
               .filter(|object| is_of_kind(object, old))
               .for_each(|object| object.set(KIND_KEY, new)),
            NameList::MapTags => replace_first(data.list_or_new(TAGS_KEY), old, new),
            NameList::MapKinds => {
               if is_of_kind(data, old) {
                  data.set(KIND_KEY, new);
               }

               fade_rules::rename_kind(data, old, new);
            }
         }

         Ok(())
      })?;
      changed.push(name);
   }

   Ok(changed)
}

//! The battle data's field actions that act on names of the world: object kinds and map tags. They follow renames
//! when the world is saved, and a name they act on is not removed.

use std::path::{Path, PathBuf};

use super::field::names::NameList;
use super::game_file;
use crate::compilers::world::rules::plain_text;
use crate::documents::{Document, DocumentRef};
use crate::error::Outcome;
use crate::json::{self, Json};

/// The project's key of the battle data.
const BATTLE_KEY: &str = "battle";

const STRUCTURE_KEY: &str = "structure";
const STRUCTURE_SCHEMA: &str = "capsule.structure/1";
const ACTIONS_KEY: &str = "field_actions";
const TARGET_KEY: &str = "target";

/// What a field action acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
   /// Objects of a kind.
   Object,
   /// Maps with a tag.
   Tag,
}

impl TargetKind {
   fn key(self) -> &'static str {
      match self {
         Self::Object => "object",
         Self::Tag => "tag",
      }
   }

   fn is_target(self, action: &Json, name: &str) -> bool {
      action
         .get(TARGET_KEY)
         .is_some_and(|target| target.text(self.key()) == Some(name))
   }
}

/// The structure manifest of the battle data of the game a world is in.
fn structure_file(world: &Path) -> Option<PathBuf> {
   let battle = game_file::named_by_game(world, BATTLE_KEY)?;
   let named = json::load(&battle).ok()?;
   let path = battle.parent()?.join(named.text(STRUCTURE_KEY)?);
   path.is_file().then_some(path)
}

fn describe(structure: &Json, kind: TargetKind, name: &str) -> Vec<String> {
   let actions = structure.entries(ACTIONS_KEY).iter();
   let text = |action: &Json| {
      let name = action.get("name").map_or("None".to_string(), plain_text);
      format!("field action {name}")
   };
   actions
      .filter(|action| kind.is_target(action, name))
      .map(text)
      .collect()
}

/// The field actions that act on a name, as "field action NAME".
pub fn users(world: &Path, kind: TargetKind, name: &str) -> Vec<String> {
   let structure = structure_file(world).and_then(|path| json::load(&path).ok());
   structure
      .map(|structure| describe(&structure, kind, name))
      .unwrap_or_default()
}

/// Rewrites the field actions that act on a renamed name. Gives those rewritten.
fn follow(structure: &DocumentRef, kind: TargetKind, old: &str, new: &str) -> Outcome<Vec<String>> {
   let hits = describe(&structure.data(), kind, old);

   if !hits.is_empty() {
      structure.edit("Follow the world's rename", |data| {
         data
            .list_or_new(ACTIONS_KEY)
            .iter_mut()
            .filter(|action| kind.is_target(action, old))
            .for_each(|action| action.object_or_new(TARGET_KEY).set(kind.key(), new));
         Ok(())
      })?;
      structure.save()?;
   }

   Ok(hits)
}

/// The names of the world file on disk that field actions can act on.
pub(super) struct SavedNames([Vec<Json>; 2]);

/// The lists whose names field actions act on.
const LISTS: [(NameList, TargetKind); 2] = [
   (NameList::ObjectKinds, TargetKind::Object),
   (NameList::MapTags, TargetKind::Tag),
];

impl SavedNames {
   pub(super) fn read(world: &Path) -> Self {
      let data = json::load(world).unwrap_or(Json::Null);
      Self(LISTS.map(|(list, _)| {
         let names = data.entries(list.key()).iter();
         names.filter(|name| name.as_text().is_some()).cloned().collect()
      }))
   }

   /// Lets the field actions follow the names that changed since, after the world was saved. A rename keeps its
   /// place in the list, so a new name where an old one is gone is one. Gives "field action NAME: OLD -> NEW".
   pub(super) fn follow_renames(self, world: &Path) -> Outcome<Vec<String>> {
      let now = Self::read(world);
      let mut followed = Vec::new();

      for ((_, kind), (before, after)) in LISTS.into_iter().zip(self.0.iter().zip(&now.0)) {
         if before.len() != after.len() {
            continue;
         }

         let renamed = before
            .iter()
            .zip(after)
            .filter(|(old, new)| old != new && !after.contains(old) && !before.contains(new));

         for (old, new) in renamed.map(|(old, new)| (plain_text(old), plain_text(new))) {
            let Some(path) = structure_file(world) else {
               continue;
            };
            let Ok(structure) = Document::open(&path, STRUCTURE_SCHEMA) else {
               continue;
            };
            let hits = follow(&structure, kind, &old, &new)?;
            followed.extend(hits.into_iter().map(|place| format!("{place}: {old} -> {new}")));
         }
      }

      Ok(followed)
   }
}

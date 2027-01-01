//! What world-wide views need of a map without opening it: a large world has hundreds of maps.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use super::World;
use super::map_dictionary;
use crate::json::{self, Json};

/// The light part of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapHead {
   /// The tilesets it draws from.
   pub tilesets: Vec<String>,
   /// Whether its dictionary is every metatile of them.
   pub uses_all: bool,
   /// The location it is in.
   pub location: Option<Json>,
   /// Its encounter file.
   pub encounters: Option<String>,
   /// Its override sets.
   pub override_sets: Vec<String>,
}

impl MapHead {
   fn of(map: &Json) -> Self {
      let text = |key: &str| map.text(key).map(str::to_string);
      let sets = map.entries("override_sets").iter();
      Self {
         tilesets: map_dictionary::tilesets(map, &[]),
         uses_all: map_dictionary::uses_all(map),
         location: map.given("location").cloned(),
         encounters: text("encounters"),
         override_sets: sets
            .filter_map(|set| set.text("name"))
            .map(str::to_string)
            .collect(),
      }
   }
}

/// The heads read from files, with the files' times.
#[derive(Default)]
pub(super) struct MapHeads(RefCell<HashMap<PathBuf, (SystemTime, MapHead)>>);

impl World {
   /// The light part of a map: an open map's as it is now, another's read once per change of its file. A map that
   /// cannot be read has nothing.
   pub fn map_head(&self, name: &str) -> MapHead {
      let Some(path) = self.file_of("maps", name) else {
         return MapHead::default();
      };

      if let Some(open) = self.open_document(&path) {
         return MapHead::of(&open.data());
      }

      let Ok(time) = path.metadata().and_then(|found| found.modified()) else {
         return MapHead::default();
      };

      if let Some((known, head)) = self.map_heads.0.borrow().get(&path)
         && *known == time
      {
         return head.clone();
      }

      let head = json::load(&path).map(|map| MapHead::of(&map)).unwrap_or_default();
      self.map_heads.0.borrow_mut().insert(path, (time, head.clone()));
      head
   }

   /// The tilesets maps load together with one, in their order: the list most maps that use it have. A fixed
   /// tileset's metatiles may draw tiles another one places, so its pictures are drawn with them.
   pub fn companions(&self, tileset: &str) -> Vec<String> {
      let known = self.tileset_names();
      let mut counts: Vec<(Vec<String>, usize)> = Vec::new();

      for map in self.map_names() {
         let mut used = self.map_head(&map).tilesets;
         used.retain(|name| known.contains(name));

         if !used.iter().any(|name| name == tileset) {
            continue;
         }

         match counts.iter_mut().find(|(list, _)| *list == used) {
            Some((_, count)) => *count += 1,
            None => counts.push((used, 1)),
         }
      }

      // Of lists used as often, the first in sort order.
      counts.sort_by(|(a, a_count), (b, b_count)| b_count.cmp(a_count).then_with(|| a.cmp(b)));
      let most_common = counts.into_iter().next().map(|(list, _)| list);
      most_common.unwrap_or_else(|| vec![tileset.to_string()])
   }
}

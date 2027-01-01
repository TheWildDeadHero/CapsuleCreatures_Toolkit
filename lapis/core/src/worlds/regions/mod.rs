//! The worlds, regions and subregions of a world manifest, as an editor changes them, and the rules each level gives
//! its maps. A level is addressed by its kind and its name, which is unique among its kind. Every map of a world with
//! a tree is in exactly one subregion, and the edits here keep that true.
//!
//! Functions that change a manifest belong inside its document's `edit()`.

mod building;
mod rules;

pub use building::from_map_groups;
pub use rules::{
   RuleRow, level_rows, map_rows, own_rule, rename_in_rules, rule_of, rule_users, set_map_rule, set_rule,
};

use std::collections::HashSet;

pub use crate::compilers::world::tree::LevelKind;
use crate::compilers::world::tree::{ADVANCED_KEY, DUPLICATES_KEY, TREE_KEY, is_level_name};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// A level's key of the name a player sees.
const LABEL_KEY: &str = "label";

/// A subregion's key of its maps.
const MAPS_KEY: &str = "maps";

/// A level or a map in a list of the world's maps by the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelNode {
   /// The level's kind; none for a map.
   pub kind: Option<LevelKind>,
   /// Its name.
   pub name: String,
   /// What is in it.
   pub children: Vec<LevelNode>,
}

/// Where a level is: its place among the worlds, its world's regions and its region's subregions.
#[derive(Clone, Copy, Debug)]
struct Place {
   world: usize,
   region: Option<usize>,
   subregion: Option<usize>,
}

impl Place {
   fn get(self, manifest: &Json) -> Option<&Json> {
      let mut level = manifest.entries(TREE_KEY).get(self.world)?;

      if let Some(region) = self.region {
         level = level.entries(LevelKind::World.children_key()).get(region)?;
      }

      if let Some(subregion) = self.subregion {
         level = level.entries(LevelKind::Region.children_key()).get(subregion)?;
      }

      Some(level)
   }

   fn get_mut(self, manifest: &mut Json) -> Option<&mut Json> {
      let mut level = manifest.list_mut(TREE_KEY)?.get_mut(self.world)?;

      if let Some(region) = self.region {
         level = level.list_mut(LevelKind::World.children_key())?.get_mut(region)?;
      }

      if let Some(subregion) = self.subregion {
         level = level
            .list_mut(LevelKind::Region.children_key())?
            .get_mut(subregion)?;
      }

      Some(level)
   }

   fn above(self) -> Option<Self> {
      match (self.region, self.subregion) {
         (None, _) => None,
         (_, None) => Some(Self { region: None, ..self }),
         _ => Some(Self {
            subregion: None,
            ..self
         }),
      }
   }

   /// Its place in the list of the level above.
   fn index(self) -> usize {
      self.subregion.or(self.region).unwrap_or(self.world)
   }
}

/// The place of every level of a kind, in tree order.
fn places(manifest: &Json, kind: LevelKind) -> Vec<Place> {
   let mut found: Vec<Place> = Vec::new();
   let inside = |place: Place, kind: LevelKind| {
      let level = place.get(manifest);
      let children = level.map_or(&[][..], |level| level.entries(kind.children_key()));
      children
         .iter()
         .enumerate()
         .filter(|(_, child)| child.as_object().is_some())
         .map(|(at, _)| at)
   };

   for (world, level) in manifest.entries(TREE_KEY).iter().enumerate() {
      if level.as_object().is_none() {
         continue;
      }

      let at_world = Place {
         world,
         region: None,
         subregion: None,
      };

      if kind == LevelKind::World {
         found.push(at_world);
         continue;
      }

      for region in inside(at_world, LevelKind::World) {
         let at_region = Place {
            region: Some(region),
            ..at_world
         };

         if kind == LevelKind::Region {
            found.push(at_region);
            continue;
         }

         found.extend(inside(at_region, LevelKind::Region).map(|subregion| Place {
            subregion: Some(subregion),
            ..at_region
         }));
      }
   }

   found
}

fn place_of(manifest: &Json, kind: LevelKind, name: &str) -> Option<Place> {
   let is_it = |place: &Place| place.get(manifest).and_then(|level| level.text("name")) == Some(name);
   places(manifest, kind).into_iter().find(is_it)
}

/// The place of a level that has to be there.
fn known_place(manifest: &Json, kind: LevelKind, name: &str) -> Outcome<Place> {
   match place_of(manifest, kind, name) {
      Some(place) => Ok(place),
      None => refuse!("no {} {}", kind.text(), repr_text(name)),
   }
}

/// A level that has to be there, to change.
fn level_mut<'a>(manifest: &'a mut Json, kind: LevelKind, name: &str) -> Outcome<&'a mut Json> {
   let place = known_place(manifest, kind, name)?;

   match place.get_mut(manifest) {
      Some(level) => Ok(level),
      None => refuse!("no {} {}", kind.text(), repr_text(name)),
   }
}

fn name_of(level: &Json) -> String {
   level.text("name").unwrap_or_default().to_string()
}

fn holds(subregion: &Json, map: &str) -> bool {
   subregion
      .entries(MAPS_KEY)
      .iter()
      .any(|held| held.as_text() == Some(map))
}

// -- reading ---------------------------------------------------------------------------------------------------------

/// Whether the world has a tree.
pub fn has_tree(manifest: &Json) -> bool {
   !manifest.entries(TREE_KEY).is_empty()
}

/// Every level of a kind, in tree order.
pub fn levels(manifest: &Json, kind: LevelKind) -> Vec<&Json> {
   places(manifest, kind)
      .into_iter()
      .filter_map(|place| place.get(manifest))
      .collect()
}

/// The names of the levels of a kind, in tree order.
pub fn level_names(manifest: &Json, kind: LevelKind) -> Vec<String> {
   levels(manifest, kind).into_iter().map(name_of).collect()
}

/// A level by its kind and name.
pub fn find<'a>(manifest: &'a Json, kind: LevelKind, name: &str) -> Option<&'a Json> {
   place_of(manifest, kind, name)?.get(manifest)
}

/// The name of the level a level is in.
pub fn parent_of(manifest: &Json, kind: LevelKind, name: &str) -> Option<String> {
   let above = place_of(manifest, kind, name)?.above()?;
   above.get(manifest).map(name_of)
}

/// The subregion a map is in.
pub fn subregion_of(manifest: &Json, map: &str) -> Option<String> {
   chain(manifest, map).map(|[_, _, subregion]| subregion)
}

/// A map's world, region and subregion; nothing for a map that is in none.
pub fn chain(manifest: &Json, map: &str) -> Option<[String; 3]> {
   let is_there = |place: &Place| place.get(manifest).is_some_and(|subregion| holds(subregion, map));
   let subregion = places(manifest, LevelKind::Subregion)
      .into_iter()
      .find(is_there)?;
   let region = subregion.above()?;
   let name = |place: Place| place.get(manifest).map(name_of);
   Some([name(region.above()?)?, name(region)?, name(subregion)?])
}

/// The name a player sees of a level.
pub fn label_of(level: &Json) -> Option<&str> {
   level.text(LABEL_KEY)
}

/// Whether the world lets shown names (locations' names, levels' labels) repeat.
pub fn duplicates_allowed(manifest: &Json) -> bool {
   let setting = manifest
      .get(ADVANCED_KEY)
      .and_then(|settings| settings.get(DUPLICATES_KEY));
   setting.and_then(Json::as_bool) == Some(true)
}

/// The world's maps by the tree, for lists of maps; maps in no subregion come last.
pub fn map_tree(manifest: &Json, map_names: &[String]) -> Vec<LevelNode> {
   let known: HashSet<&str> = map_names.iter().map(String::as_str).collect();
   let mut listed: HashSet<String> = HashSet::new();
   let worlds = manifest.entries(TREE_KEY).iter();
   let mut nodes: Vec<LevelNode> = worlds
      .filter(|world| world.as_object().is_some())
      .map(|world| level_node(world, LevelKind::World, &known, &mut listed))
      .collect();
   let left = map_names.iter().filter(|map| !listed.contains(*map));
   nodes.extend(left.map(|map| map_node(map)));
   nodes
}

fn map_node(name: &str) -> LevelNode {
   LevelNode {
      kind: None,
      name: name.to_string(),
      children: Vec::new(),
   }
}

fn level_node(
   level: &Json,
   kind: LevelKind,
   known: &HashSet<&str>,
   listed: &mut HashSet<String>,
) -> LevelNode {
   let held = level.entries(kind.children_key()).iter();
   let children = match below(kind) {
      None => {
         let maps: Vec<&str> = held
            .filter_map(Json::as_text)
            .filter(|map| known.contains(map) && !listed.contains(*map))
            .collect();
         listed.extend(maps.iter().map(ToString::to_string));
         maps.into_iter().map(map_node).collect()
      }
      Some(below) => held
         .filter(|child| child.as_object().is_some())
         .map(|child| level_node(child, below, known, listed))
         .collect(),
   };
   LevelNode {
      kind: Some(kind),
      name: name_of(level),
      children,
   }
}

/// The kind of what a level holds; none for a subregion, which holds maps.
fn below(kind: LevelKind) -> Option<LevelKind> {
   LevelKind::ALL
      .into_iter()
      .find(|below| below.above() == Some(kind))
}

// -- levels ----------------------------------------------------------------------------------------------------------

/// Refuses a name that is none, or that another level of the kind has (the one at a place is left out).
fn check_name(manifest: &Json, kind: LevelKind, name: &str, renamed: Option<usize>) -> Outcome<()> {
   let what = kind.text();

   if !is_level_name(name) {
      refuse!(
         "a {what} name is letters, digits and underscores, starting with a letter: {}",
         repr_text(name)
      );
   }

   let taken = levels(manifest, kind)
      .into_iter()
      .enumerate()
      .any(|(at, level)| Some(at) != renamed && level.text("name") == Some(name));

   if taken {
      refuse!("there is already a {what} named {}", repr_text(name));
   }

   Ok(())
}

/// Adds an empty level: a region into a world, a subregion into a region.
pub fn add_level(manifest: &mut Json, kind: LevelKind, name: &str, parent: Option<&str>) -> Outcome<()> {
   check_name(manifest, kind, name, None)?;
   let level = Json::object([("name", name.into())]);
   let Some(above) = kind.above() else {
      manifest.list_or_new(TREE_KEY).push(level);
      return Ok(());
   };
   let place = place_of(manifest, above, parent.unwrap_or_default());

   match place.and_then(|place| place.get_mut(manifest)) {
      Some(holder) => holder.list_or_new(above.children_key()).push(level),
      None => refuse!(
         "no {} {} to put the {} in",
         above.text(),
         repr(&parent.into()),
         kind.text()
      ),
   }

   Ok(())
}

/// Renames a level.
pub fn rename_level(manifest: &mut Json, kind: LevelKind, name: &str, new: &str) -> Outcome<()> {
   known_place(manifest, kind, name)?;
   let is_it = |level: &&Json| level.text("name") == Some(name);
   let renamed = levels(manifest, kind).iter().position(is_it);
   check_name(manifest, kind, new, renamed)?;
   level_mut(manifest, kind, name)?.set("name", new);
   Ok(())
}

/// The maps in a level and in the levels under it.
fn maps_under(level: &Json, kind: LevelKind) -> Vec<String> {
   let held = level.entries(kind.children_key()).iter();

   match below(kind) {
      None => held.filter_map(Json::as_text).map(str::to_string).collect(),
      Some(below) => held.flat_map(|child| maps_under(child, below)).collect(),
   }
}

/// Removes a level that holds no map. The last world takes the tree with it.
pub fn remove_level(manifest: &mut Json, kind: LevelKind, name: &str) -> Outcome<()> {
   let place = known_place(manifest, kind, name)?;
   let held = place
      .get(manifest)
      .map(|level| maps_under(level, kind))
      .unwrap_or_default();

   if !held.is_empty() {
      refuse!(
         "{} {} still holds {}: move them to another subregion first",
         kind.text(),
         repr_text(name),
         held.join(", ")
      );
   }

   let holder = match (place.above(), kind.above()) {
      (Some(above), Some(kind)) => above
         .get_mut(manifest)
         .and_then(|level| level.list_mut(kind.children_key())),
      _ => manifest.list_mut(TREE_KEY),
   };

   if let Some(holder) = holder {
      holder.remove(place.index());
   }

   if !has_tree(manifest) {
      manifest.remove(TREE_KEY);
   }

   Ok(())
}

/// Sets the name a player sees of a level; a blank one, or none, takes it off. Whether it may repeat is the
/// compiler's to say.
pub fn set_label(manifest: &mut Json, kind: LevelKind, name: &str, label: Option<&str>) -> Outcome<()> {
   let level = level_mut(manifest, kind, name)?;

   match label.filter(|label| !stripped(label).is_empty()) {
      Some(label) => level.set(LABEL_KEY, label),
      None => {
         level.remove(LABEL_KEY);
      }
   }

   Ok(())
}

/// Lets shown names repeat, or not. Off takes the setting out, and an advanced configuration left empty with it.
pub fn set_duplicates_allowed(manifest: &mut Json, is_on: bool) {
   if is_on {
      manifest.object_or_new(ADVANCED_KEY).set(DUPLICATES_KEY, true);
      return;
   }

   let Some(settings) = manifest
      .get_mut(ADVANCED_KEY)
      .filter(|settings| settings.as_object().is_some())
   else {
      return;
   };
   settings.remove(DUPLICATES_KEY);

   if !settings.is_true() {
      manifest.remove(ADVANCED_KEY);
   }
}

// -- maps ------------------------------------------------------------------------------------------------------------

/// Changes the maps of every subregion.
fn each_map_list(manifest: &mut Json, mut change: impl FnMut(&mut Vec<Json>)) {
   for place in places(manifest, LevelKind::Subregion) {
      let maps = place
         .get_mut(manifest)
         .and_then(|subregion| subregion.list_mut(MAPS_KEY));
      maps.into_iter().for_each(&mut change);
   }
}

/// Puts a map into a subregion, out of the one it was in: before a place among its maps, or at the end.
pub fn move_map(manifest: &mut Json, map: &str, subregion: &str, index: Option<usize>) -> Outcome<()> {
   if !manifest.get("maps").is_some_and(|maps| maps.has(map)) {
      refuse!("the world has no map {}", repr_text(map));
   }

   known_place(manifest, LevelKind::Subregion, subregion)?;
   drop_map(manifest, map);
   let maps = level_mut(manifest, LevelKind::Subregion, subregion)?.list_or_new(MAPS_KEY);
   let index = index.unwrap_or(maps.len()).min(maps.len());
   maps.insert(index, map.into());
   Ok(())
}

/// Takes a map out of the tree.
pub fn drop_map(manifest: &mut Json, map: &str) {
   each_map_list(manifest, |maps| {
      if let Some(at) = maps.iter().position(|held| held.as_text() == Some(map)) {
         maps.remove(at);
      }
   });
}

/// Follows a map's rename in the tree.
pub fn rename_map(manifest: &mut Json, old: &str, new: &str) {
   each_map_list(manifest, |maps| {
      if let Some(held) = maps.iter_mut().find(|held| held.as_text() == Some(old)) {
         *held = new.into();
      }
   });
}

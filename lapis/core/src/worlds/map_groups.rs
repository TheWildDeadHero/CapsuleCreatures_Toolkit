//! The world's tree of map groups. A group is addressed by its path, the group names from the top; maps in no group
//! come last. Functions that change the world belong inside its document's edit().

use std::collections::HashSet;

use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonArray, repr_text};
use crate::refuse;

/// Deepest nesting the compiler takes.
pub const MAX_DEPTH: usize = 8;

/// Key of the world's top groups.
const TOP_KEY: &str = "map_groups";

/// Key of a group's subgroups.
const GROUPS: &str = "groups";

/// Shown for a group without a name.
const UNNAMED: &str = "?";

/// A node of the world's map tree: a map, or a group with its content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapNode {
   /// The map's or group's name.
   pub name: String,
   /// A group's path from the top; none for a map.
   pub path: Option<Vec<String>>,
   /// A group's subgroups and maps.
   pub children: Vec<MapNode>,
}

impl MapNode {
   fn map(name: &str) -> Self {
      Self {
         name: name.to_string(),
         path: None,
         children: Vec::new(),
      }
   }

   /// Whether the node is a group.
   pub fn is_group(&self) -> bool {
      self.path.is_some()
   }
}

/// The world's maps as a tree.
pub fn tree(world: &Json, map_names: &[String]) -> Vec<MapNode> {
   let mut listed = HashSet::new();
   let mut nodes = nodes_of(world.entries(TOP_KEY), &[], map_names, &mut listed);
   nodes.extend(
      map_names
         .iter()
         .filter(|name| !listed.contains(*name))
         .map(|name| MapNode::map(name)),
   );
   nodes
}

/// Adds an empty group.
pub fn add(world: &mut Json, parent: &[String], name: &str) -> Outcome<()> {
   if parent.len() + 1 > MAX_DEPTH {
      refuse!("groups nest at most {MAX_DEPTH} deep");
   }

   let siblings = subgroups(world, parent)?;
   check_name(name, siblings, None)?;
   siblings.push(Json::object([
      ("name", name.into()),
      ("maps", Json::Array(Vec::new())),
   ]));
   Ok(())
}

/// Renames a group.
pub fn rename(world: &mut Json, path: &[String], name: &str) -> Outcome<()> {
   let position = position_of(world, path)?;
   let siblings = subgroups(world, parent_of(path))?;
   check_name(name, siblings, Some(position))?;
   siblings[position].set("name", name);
   Ok(())
}

/// Removes a group; its maps and subgroups move up into its parent.
pub fn remove(world: &mut Json, path: &[String]) -> Outcome<()> {
   let position = position_of(world, path)?;
   let parent = parent_of(path);
   let siblings = subgroups(world, parent)?;
   let inside = siblings[position].entries(GROUPS).to_vec();
   let maps = siblings[position].entries("maps").to_vec();

   for moved in &inside {
      check_name(moved.text("name").unwrap_or_default(), siblings, Some(position))?;
   }

   siblings.splice(position..=position, inside);

   // The maps of a top-level group are simply no longer listed.
   if !parent.is_empty() {
      find(world, parent)?.list_or_new("maps").extend(maps);
   }

   if world.list(TOP_KEY).is_some_and(Vec::is_empty) {
      world.remove(TOP_KEY);
   }

   Ok(())
}

/// Whether there is a group.
pub fn exists(world: &Json, path: &[String]) -> bool {
   let mut level = world.entries(TOP_KEY);

   for name in path {
      match level.iter().find(|group| group.text("name") == Some(name)) {
         Some(found) => level = found.entries(GROUPS),
         None => return false,
      }
   }

   !path.is_empty()
}

/// The group a map is in.
pub fn group_of(world: &Json, map_name: &str) -> Option<Vec<String>> {
   fn search(groups: &[Json], parent: &[String], map_name: &str) -> Option<Vec<String>> {
      groups.iter().find_map(|group| {
         let name = group.text("name").unwrap_or(UNNAMED).to_string();
         let path: Vec<String> = parent.iter().cloned().chain([name]).collect();
         let maps = group.entries("maps");

         if maps.iter().any(|map| map.as_text() == Some(map_name)) {
            return Some(path);
         }

         search(group.entries(GROUPS), &path, map_name)
      })
   }

   search(world.entries(TOP_KEY), &[], map_name)
}

/// Moves a group with everything in it under another one, or to the top (an empty path): before a position among the
/// groups there, or to the end.
pub fn move_group(world: &mut Json, path: &[String], parent: &[String], index: Option<usize>) -> Outcome<()> {
   if parent.starts_with(path) {
      refuse!("a group cannot go inside itself");
   }

   let position = position_of(world, path)?;
   let old_siblings = subgroups(world, parent_of(path))?;
   let group = old_siblings[position].clone();

   if parent.len() + depth(&group) > MAX_DEPTH {
      refuse!("groups nest at most {MAX_DEPTH} deep");
   }

   let stays = parent == parent_of(path);
   let name = group.text("name").unwrap_or_default();
   check_name(name, subgroups(world, parent)?, stays.then_some(position))?;
   subgroups(world, parent_of(path))?.remove(position);
   let siblings = subgroups(world, parent)?;
   // Positions after the group's own moved up when it was taken out.
   let before = index.map(|index| {
      if stays && index > position {
         index - 1
      } else {
         index
      }
   });
   siblings.insert(before.unwrap_or(siblings.len()).min(siblings.len()), group);
   Ok(())
}

/// Levels of a group and its deepest subgroups.
fn depth(group: &Json) -> usize {
   1 + group.entries(GROUPS).iter().map(depth).max().unwrap_or(0)
}

/// Puts a map into a group (before a position among its maps, or at the end), or takes it out of every group (an
/// empty path).
pub fn move_map(world: &mut Json, map_name: &str, path: &[String], index: Option<usize>) -> Outcome<()> {
   if !world.get("maps").is_some_and(|maps| maps.has(map_name)) {
      refuse!("the world has no map {}", repr_text(map_name));
   }

   if !path.is_empty() {
      find(world, path)?;
   }

   drop_map(world.list_mut(TOP_KEY), map_name);

   if !path.is_empty() {
      let maps = find(world, path)?.list_or_new("maps");
      maps.insert(index.unwrap_or(maps.len()).min(maps.len()), map_name.into());
   }

   Ok(())
}

fn nodes_of(
   groups: &[Json],
   parent: &[String],
   map_names: &[String],
   listed: &mut HashSet<String>,
) -> Vec<MapNode> {
   let mut nodes = Vec::new();

   for group in groups.iter().filter(|group| group.as_object().is_some()) {
      let name = group.text("name").unwrap_or(UNNAMED).to_string();
      let path: Vec<String> = parent.iter().cloned().chain([name.clone()]).collect();
      let mut children = nodes_of(group.entries(GROUPS), &path, map_names, listed);

      // A map listed twice shows once.
      for map in group.entries("maps").iter().filter_map(Json::as_text) {
         if map_names.iter().any(|known| known == map) && listed.insert(map.to_string()) {
            children.push(MapNode::map(map));
         }
      }

      nodes.push(MapNode {
         name,
         path: Some(path),
         children,
      });
   }

   nodes
}

fn parent_of(path: &[String]) -> &[String] {
   path.split_last().map_or(&[], |(_, parent)| parent)
}

fn find<'a>(world: &'a mut Json, path: &[String]) -> Outcome<&'a mut Json> {
   let missing = || StudioError::new(format!("no group {}", repr_text(&path.join("/"))));
   let mut found = world;
   let mut key = TOP_KEY;

   for name in path {
      let level = found.list_mut(key).ok_or_else(missing)?;
      found = level
         .iter_mut()
         .find(|group| group.text("name") == Some(name))
         .ok_or_else(missing)?;
      key = GROUPS;
   }

   Ok(found)
}

/// The position of a group among its siblings.
fn position_of(world: &mut Json, path: &[String]) -> Outcome<usize> {
   find(world, path)?;
   let siblings = subgroups(world, parent_of(path))?;
   let name = path.last().map(String::as_str);
   let found = siblings.iter().position(|group| group.text("name") == name);
   found.ok_or_else(|| StudioError::new(format!("no group {}", repr_text(&path.join("/")))))
}

fn subgroups<'a>(world: &'a mut Json, path: &[String]) -> Outcome<&'a mut JsonArray> {
   if path.is_empty() {
      return Ok(world.list_or_new(TOP_KEY));
   }

   Ok(find(world, path)?.list_or_new(GROUPS))
}

/// Refuses a name another sibling has (the one at a position is left out).
fn check_name(name: &str, siblings: &[Json], own: Option<usize>) -> Outcome<()> {
   if name.trim().is_empty() || name.contains('/') {
      refuse!("a group needs a name without '/'");
   }

   let taken = |(i, group): (usize, &Json)| Some(i) != own && group.text("name") == Some(name);

   if siblings.iter().enumerate().any(taken) {
      refuse!("there is already a group {} here", repr_text(name));
   }

   Ok(())
}

fn drop_map(groups: Option<&mut JsonArray>, map_name: &str) {
   for group in groups.into_iter().flatten() {
      if let Some(maps) = group.list_mut("maps") {
         maps.retain(|map| map.as_text() != Some(map_name));
      }

      drop_map(group.list_mut(GROUPS), map_name);
   }
}

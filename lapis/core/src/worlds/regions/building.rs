//! A tree of worlds made from a world's map groups.

use std::collections::HashSet;

use super::{LevelKind, has_tree};
use crate::compilers::world::tree::TREE_KEY;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::python_text::stripped;
use crate::refuse;

/// The name of the region and the subregion of maps in no group.
const UNGROUPED: &str = "other";

/// Starts the name of a level whose text begins with no letter, and is the name of one without a text.
const UNNAMED: &str = "level";

/// The first number added to a name in use.
const FIRST_SUFFIX: usize = 2;

/// A level's name made from any text: with a number when it is in use.
fn free_name(text: &str, taken: &mut HashSet<String>) -> String {
   let fits = |c: char| {
      if c.is_ascii_alphanumeric() || c == '_' {
         c
      } else {
         '_'
      }
   };
   let mut base: String = stripped(text).chars().map(fits).collect();

   if base.is_empty() {
      base = UNNAMED.to_string();
   }

   if !base.starts_with(|c: char| c.is_ascii_alphabetic()) {
      base = format!("{UNNAMED}_{base}");
   }

   let numbered = (FIRST_SUFFIX..).map(|number| format!("{base}_{number}"));
   let name = std::iter::once(base.clone())
      .chain(numbered)
      .find(|name| !taken.contains(name))
      .unwrap_or_default();
   taken.insert(name.clone());
   name
}

/// The maps that are in no level yet.
struct Placer {
   maps: Vec<String>,
   placed: HashSet<String>,
   regions: HashSet<String>,
   subregions: HashSet<String>,
}

impl Placer {
   /// A group's own maps, each once.
   fn own(&mut self, group: &Json) -> Vec<String> {
      let listed = group.entries("maps").iter().filter_map(Json::as_text);
      let own: Vec<String> = listed
         .filter(|map| !self.placed.contains(*map) && self.maps.iter().any(|known| known == map))
         .map(str::to_string)
         .collect();
      self.placed.extend(own.iter().cloned());
      own
   }

   /// A group's maps and its subgroups', depth first.
   fn all(&mut self, group: &Json) -> Vec<String> {
      let mut maps = self.own(group);

      for inner in group.entries("groups") {
         maps.extend(self.all(inner));
      }

      maps
   }

   fn subregion(&mut self, text: &str, maps: Vec<String>) -> Json {
      Json::object([
         ("name", free_name(text, &mut self.subregions).into()),
         (LevelKind::Subregion.children_key(), Json::array(maps)),
      ])
   }

   /// A top group as a region; nothing for one that holds nothing.
   fn region(&mut self, group: &Json) -> Option<Json> {
      let text_of = |group: &Json| plain(group.get("name").unwrap_or(&Json::Null));
      let name = free_name(&text_of(group), &mut self.regions);
      let own = self.own(group);
      let mut subregions = Vec::new();

      if !own.is_empty() {
         subregions.push(self.subregion(&text_of(group), own));
      }

      for inner in group.entries("groups") {
         let maps = self.all(inner);
         subregions.push(self.subregion(&text_of(inner), maps));
      }

      (!subregions.is_empty()).then(|| region_of(name, subregions))
   }
}

fn region_of(name: String, subregions: Vec<Json>) -> Json {
   Json::object([
      ("name", name.into()),
      (LevelKind::Region.children_key(), Json::Array(subregions)),
   ])
}

/// Builds the tree from the map groups: one world; a region for each top group, with a subregion for its own maps and
/// one for each of its subgroups with everything in them. Maps in no group go to "other". The groups stay. The world
/// is called as asked, or as its manifest's id.
pub fn from_map_groups(manifest: &mut Json, name: Option<&str>) -> Outcome<()> {
   if has_tree(manifest) {
      refuse!("the world has a worlds tree already");
   }

   let listed = manifest.get("maps").and_then(Json::as_object);
   let maps: Vec<String> = listed
      .map(|maps| maps.keys().cloned().collect())
      .unwrap_or_default();

   if maps.is_empty() {
      refuse!("the world has no maps to place");
   }

   let id = manifest.get("id").filter(|id| id.is_true());
   let name = match name.filter(|name| !name.is_empty()) {
      Some(name) => name.to_string(),
      None => id.map_or(LevelKind::World.text().to_string(), plain),
   };
   let mut placer = Placer {
      maps,
      placed: HashSet::new(),
      regions: HashSet::new(),
      subregions: HashSet::new(),
   };
   let groups = manifest.entries("map_groups");
   let mut regions: Vec<Json> = groups.iter().filter_map(|group| placer.region(group)).collect();
   let mut left = std::mem::take(&mut placer.maps);
   left.retain(|map| !placer.placed.contains(map));

   if !left.is_empty() || regions.is_empty() {
      let region = free_name(UNGROUPED, &mut placer.regions);
      let subregion = placer.subregion(UNGROUPED, left);
      regions.push(region_of(region, vec![subregion]));
   }

   let world = Json::object([
      ("name", free_name(&name, &mut HashSet::new()).into()),
      (LevelKind::World.children_key(), Json::Array(regions)),
   ]);
   manifest.set(TREE_KEY, Json::Array(vec![world]));
   Ok(())
}

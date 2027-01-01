//! Where the areas and dexes of a bestiary are in the world's tree of worlds, regions and subregions.

use super::super::world::tree::{Level, LevelKind, WorldTree};
use super::habitat::Habitat;
use super::outline::{Area, Dex, DexEntries, SCOPE_ENTRIES};
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// The nearest level that holds an area, with the ones above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaPlace {
   /// The subregion, unless the area spans several.
   pub subregion: Option<usize>,
   /// The region, unless the area spans several.
   pub region: Option<usize>,
   /// The world.
   pub world: usize,
   /// The nearest level as messages name it.
   pub label: String,
}

impl AreaPlace {
   /// Its level of a kind.
   pub fn level(&self, kind: LevelKind) -> Option<usize> {
      match kind {
         LevelKind::World => Some(self.world),
         LevelKind::Region => self.region,
         LevelKind::Subregion => self.subregion,
      }
   }
}

/// Where everything is.
#[derive(Clone, Debug)]
pub struct Places {
   /// By area; an area without maps is nowhere.
   pub areas: Vec<Option<AreaPlace>>,
   /// The level of each dex that is for one.
   pub dexes: Vec<Option<(LevelKind, usize)>>,
   /// The worlds' names.
   pub worlds: Vec<String>,
   /// The regions' names.
   pub regions: Vec<String>,
   /// The subregions' names.
   pub subregions: Vec<String>,
}

fn names(levels: &[Level]) -> Vec<String> {
   levels.iter().map(|level| level.name.clone()).collect()
}

fn levels_of(tree: &WorldTree, kind: LevelKind) -> &[Level] {
   match kind {
      LevelKind::World => &tree.worlds,
      LevelKind::Region => &tree.regions,
      LevelKind::Subregion => &tree.subregions,
   }
}

fn place_of(tree: &WorldTree, area: &Area, file: &str) -> Outcome<Option<AreaPlace>> {
   let at = format!("{file}: area {}", repr_text(&area.name));
   let Some(level) = tree.place(&area.maps, &at)? else {
      return Ok(None);
   };
   let own = levels_of(tree, level.kind);
   let number = own.iter().position(|other| other.name == level.name).unwrap_or(0);
   let (subregion, region, world) = match level.kind {
      LevelKind::World => (None, None, number),
      LevelKind::Region => (None, Some(number), level.parent),
      LevelKind::Subregion => (
         Some(number),
         Some(level.parent),
         tree.regions[level.parent].parent,
      ),
   };
   Ok(Some(AreaPlace {
      subregion,
      region,
      world,
      label: level.label(),
   }))
}

/// Places the areas and dexes, and fills the dexes that number the entries living under their level.
pub fn compile(
   tree: Option<&WorldTree>,
   areas: &[Area],
   dexes: &mut [Dex],
   habitat: Option<&Habitat>,
   file: &str,
) -> Outcome<Option<Places>> {
   let Some(tree) = tree else {
      if let Some(scoped) = dexes.iter().find(|dex| dex.scope.is_some()) {
         refuse!(
            "{file}: dex {} has a scope, but the world has no worlds tree",
            repr_text(&scoped.name)
         );
      }

      return Ok(None);
   };
   let area_places = areas
      .iter()
      .map(|area| place_of(tree, area, file))
      .collect::<Outcome<Vec<_>>>()?;
   let mut dex_places = Vec::new();

   for dex in dexes {
      let Some((kind, name)) = &dex.scope else {
         dex_places.push(None);
         continue;
      };
      let at = format!("{file}: dex {}", repr_text(&dex.name));
      let shown = format!("{} {}", kind.text(), repr_text(name));
      let Some(number) = levels_of(tree, *kind)
         .iter()
         .position(|level| level.name == *name)
      else {
         refuse!("{at} scope: no {shown} in the world's worlds tree");
      };
      dex_places.push(Some((*kind, number)));

      if dex.entries == DexEntries::Habitat {
         let Some(habitat) = habitat else {
            refuse!("{at}: entries \"{SCOPE_ENTRIES}\" needs the habitat function");
         };
         let is_under = |area: usize| {
            let place = area_places[area].as_ref();
            place.is_some_and(|place| place.level(*kind) == Some(number))
         };
         let entries = habitat.entries.iter().zip(1..);
         let living: Vec<usize> = entries
            .filter(|(entry, _)| entry.records.iter().any(|record| is_under(record.area)))
            .map(|(_, number)| number)
            .collect();

         if living.is_empty() {
            refuse!("{at}: no entry's habitat lists an area under {shown}");
         }

         dex.entries = DexEntries::Listed(living);
      }
   }

   Ok(Some(Places {
      areas: area_places,
      dexes: dex_places,
      worlds: names(&tree.worlds),
      regions: names(&tree.regions),
      subregions: names(&tree.subregions),
   }))
}

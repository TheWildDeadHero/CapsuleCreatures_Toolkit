//! The computed habitats with their names: where each entry's species is met.

use indexmap::IndexMap;

use super::{Bestiary, ItemKind};
use crate::compilers::bestiary::CompiledBestiary;
use crate::compilers::bestiary::habitat::Record;
use crate::compilers::fraction::Fraction;
use crate::compilers::world::tree::LevelKind;
use crate::error::Outcome;
use crate::json::plain;

/// All of a table, as a percentage.
const PERCENT: f64 = 100.0;

/// An area of an entry's habitat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HabitatRecord {
   /// The area.
   pub area: String,
   /// The methods the species is met by there; none for an area the entry adds.
   pub methods: Vec<String>,
   /// The conditions it always needs there.
   pub conditions: Vec<String>,
   /// The tier by each method; none without tiers.
   pub tiers: Vec<String>,
   /// Its best share of the area's tables by each method.
   pub shares: Vec<Fraction>,
}

/// An entry's habitat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HabitatView {
   /// What the world's tables give.
   pub computed: Vec<HabitatRecord>,
   /// What the game reads: after the entry's own changes.
   pub records: Vec<HabitatRecord>,
   /// The areas the entry adds.
   pub added: Vec<String>,
   /// The areas it takes out.
   pub removed: Vec<String>,
   /// Whether the game shows it as unknown.
   pub is_hidden: bool,
}

/// A world, region or subregion, and whether an entry lives there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HabitatLevel {
   /// What it is.
   pub kind: LevelKind,
   /// Its name.
   pub name: String,
   /// Whether an area of the entry's habitat is under it.
   pub is_home: bool,
   /// The areas under it.
   pub areas: Vec<String>,
}

/// A share as a percentage: "33.3%", "100%".
pub fn percent(share: Fraction) -> String {
   let shown = format!("{:.1}", share.over as f64 / share.under as f64 * PERCENT);
   format!("{}%", shown.trim_end_matches('0').trim_end_matches('.'))
}

/// The names whose bits are set.
fn of_bits(names: &[String], bits: u32) -> Vec<String> {
   let named = names.iter().enumerate();
   named
      .filter(|(bit, _)| bits >> bit & 1 != 0)
      .map(|(_, name)| name.clone())
      .collect()
}

fn named(compiled: &CompiledBestiary, records: &[Record]) -> Vec<HabitatRecord> {
   let Some(habitat) = &compiled.habitat else {
      return Vec::new();
   };
   let shown = records.iter().map(|record| HabitatRecord {
      area: compiled.areas[record.area].name.clone(),
      methods: of_bits(&habitat.methods, record.methods),
      conditions: of_bits(&habitat.conditions, record.conditions),
      tiers: record
         .tiers
         .iter()
         .map(|tier| habitat.tiers[*tier].clone())
         .collect(),
      shares: record.shares.clone(),
   });
   shown.collect()
}

impl Bestiary {
   /// An entry's habitat; nothing when the bestiary does not compile or has no habitat function.
   pub fn habitat(&self, key: &str) -> Outcome<Option<HabitatView>> {
      let Ok(compiled) = self.compile() else {
         return Ok(None);
      };
      let Some(habitat) = &compiled.habitat else {
         return Ok(None);
      };
      let own = &habitat.entries[self.entry_place(key)?];
      let areas = |numbers: &[usize]| -> Vec<String> {
         numbers
            .iter()
            .map(|area| compiled.areas[*area].name.clone())
            .collect()
      };
      let changes = own.changes.as_ref();
      Ok(Some(HabitatView {
         computed: named(&compiled, &own.computed),
         records: named(&compiled, &own.records),
         added: changes.map(|own| areas(&own.added)).unwrap_or_default(),
         removed: changes.map(|own| areas(&own.removed)).unwrap_or_default(),
         is_hidden: own.is_hidden(),
      }))
   }

   /// The worlds, regions and subregions with whether an entry lives there; none when the world has no tree. An
   /// area that spans subregions is under their region.
   pub fn habitat_levels(&self, key: &str) -> Outcome<Vec<HabitatLevel>> {
      let Some(view) = self.habitat(key)? else {
         return Ok(Vec::new());
      };
      let compiled = self.compile()?;
      let Some(places) = &compiled.places else {
         return Ok(Vec::new());
      };
      let is_lived = |area: &String| !view.is_hidden && view.records.iter().any(|own| own.area == *area);
      let mut levels = Vec::new();

      for (kind, names) in [
         (LevelKind::World, &places.worlds),
         (LevelKind::Region, &places.regions),
         (LevelKind::Subregion, &places.subregions),
      ] {
         for (number, name) in names.iter().enumerate() {
            let placed = compiled.areas.iter().zip(&places.areas);
            let areas: Vec<String> = placed
               .filter(|(_, place)| {
                  place
                     .as_ref()
                     .is_some_and(|place| place.level(kind) == Some(number))
               })
               .map(|(area, _)| area.name.clone())
               .collect();
            levels.push(HabitatLevel {
               kind,
               name: name.clone(),
               is_home: areas.iter().any(is_lived),
               areas,
            });
         }
      }

      Ok(levels)
   }

   /// Where each area is in the world's tree, as "subregion 'x'"; an area without maps is left out.
   pub fn area_places(&self) -> IndexMap<String, String> {
      let Ok(compiled) = self.compile() else {
         return IndexMap::new();
      };
      let placed = compiled.places.iter().flat_map(|places| &places.areas);
      compiled
         .areas
         .iter()
         .zip(placed)
         .filter_map(|(area, place)| Some((area.name.clone(), place.as_ref()?.label.clone())))
         .collect()
   }

   /// The areas of an entry's habitat with its most common tier in each; none for an area it adds, or without
   /// tiers.
   pub fn area_tiers(&self, key: &str) -> Outcome<IndexMap<String, Option<usize>>> {
      let Ok(compiled) = self.compile() else {
         return Ok(IndexMap::new());
      };
      let Some(habitat) = &compiled.habitat else {
         return Ok(IndexMap::new());
      };
      let records = habitat.entries[self.entry_place(key)?].records.iter();
      Ok(records
         .map(|record| {
            (
               compiled.areas[record.area].name.clone(),
               record.tiers.iter().min().copied(),
            )
         })
         .collect())
   }

   /// The maps an entry's habitat covers, each with its most common tier there.
   pub fn map_tints(&self, key: &str) -> Outcome<IndexMap<String, Option<usize>>> {
      let tiers = self.area_tiers(key)?;
      let mut tints: IndexMap<String, Option<usize>> = IndexMap::new();

      for area in self.items(ItemKind::Area) {
         let Some(tier) = area.text("name").and_then(|name| tiers.get(name)) else {
            continue;
         };

         for map in area.entries("maps") {
            let known = tints.entry(plain(map)).or_insert(*tier);
            *known = known.iter().chain(tier).min().copied();
         }
      }

      Ok(tints)
   }
}

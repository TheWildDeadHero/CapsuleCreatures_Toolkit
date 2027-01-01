//! Where each entry's species is met, from the world's encounter tables and the entries' own changes.

use std::collections::{BTreeMap, HashMap};

use indexmap::IndexMap;

use super::super::encounter_compiler::{Entry as TableEntry, WorldEncounters};
use super::super::fraction::Fraction;
use super::super::manifests::asset_key;
use super::functions::{Tier, tier_of};
use super::outline::{Area, Entry};
use super::values::Override;
use crate::error::Outcome;
use crate::json::repr_text;
use crate::refuse;

/// Most records in all, and most tiers of records.
const MAX_RECORDS: usize = 0xFFFF;

/// An area of an entry's habitat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
   /// The area.
   pub area: usize,
   /// The methods the species is met by there, as bits; none for an area the entry adds.
   pub methods: u32,
   /// The conditions every one of its entries there needs, as bits.
   pub conditions: u32,
   /// Its best share of the area's tables by each method, in the order of the bits.
   pub shares: Vec<Fraction>,
   /// The tier of each share; none without tiers.
   pub tiers: Vec<usize>,
}

/// An entry's habitat.
#[derive(Clone, Debug, Default)]
pub struct EntryHabitat {
   /// What the world's tables give.
   pub computed: Vec<Record>,
   /// What is left after the entry's own changes.
   pub records: Vec<Record>,
   /// Those changes.
   pub changes: Option<Override>,
}

impl EntryHabitat {
   /// Whether the game shows it as unknown.
   pub fn is_hidden(&self) -> bool {
      self.changes.as_ref().is_some_and(|changes| changes.is_hidden)
   }
}

/// The habitats of a bestiary.
#[derive(Clone, Debug)]
pub struct Habitat {
   /// By entry.
   pub entries: Vec<EntryHabitat>,
   /// The names of the world's methods.
   pub methods: Vec<String>,
   /// The names of the world's conditions.
   pub conditions: Vec<String>,
   /// The names of the tiers.
   pub tiers: Vec<String>,
}

/// How a species is met in an area.
struct Found {
   methods: u32,
   conditions: u32,
   shares: BTreeMap<usize, Fraction>,
}

/// What the world's tables say about the species in some areas.
pub struct TableHabitat {
   by_species: HashMap<u32, BTreeMap<usize, Found>>,
   /// The maps with tables that are in no area.
   pub unplaced: Vec<String>,
}

/// Each species' share of a table. Entries may need conditions, so it is the best share over the conditions the
/// table's entries need, each set taken as the only ones that hold. Modifiers are left out.
fn table_shares(entries: &[TableEntry]) -> HashMap<usize, Fraction> {
   let mut best: HashMap<usize, Fraction> = HashMap::new();
   let mut tried = Vec::new();

   for active in entries.iter().map(|entry| entry.required) {
      if tried.contains(&active) {
         continue;
      }

      tried.push(active);
      let can_appear = |entry: &&TableEntry| entry.required & !active == 0 && entry.excluded & active == 0;
      let mut total = 0;
      let mut weights: IndexMap<usize, i64> = IndexMap::new();

      for entry in entries.iter().filter(can_appear) {
         total += entry.weight;
         *weights.entry(entry.species).or_default() += entry.weight;
      }

      for (species, weight) in weights {
         let share = Fraction::new(weight.into(), total.into());
         let known = best.entry(species).or_insert(share);
         *known = share.max(*known);
      }
   }

   best
}

impl TableHabitat {
   /// Reads the tables of a compiled world.
   pub fn read(encounters: &WorldEncounters, areas: &[Area]) -> Outcome<Self> {
      let mut areas_of: HashMap<&str, Vec<usize>> = HashMap::new();

      for (number, area) in areas.iter().enumerate() {
         for map in &area.maps {
            areas_of.entry(map).or_default().push(number);
         }
      }

      let mut shares: HashMap<usize, HashMap<usize, Fraction>> = HashMap::new();
      let mut keys: HashMap<usize, u32> = HashMap::new();
      let mut found = Self {
         by_species: HashMap::new(),
         unplaced: Vec::new(),
      };

      for (map, uses) in encounters.uses.iter().filter(|(_, uses)| !uses.is_empty()) {
         let Some(within) = areas_of.get(map.as_str()) else {
            found.unplaced.push(map.clone());
            continue;
         };

         for table_use in uses {
            let entries = &encounters.tables[table_use.table].entries;
            let shares = shares
               .entry(table_use.table)
               .or_insert_with(|| table_shares(entries));

            for entry in entries.iter() {
               let key = match keys.get(&entry.species) {
                  Some(key) => *key,
                  None => asset_key("species", &encounters.species[entry.species], "encounter species")?,
               };
               keys.insert(entry.species, key);
               let share = shares[&entry.species];
               let by_area = found.by_species.entry(key).or_default();

               for area in within {
                  let known = by_area.entry(*area).or_insert_with(|| Found {
                     methods: 0,
                     conditions: entry.required,
                     shares: BTreeMap::new(),
                  });
                  known.methods |= 1 << table_use.method;
                  known.conditions &= entry.required;
                  let best = known.shares.entry(table_use.method).or_insert(share);
                  *best = share.max(*best);
               }
            }
         }
      }

      found.unplaced.sort();
      Ok(found)
   }

   fn records(&self, entry: &Entry, tiers: &[Tier]) -> Outcome<Vec<Record>> {
      let Some(species) = &entry.species else {
         return Ok(Vec::new());
      };
      let key = asset_key("species", species, "entry species")?;
      let records = self
         .by_species
         .get(&key)
         .into_iter()
         .flatten()
         .map(|(area, found)| {
            let shares: Vec<Fraction> = found.shares.values().copied().collect();
            let of_shares = shares.iter().filter(|_| !tiers.is_empty());
            Record {
               area: *area,
               methods: found.methods,
               conditions: found.conditions,
               tiers: of_shares.map(|share| tier_of(*share, tiers)).collect(),
               shares,
            }
         });
      Ok(records.collect())
   }
}

/// What is left of a computed habitat after an entry's own changes.
fn changed(computed: &[Record], changes: &Override) -> Vec<Record> {
   if changes.is_hidden {
      return Vec::new();
   }

   let mut records: BTreeMap<usize, Record> = computed
      .iter()
      .filter(|record| !changes.removed.contains(&record.area))
      .map(|record| (record.area, record.clone()))
      .collect();

   for area in &changes.added {
      records.entry(*area).or_insert_with(|| Record {
         area: *area,
         methods: 0,
         conditions: 0,
         shares: Vec::new(),
         tiers: Vec::new(),
      });
   }

   records.into_values().collect()
}

/// Compiles the habitats. The maps with tables in no area give warnings.
pub fn compile(
   encounters: &WorldEncounters,
   areas: &[Area],
   entries: &[Entry],
   tiers: &[Tier],
   changes: Vec<Option<Override>>,
   file: &str,
) -> Outcome<(Habitat, Vec<String>)> {
   let tables = TableHabitat::read(encounters, areas)?;
   let warnings = tables.unplaced.iter().map(|map| {
      format!(
         "{file}: warning: map {} has encounter tables but is in no area (its species are left out of the habitat)",
         repr_text(map)
      )
   });
   let mut habitats = Vec::new();

   for (entry, changes) in entries.iter().zip(changes) {
      let computed = tables.records(entry, tiers)?;
      habitats.push(EntryHabitat {
         records: match &changes {
            Some(changes) => changed(&computed, changes),
            None => computed.clone(),
         },
         computed,
         changes,
      });
   }

   let records = || habitats.iter().flat_map(|habitat| &habitat.records);
   let (count, tier_count) = (
      records().count(),
      records().map(|record| record.tiers.len()).sum::<usize>(),
   );

   if count > MAX_RECORDS {
      refuse!("{file}: {count} habitat records; at most {MAX_RECORDS}");
   }

   if tier_count > MAX_RECORDS {
      refuse!("{file}: {tier_count} habitat tier values; at most {MAX_RECORDS}");
   }

   let habitat = Habitat {
      entries: habitats,
      methods: encounters
         .methods
         .iter()
         .map(|method| method.name.clone())
         .collect(),
      conditions: encounters.conditions.clone(),
      tiers: tiers.iter().map(|tier| tier.name.clone()).collect(),
   };
   Ok((habitat, warnings.collect()))
}

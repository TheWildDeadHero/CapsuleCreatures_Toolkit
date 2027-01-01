//! The parts of a bestiary that name each other: its entries, dexes and areas.

use indexmap::{IndexMap, IndexSet};

use super::super::manifests::shown;
use super::super::world::tree::LevelKind;
use super::checks::{check_keys, distinct_texts, list_of, name_of};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// Most entries.
pub const MAX_ENTRIES: usize = 0xFFFF;

/// Most dexes.
pub const MAX_DEXES: usize = 32;

/// Most areas.
pub const MAX_AREAS: usize = 0xFFFE;

/// The word for every entry in order.
pub const ALL_ENTRIES: &str = "all";

/// The word for the entries that live under a dex's level.
pub const SCOPE_ENTRIES: &str = "habitat";

/// The dex of a manifest without dexes.
const DEFAULT_DEX: &str = "all";

/// An entry of the bestiary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
   /// Its key.
   pub key: String,
   /// The species it is about.
   pub species: Option<String>,
}

/// What a dex numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DexEntries {
   /// Every entry in order.
   All,
   /// The entries that live under the dex's level.
   Habitat,
   /// These, by number (1 is the first entry).
   Listed(Vec<usize>),
}

/// A numbering of the entries.
#[derive(Clone, Debug)]
pub struct Dex {
   /// Its name.
   pub name: String,
   /// What it numbers.
   pub entries: DexEntries,
   /// The level it is for.
   pub scope: Option<(LevelKind, String)>,
}

/// A group of maps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Area {
   /// Its name.
   pub name: String,
   /// Its maps.
   pub maps: Vec<String>,
}

/// Reads the entries.
pub fn entries(bestiary: &Json, file: &str) -> Outcome<Vec<Entry>> {
   let message = format!("{file}: entries lists 1 to {MAX_ENTRIES} entries");
   let mut keys = IndexSet::new();
   let mut found = Vec::new();

   for (i, entry) in list_of(bestiary.get("entries"), 1, MAX_ENTRIES, &message)?
      .iter()
      .enumerate()
   {
      let at = format!("{file}: entries[{i}]");
      check_keys(entry, &["key", "species"], &at)?;
      let key = name_of(entry, "key", &at, &mut keys)?;
      let species = entry.given("species");

      if species.is_some_and(|name| name.as_text().is_none_or(|name| stripped(name).is_empty())) {
         refuse!("{at} ({key}): species names a species of the battle manifest");
      }

      let species = species.and_then(Json::as_text).map(str::to_string);
      found.push(Entry { key, species });
   }

   Ok(found)
}

/// Reads the areas. Their maps are checked when the world's are given.
pub fn areas(bestiary: &Json, file: &str, world_maps: Option<&[String]>) -> Outcome<Vec<Area>> {
   let mut names = IndexSet::new();
   let mut found = Vec::new();
   let Some(given) = bestiary.given("areas") else {
      return Ok(found);
   };
   let message = format!("{file}: areas lists up to {MAX_AREAS} areas");
   let known: Option<IndexSet<&str>> = world_maps.map(|maps| maps.iter().map(String::as_str).collect());

   for (i, area) in list_of(Some(given), 0, MAX_AREAS, &message)?.iter().enumerate() {
      let at = format!("{file}: areas[{i}]");
      check_keys(area, &["maps", "name"], &at)?;
      let name = name_of(area, "name", &at, &mut names)?;
      let maps = if area.has("maps") {
         distinct_texts(area.get("maps"))
      } else {
         Some(Vec::new())
      };
      let Some(maps) = maps else {
         refuse!("{at} ({name}): maps lists the world's map names, each once");
      };

      if let Some(known) = &known
         && let Some(map) = maps.iter().find(|map| !known.contains(map.as_str()))
      {
         let names: Vec<&str> = known.iter().copied().collect();
         refuse!(
            "{at} ({name}): unknown map {} (the world's: {})",
            repr_text(map),
            names.join(", ")
         );
      }

      found.push(Area { name, maps });
   }

   Ok(found)
}

/// A dex's level, when it is written as one.
fn scope_of(scope: &Json) -> Option<(LevelKind, String)> {
   let scope = scope.as_object().filter(|scope| scope.len() == 1)?;
   let (level, name) = scope.first()?;
   let kinds = [LevelKind::World, LevelKind::Region, LevelKind::Subregion];
   let kind = kinds.into_iter().find(|kind| kind.text() == level)?;
   Some((kind, name.as_text()?.to_string()))
}

/// Reads the dexes.
pub fn dexes(bestiary: &Json, entries: &[Entry], file: &str) -> Outcome<Vec<Dex>> {
   let Some(given) = bestiary.given("dexes") else {
      return Ok(vec![Dex {
         name: DEFAULT_DEX.to_string(),
         entries: DexEntries::All,
         scope: None,
      }]);
   };
   let message = format!("{file}: dexes lists 1 to {MAX_DEXES} dexes");
   let numbers: IndexMap<&str, usize> = entries.iter().map(|entry| entry.key.as_str()).zip(1..).collect();
   let mut names = IndexSet::new();
   let mut found = Vec::new();

   for (i, dex) in list_of(Some(given), 1, MAX_DEXES, &message)?.iter().enumerate() {
      let at = format!("{file}: dexes[{i}]");
      check_keys(dex, &["entries", "name", "scope"], &at)?;
      let name = name_of(dex, "name", &at, &mut names)?;
      let at = format!("{at} ({name})");
      let scope = dex.given("scope").map(scope_of);

      if scope == Some(None) {
         refuse!("{at}: scope is {{\"world\" | \"region\" | \"subregion\": a level's name}}");
      }

      let scope = scope.flatten();
      let entries = match dex.get("entries") {
         None => DexEntries::All,
         Some(Json::Text(word)) if word == ALL_ENTRIES => DexEntries::All,
         Some(Json::Text(word)) if word == SCOPE_ENTRIES => {
            if scope.is_none() {
               refuse!("{at}: entries \"{SCOPE_ENTRIES}\" needs a scope");
            }

            DexEntries::Habitat
         }
         Some(Json::Array(listed)) if !listed.is_empty() => {
            DexEntries::Listed(dex_numbers(listed, &numbers, &at)?)
         }
         Some(_) => refuse!("{at}: entries is \"all\" or a list of entry keys"),
      };
      found.push(Dex { name, entries, scope });
   }

   Ok(found)
}

fn dex_numbers(listed: &[Json], numbers: &IndexMap<&str, usize>, at: &str) -> Outcome<Vec<usize>> {
   let mut found = IndexSet::new();

   for key in listed {
      let Some(number) = key.as_text().and_then(|key| numbers.get(key)) else {
         refuse!("{at}: unknown entry {}", shown(Some(key)));
      };

      if !found.insert(*number) {
         refuse!("{at}: entry {} listed twice", shown(Some(key)));
      }
   }

   Ok(found.into_iter().collect())
}

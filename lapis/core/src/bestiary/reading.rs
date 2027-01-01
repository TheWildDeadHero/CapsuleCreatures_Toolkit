//! What a bestiary's manifest says, without compiling it.

use super::{ALL_ENTRIES, Bestiary, HABITAT_KIND, HELD_ITEMS_KIND, REVEAL_KIND, listed};
use crate::compilers::bestiary::move_names;
use crate::compilers::encounter_compiler::Species;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// A list of the manifest whose items have names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
   /// The entries.
   Entry,
   /// The dexes.
   Dex,
   /// The parameters.
   Parameter,
   /// The areas.
   Area,
   /// The functions.
   Function,
}

impl ItemKind {
   /// The manifest's key of the list.
   pub fn list(self) -> &'static str {
      match self {
         Self::Entry => "entries",
         Self::Dex => "dexes",
         Self::Parameter => "parameters",
         Self::Area => "areas",
         Self::Function => "functions",
      }
   }

   /// An item's key of its name.
   pub fn name_key(self) -> &'static str {
      match self {
         Self::Entry => "key",
         _ => "name",
      }
   }

   fn words(self) -> (&'static str, &'static str) {
      match self {
         Self::Entry => ("entry", "entries"),
         Self::Dex => ("dex", "dexes"),
         Self::Parameter => ("parameter", "parameters"),
         Self::Area => ("area", "areas"),
         Self::Function => ("function", "functions"),
      }
   }

   /// An item's place in the manifest's list.
   pub(super) fn place(self, data: &Json, name: &str) -> Option<usize> {
      let mut items = data.entries(self.list()).iter();
      items.position(|item| item.text(self.name_key()) == Some(name))
   }

   /// An item to change.
   pub(super) fn item<'a>(self, data: &'a mut Json, name: &str) -> Outcome<&'a mut Json> {
      match self.place(data, name) {
         Some(at) => Ok(&mut data.list_or_new(self.list())[at]),
         None => self.unknown(data, name),
      }
   }

   fn names(self, data: &Json) -> Vec<String> {
      let items = data.entries(self.list()).iter();
      items
         .filter(|item| item.as_object().is_some())
         .map(|item| item.get(self.name_key()).map_or("None".to_string(), plain))
         .collect()
   }

   fn unknown<T>(self, data: &Json, name: &str) -> Outcome<T> {
      let (one, many) = self.words();
      refuse!(
         "no {one} {} ({many}: {})",
         repr_text(name),
         listed(&self.names(data))
      )
   }
}

impl Bestiary {
   /// The names of a list's items, in its order.
   pub fn names(&self, kind: ItemKind) -> Vec<String> {
      kind.names(&self.document().data())
   }

   /// An item of a list.
   pub fn item(&self, kind: ItemKind, name: &str) -> Outcome<Json> {
      let data = self.document().data();

      match kind.place(&data, name) {
         Some(at) => Ok(data.entries(kind.list())[at].clone()),
         None => kind.unknown(&data, name),
      }
   }

   /// Whether a list has an item.
   pub fn has(&self, kind: ItemKind, name: &str) -> bool {
      kind.place(&self.document().data(), name).is_some()
   }

   /// A list's items.
   pub fn items(&self, kind: ItemKind) -> Vec<Json> {
      self.document().data().entries(kind.list()).to_vec()
   }

   /// How many entries it has.
   pub fn entry_count(&self) -> usize {
      self.document().data().entries(ItemKind::Entry.list()).len()
   }

   /// The entries' keys, in the order of their numbers.
   pub fn entry_keys(&self) -> Vec<String> {
      self.names(ItemKind::Entry)
   }

   /// The keys a dex numbers, in its order.
   pub fn dex_entries(&self, name: &str) -> Outcome<Vec<String>> {
      let dex = self.item(ItemKind::Dex, name)?;
      Ok(match dex.get("entries") {
         Some(Json::Array(keys)) => keys.iter().map(plain).collect(),
         _ => self.entry_keys(),
      })
   }

   /// Whether a dex numbers every entry in their order.
   pub fn is_of_all(dex: &Json) -> bool {
      dex.get("entries")
         .is_none_or(|entries| entries.as_text() == Some(ALL_ENTRIES))
   }

   /// The world's maps.
   pub fn map_names(&self) -> Vec<String> {
      self.world().map(|world| world.map_names()).unwrap_or_default()
   }

   /// The maps with encounter tables that are in no area.
   pub fn unplaced_maps(&self) -> Vec<String> {
      let Some(world) = self.world() else {
         return Vec::new();
      };
      let data = self.document().data();
      let areas = data.entries(ItemKind::Area.list()).iter();
      let placed: std::collections::HashSet<&str> = areas
         .flat_map(|area| area.entries("maps"))
         .filter_map(Json::as_text)
         .collect();
      let mut maps = world.map_names();
      maps.retain(|map| !placed.contains(map.as_str()) && world.map_head(map).encounters.is_some());
      maps
   }

   /// The battle's species, in its order; none without a battle.
   pub fn species_names(&self) -> Outcome<Vec<String>> {
      match self.battle_path()? {
         Some(battle) => Ok(Species::load(&battle, self.sources())?.names),
         None => Ok(Vec::new()),
      }
   }

   /// The battle's moves, in its order; none without a battle, or when it cannot be read.
   pub fn move_names(&self) -> Vec<String> {
      let battle = self.battle_path().ok().flatten();
      let names = battle.and_then(|battle| move_names(&battle, self.sources()).ok());
      names.unwrap_or_default()
   }

   /// The function of a kind.
   pub fn function(&self, kind: &str) -> Option<Json> {
      let data = self.document().data();
      let mut functions = data.entries(ItemKind::Function.list()).iter();
      functions
         .find(|function| function.text("kind") == Some(kind))
         .cloned()
   }

   /// The name of the function of a kind.
   pub fn function_name(&self, kind: &str) -> Option<String> {
      Some(self.function(kind)?.get("name").map_or("None".to_string(), plain))
   }

   /// The name of the habitat function.
   pub fn habitat_name(&self) -> Option<String> {
      self.function_name(HABITAT_KIND)
   }

   /// The name of the held items function.
   pub fn held_items_name(&self) -> Option<String> {
      self.function_name(HELD_ITEMS_KIND)
   }

   /// What the reveal rules can show: the parameters, then the functions besides the reveal.
   pub fn subjects(&self) -> Vec<String> {
      let mut names = self.names(ItemKind::Parameter);
      let functions = self.items(ItemKind::Function);
      let shown = functions
         .iter()
         .filter(|function| function.as_object().is_some() && function.text("kind") != Some(REVEAL_KIND));
      names.extend(shown.map(|function| function.get("name").map_or("None".to_string(), plain)));
      names
   }

   /// The parameters that count something: the numbers kept in the save.
   pub fn counters(&self) -> Vec<String> {
      let parameters = self.items(ItemKind::Parameter);
      parameters
         .iter()
         .filter(|own| own.text("storage") == Some("save") && own.text("kind") == Some("number"))
         .map(|own| own.get("name").map_or("None".to_string(), plain))
         .collect()
   }

   /// A value an entry gives; nothing when it leaves it out.
   pub fn value(&self, entry: &str, parameter: &str) -> Option<Json> {
      let data = self.document().data();
      data.get("values")?.get(entry)?.given(parameter).cloned()
   }
}

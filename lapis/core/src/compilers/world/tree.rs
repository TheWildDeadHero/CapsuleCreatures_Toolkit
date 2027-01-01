//! The worlds, regions and subregions of a world, and the rules their levels give their maps.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

use super::rules::{FadeRule, fade_rules_of, plain_text};
use crate::compilers::event_compiler::TRANSITIONS;
use crate::compilers::manifest_paths::{relative_to_folder, resolved};
use crate::compilers::manifests::{check_keys, is_absolute, shown};
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::format::DEFAULT_DARKNESS_LEVELS;

mod reading;

use reading::{KnownNames, add_new, check_rule, read_names};
pub use reading::{is_level_name, load};

/// The world manifest's key of the tree.
pub const TREE_KEY: &str = "worlds";

/// Which recorded flight points a flight menu lists, in the engine's order.
pub const FLIGHT_MENUS: [&str; 4] = ["all", "world", "region", "subregion"];

/// The groups of a level's rules.
pub const GROUPS: [&str; 4] = ["field", "encounters", "battle", "presentation"];

/// What a value from the map itself is called.
pub const MAP_SOURCE: &str = "map";

/// The engine header that states how many rule modules a world may name.
const MODULES_HEADER: &str = "capsule/map/world_tree.h";
const MODULES_CONSTANT: &str = "kRuleModuleBits";
const DEFAULT_MODULES: i64 = 64;

/// Most levels of a kind, and most fade rules the maps give themselves.
const MAX_LEVELS: usize = 255;

const WORLD_KEYS: &[&str] = &["name", "label", "rules", "regions"];
const REGION_KEYS: &[&str] = &["name", "label", "rules", "subregions"];
const SUBREGION_KEYS: &[&str] = &["name", "label", "rules", "maps"];
/// The key of a list of names that starts over.
pub const REPLACE_KEY: &str = "replace";
const TAG_LIST: &str = "map_tags";
const MODULE_NAMES: &str = "rule module names";
/// The world manifest's key of its advanced configuration.
pub const ADVANCED_KEY: &str = "advanced";
/// The advanced setting that lets shown names repeat.
pub const DUPLICATES_KEY: &str = "duplicate_display_names";

/// How a rule's values combine down the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combine {
   /// The nearest level that gives one.
   Nearest,
   /// The names of every level, unless one starts over.
   Names,
   /// Every level's rules, the nearest first.
   Rules,
}

/// A rule a level may set for its maps.
#[derive(Clone, Copy, Debug)]
pub struct Property {
   /// Its key, on levels and maps.
   pub key: &'static str,
   /// Its group.
   pub group: &'static str,
   /// How its values combine.
   pub combine: Combine,
   /// Whether only the tree reads the map's own value.
   pub is_tree_only: bool,
}

impl Property {
   /// Whether a map's own value is advanced configuration: the editors show it apart. The rule modules are the only
   /// rule of the tree a map never gives itself there.
   pub fn is_advanced(&self) -> bool {
      self.is_tree_only && self.combine != Combine::Names
   }
}

/// The rule with a key.
pub fn property_of(key: &str) -> Option<&'static Property> {
   PROPERTIES.iter().find(|property| property.key == key)
}

/// Every rule, in the order the editors list them.
pub const PROPERTIES: [Property; 11] = [
   property("can_run", "field", Combine::Nearest, false),
   property("darkness", "field", Combine::Nearest, false),
   property("tags", "field", Combine::Names, false),
   property("escape_point", "field", Combine::Nearest, false),
   property("flight_menu", "field", Combine::Nearest, true),
   property("encounters", "encounters", Combine::Nearest, false),
   property("rule_modules", "battle", Combine::Names, true),
   property("location", "presentation", Combine::Nearest, false),
   property("kind", "presentation", Combine::Nearest, false),
   property("transition", "presentation", Combine::Nearest, true),
   property("fade_rules", "presentation", Combine::Rules, true),
];

const fn property(key: &'static str, group: &'static str, combine: Combine, is_tree_only: bool) -> Property {
   Property {
      key,
      group,
      combine,
      is_tree_only,
   }
}

/// A checked rule.
#[derive(Clone, Debug)]
pub enum RuleValue {
   /// One value.
   One(Json),
   /// Names to add to the levels' above, or to start over with.
   Names {
      /// Whether they replace the levels' above.
      replaces: bool,
      /// The names.
      names: Vec<Json>,
   },
   /// Fade rules.
   Fades(Vec<FadeRule>),
}

/// A kind of level, the nearest to the maps last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LevelKind {
   /// The outermost.
   World,
   /// A part of a world.
   Region,
   /// A part of a region; it holds the maps.
   Subregion,
}

impl LevelKind {
   /// What messages call it.
   pub fn text(self) -> &'static str {
      match self {
         Self::World => "world",
         Self::Region => "region",
         Self::Subregion => "subregion",
      }
   }
}

impl LevelKind {
   /// Every kind, the outermost first.
   pub const ALL: [Self; 3] = [Self::World, Self::Region, Self::Subregion];

   /// The kind a word names.
   pub fn named(word: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|kind| kind.text() == word)
   }

   /// The kind above; none for a world.
   pub fn above(self) -> Option<Self> {
      match self {
         Self::World => None,
         Self::Region => Some(Self::World),
         Self::Subregion => Some(Self::Region),
      }
   }

   /// The key of the list of what a level of this kind holds.
   pub fn children_key(self) -> &'static str {
      match self {
         Self::World => "regions",
         Self::Region => "subregions",
         Self::Subregion => "maps",
      }
   }
}

/// A world, region or subregion.
#[derive(Clone, Debug)]
pub struct Level {
   /// What it is.
   pub kind: LevelKind,
   /// Its name.
   pub name: String,
   /// The number of the level above it (0 for a world, which has none).
   pub parent: usize,
   /// Its rules.
   pub rules: IndexMap<&'static str, RuleValue>,
   /// A subregion's maps.
   pub maps: Vec<String>,
   /// The name the player sees.
   pub shown: Option<String>,
}

impl Level {
   /// How messages name it.
   pub fn label(&self) -> String {
      format!("{} {}", self.kind.text(), repr_text(&self.name))
   }
}

/// A world's checked tree.
#[derive(Clone, Debug)]
pub struct WorldTree {
   /// The worlds.
   pub worlds: Vec<Level>,
   /// The regions, in tree order.
   pub regions: Vec<Level>,
   /// The subregions, in tree order.
   pub subregions: Vec<Level>,
   /// Each map's subregion.
   pub subregion_of: HashMap<String, usize>,
   /// The rule modules' names, in the order they are first used.
   pub modules: Vec<String>,
   known: KnownNames,
}

/// What a map's rules resolve to.
#[derive(Clone, Debug)]
pub enum Resolved {
   /// One value.
   One(Json),
   /// The joined names.
   Names(Vec<Json>),
   /// Fade rules with where each comes from, the nearest first.
   Fades(Vec<(FadeRule, String)>),
}

/// Every rule a map resolves to, with where its value comes from.
pub type ResolvedRules = IndexMap<&'static str, (Resolved, String)>;

/// A map as the compilers read it.
pub struct ResolvedMap {
   /// The manifest with its levels' values filled in.
   pub manifest: Json,
   /// What its rules resolve to.
   pub rules: ResolvedRules,
}

fn joined(names: &[Json]) -> String {
   match names {
      [] => "none declared".to_string(),
      names => names.iter().map(plain_text).collect::<Vec<_>>().join(", "),
   }
}

/// Checks the world's advanced settings.
pub fn check_advanced(world: &Json) -> Outcome<()> {
   let Some(raw) = world.given(ADVANCED_KEY) else {
      return Ok(());
   };
   let Some(settings) = raw.as_object() else {
      refuse!("world {ADVANCED_KEY}: an object of settings ({DUPLICATES_KEY})");
   };
   let mut unknown: Vec<&str> = settings.keys().map(String::as_str).collect();
   unknown.retain(|key| *key != DUPLICATES_KEY);
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "world {ADVANCED_KEY}: unknown setting(s) {} (the settings: {DUPLICATES_KEY})",
         unknown.join(", ")
      );
   }

   match settings.iter().find(|(_, value)| value.as_bool().is_none()) {
      Some((key, _)) => refuse!("world {ADVANCED_KEY} {key}: true or false"),
      None => Ok(()),
   }
}

/// What two owners of the same shown name are told, unless the world lets shown names repeat.
pub fn repeated_name(owners: impl IntoIterator<Item = (String, String)>, world: &Json) -> Option<String> {
   let setting = world
      .get(ADVANCED_KEY)
      .and_then(|settings| settings.get(DUPLICATES_KEY));

   if setting.and_then(Json::as_bool) == Some(true) {
      return None;
   }

   let mut first: HashMap<String, String> = HashMap::new();

   for (owner, text) in owners {
      if let Some(other) = first.get(&text) {
         return Some(format!(
            "{owner} shows the same name {} as {other} (shown names repeat only with the world's \
             \"{ADVANCED_KEY}\": {{\"{DUPLICATES_KEY}\": true}})",
            repr_text(&text)
         ));
      }

      first.insert(text, owner);
   }

   None
}

impl WorldTree {
   /// A map's levels, the nearest first.
   pub fn chain(&self, map: &str) -> Vec<&Level> {
      let Some(&subregion) = self.subregion_of.get(map) else {
         return Vec::new();
      };
      let subregion = &self.subregions[subregion];
      let region = &self.regions[subregion.parent];
      vec![subregion, region, &self.worlds[region.parent]]
   }

   /// A map's own value of a rule, checked where only the tree reads it. None for one the map's compile refuses.
   fn own_value(&self, map: &str, property: &Property, raw: &Json) -> Outcome<Option<RuleValue>> {
      if property.is_tree_only {
         let at = format!("map {} {}", repr_text(map), property.key);
         let kinds = Json::Array(self.known.kinds.clone());
         return check_rule(property.key, raw, &self.known, &kinds, &at).map(Some);
      }

      if property.combine != Combine::Names {
         return Ok(Some(RuleValue::One(raw.clone())));
      }

      let is_replace = |entries: &&crate::json::JsonObject| entries.len() == 1;
      let replaced = raw
         .as_object()
         .filter(is_replace)
         .and_then(|_| raw.list(REPLACE_KEY));
      let names = replaced.or(raw.as_array());
      Ok(names.map(|names| RuleValue::Names {
         replaces: replaced.is_some(),
         names: names.clone(),
      }))
   }

   /// Every rule a map resolves to. A rule no level gives is left out.
   pub fn resolve(&self, map: &str, manifest: &Json) -> Outcome<ResolvedRules> {
      let chain = self.chain(map);
      let mut out = ResolvedRules::new();

      for property in &PROPERTIES {
         let key = property.key;
         let own = match manifest.given(key) {
            None => None,
            Some(raw) => match self.own_value(map, property, raw)? {
               None => continue,
               own => own,
            },
         };
         let own = own.map(|value| (value, MAP_SOURCE.to_string()));
         let of_levels = chain
            .iter()
            .filter_map(|level| Some((level.rules.get(key)?.clone(), level.label())));
         let mut values = own.into_iter().chain(of_levels);

         match property.combine {
            Combine::Nearest => {
               if let Some((RuleValue::One(value), source)) = values.next() {
                  out.insert(key, (Resolved::One(value), source));
               }
            }
            Combine::Names => {
               let steps: Vec<_> = values.collect();

               if let Some(joined) = join(&steps) {
                  out.insert(key, joined);
               }
            }
            Combine::Rules => {
               let mut fades = Vec::new();
               let mut sources: Vec<String> = Vec::new();

               for (value, source) in values {
                  if let RuleValue::Fades(rules) = value
                     && !rules.is_empty()
                  {
                     fades.extend(rules.into_iter().map(|rule| (rule, source.clone())));
                     sources.push(source);
                  }
               }

               if !fades.is_empty() {
                  out.insert(key, (Resolved::Fades(fades), sources.join(", ")));
               }
            }
         }
      }

      Ok(out)
   }

   /// Every rule a map resolves to, its own rule modules checked before the other rules.
   pub fn checked_rules(&self, map: &str, manifest: &Json) -> Outcome<ResolvedRules> {
      if let Some(raw) = manifest.given("rule_modules") {
         let at = format!("map {} rule_modules", repr_text(map));
         read_names(raw, None, MODULE_NAMES, &at)?;
      }

      self.resolve(map, manifest)
   }

   /// A map with the values its levels give, as the compilers read it.
   pub fn resolved_map(&self, map: &str, manifest: &Json, file: &Path, world: &Path) -> Outcome<ResolvedMap> {
      let rules = self.checked_rules(map, manifest)?;
      let mut out = manifest.clone();

      for property in PROPERTIES.iter().filter(|property| !property.is_tree_only) {
         let key = property.key;

         match rules.get(key) {
            Some((Resolved::Names(names), _)) if !names.is_empty() || out.has(key) => {
               out.set(key, Json::Array(names.clone()));
            }
            Some((Resolved::One(value), source)) if source != MAP_SOURCE => {
               let value = match value.as_text() {
                  // A level's file is named from the world's folder, a map's from its own.
                  Some(path) if key == "encounters" => {
                     let folder = |file: &Path| file.parent().map(Path::to_path_buf).unwrap_or_default();
                     relative_to_folder(&resolved(&folder(world).join(path)), &folder(file)).into()
                  }
                  _ => value.clone(),
               };
               out.set(key, value);
            }
            _ => {}
         }
      }

      for property in PROPERTIES.iter().filter(|property| property.is_tree_only) {
         out.remove(property.key);
      }

      if let Some((Resolved::One(transition), _)) = rules.get("transition") {
         let warps = out.get_mut("events").and_then(|events| events.list_mut("warps"));

         for warp in warps
            .into_iter()
            .flatten()
            .filter(|warp| warp.as_object().is_some())
         {
            if warp.given("transition").is_none() {
               warp.set("transition", transition.clone());
            }
         }
      }

      Ok(ResolvedMap { manifest: out, rules })
   }

   /// Each map's rule modules as bits. The maps' own names join the tree's.
   pub fn module_masks(&mut self, maps: &IndexMap<String, ResolvedRules>) -> Outcome<IndexMap<String, u64>> {
      let most = engine::header_constant(MODULES_HEADER, MODULES_CONSTANT, DEFAULT_MODULES) as usize;
      let mut masks = IndexMap::new();

      for (map, rules) in maps {
         let mut mask = 0;

         if let Some((Resolved::Names(names), _)) = rules.get("rule_modules") {
            add_new(&mut self.modules, names);
            let bit_of = |name: &Json| {
               self
                  .modules
                  .iter()
                  .position(|known| name.as_text() == Some(known))
            };
            let bits = names.iter().filter_map(bit_of);
            mask = bits.fold(0, |mask, bit| mask | 1u64.checked_shl(bit as u32).unwrap_or(0));
         }

         if self.modules.len() > most {
            refuse!(
               "world {TREE_KEY}: {} rule modules; at most {most}",
               self.modules.len()
            );
         }

         masks.insert(map.clone(), mask);
      }

      Ok(masks)
   }

   /// Each map's flight menu, when a map gives its own.
   pub fn flight_menus(
      &self,
      maps: &IndexMap<String, ResolvedRules>,
      has_own: bool,
   ) -> Option<IndexMap<String, usize>> {
      let menu = |rules: &ResolvedRules| match rules.get("flight_menu") {
         Some((Resolved::One(menu), _)) => FLIGHT_MENUS
            .iter()
            .position(|known| menu.as_text() == Some(known))
            .unwrap_or(0),
         _ => 0,
      };
      has_own.then(|| {
         maps
            .iter()
            .map(|(name, rules)| (name.clone(), menu(rules)))
            .collect()
      })
   }

   /// The fade rules maps give themselves.
   pub fn map_fades(
      &self,
      maps: &IndexMap<String, ResolvedRules>,
   ) -> Outcome<IndexMap<String, Vec<FadeRule>>> {
      let mut out = IndexMap::new();

      for (name, rules) in maps {
         if let Some((Resolved::Fades(fades), _)) = rules.get("fade_rules") {
            let own = fades.iter().filter(|(_, source)| source == MAP_SOURCE);
            let own: Vec<FadeRule> = own.map(|(rule, _)| rule.clone()).collect();

            if !own.is_empty() {
               out.insert(name.clone(), own);
            }
         }
      }

      let count: usize = out.values().map(Vec::len).sum();

      if count > MAX_LEVELS {
         refuse!("world {TREE_KEY}: the maps give {count} fade rules of their own; at most {MAX_LEVELS}");
      }

      Ok(out)
   }

   /// The nearest level that holds all of some maps; nothing without maps. They must be in one world.
   pub fn place(&self, maps: &[String], at: &str) -> Outcome<Option<&Level>> {
      let chains: Vec<Vec<&Level>> = maps
         .iter()
         .map(|map| self.chain(map))
         .filter(|chain| !chain.is_empty())
         .collect();
      let Some((first, others)) = chains.split_first() else {
         return Ok(None);
      };

      for (depth, level) in first.iter().enumerate() {
         if others.iter().all(|chain| std::ptr::eq(chain[depth], *level)) {
            return Ok(Some(level));
         }
      }

      let mut worlds: Vec<&str> = chains
         .iter()
         .filter_map(|chain| Some(chain.last()?.name.as_str()))
         .collect();
      worlds.sort_unstable();
      worlds.dedup();
      refuse!(
         "{at}: its maps span the worlds {} (an area stays in one world)",
         worlds.join(", ")
      )
   }
}

/// Joins the names of a map's levels, given the nearest first.
fn join(steps: &[(RuleValue, String)]) -> Option<(Resolved, String)> {
   let mut names: Vec<Json> = Vec::new();
   let mut sources: Vec<&str> = Vec::new();

   for (value, source) in steps.iter().rev() {
      let RuleValue::Names {
         replaces,
         names: given,
      } = value
      else {
         continue;
      };

      if *replaces {
         names.clear();
         sources.clear();
      }

      for name in given {
         if !names.contains(name) {
            names.push(name.clone());

            if !sources.contains(&source.as_str()) {
               sources.push(source);
            }
         }
      }
   }

   // Without a name, the nearest value says so.
   let nearest = &steps.first()?.1;
   let source = if sources.is_empty() {
      nearest.clone()
   } else {
      sources.join(", ")
   };
   Some((Resolved::Names(names), source))
}

/// The world's maps as the compilers read them, with what the tree gives them.
pub struct TreeMaps {
   /// The checked tree.
   pub tree: WorldTree,
   /// The maps' manifests, their levels' values filled in.
   pub manifests: IndexMap<String, Rc<Json>>,
   /// The maps' rule modules, as bits.
   pub modules: IndexMap<String, u64>,
   /// The maps' flight menus, when a map gives its own.
   pub flights: Option<IndexMap<String, usize>>,
   /// The maps' own fade rules.
   pub fades: IndexMap<String, Vec<FadeRule>>,
}

/// Resolves every map of a world with a tree.
pub fn resolve_maps(
   mut tree: WorldTree,
   maps: &IndexMap<String, (PathBuf, Rc<Json>)>,
   world: &Path,
) -> Outcome<TreeMaps> {
   let mut manifests = IndexMap::new();
   let mut rules = IndexMap::new();

   for (name, (file, manifest)) in maps {
      let resolved = tree.resolved_map(name, manifest, file, world)?;
      manifests.insert(name.clone(), Rc::new(resolved.manifest));
      rules.insert(name.clone(), resolved.rules);
   }

   let has_own_menu = maps.values().any(|(_, map)| map.given("flight_menu").is_some());
   Ok(TreeMaps {
      modules: tree.module_masks(&rules)?,
      flights: tree.flight_menus(&rules, has_own_menu),
      fades: tree.map_fades(&rules)?,
      manifests,
      tree,
   })
}

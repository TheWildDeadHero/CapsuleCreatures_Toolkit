//! Reads the levels of a world and the rules each gives.

use super::*;

/// The names of the world that rules refer to.
#[derive(Clone, Debug, Default)]
pub(super) struct KnownNames {
   tags: Vec<Json>,
   pub(super) kinds: Vec<Json>,
   locations: Vec<Json>,
   darkest: i64,
}

impl KnownNames {
   fn of(world: &Json) -> Self {
      let levels = world
         .list("darkness_levels")
         .map_or(DEFAULT_DARKNESS_LEVELS, Vec::len);
      let locations = world.get("locations").and_then(Json::as_object);
      Self {
         tags: listed(world.get(TAG_LIST)),
         kinds: listed(world.get("map_kinds")),
         locations: locations
            .into_iter()
            .flat_map(|entries| entries.keys())
            .map(|name| name.as_str().into())
            .collect(),
         darkest: levels as i64,
      }
   }
}

fn listed(value: Option<&Json>) -> Vec<Json> {
   value.and_then(Json::as_array).cloned().unwrap_or_default()
}

/// Whether a text is a level's name: letters, digits and "_", a letter first.
pub fn is_level_name(text: &str) -> bool {
   text.starts_with(|c: char| c.is_ascii_alphabetic())
      && text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// A list of names, or an object that starts over with one.
pub(super) fn read_names(raw: &Json, allowed: Option<&[Json]>, what: &str, at: &str) -> Outcome<RuleValue> {
   let mut raw = raw;
   let mut replaces = false;

   if raw.as_object().is_some() {
      check_keys(Some(raw), &[REPLACE_KEY], at)?;
      raw = raw.get(REPLACE_KEY).unwrap_or(&Json::Null);
      replaces = true;
   }

   let is_name = |name: &Json| name.as_text().is_some_and(|text| !text.is_empty());
   let is_once = |names: &&Vec<Json>| {
      names.iter().all(is_name)
         && names
            .iter()
            .enumerate()
            .all(|(i, name)| !names[..i].contains(name))
   };
   let Some(names) = raw.as_array().filter(is_once) else {
      refuse!("{at}: a list of {what}, each once, or {{\"replace\": [...]}}");
   };

   for name in names {
      match allowed {
         Some(allowed) if !allowed.contains(name) => refuse!(
            "{at}: {} is not one of the world's {what} ({})",
            shown(Some(name)),
            joined(allowed)
         ),
         None if !name.as_text().is_some_and(is_level_name) => refuse!(
            "{at}: {} is not a name (letters, digits and underscores, a letter first)",
            shown(Some(name))
         ),
         _ => {}
      }
   }

   Ok(RuleValue::Names {
      replaces,
      names: names.clone(),
   })
}

/// Checks one rule's value.
pub(super) fn check_rule(
   key: &str,
   raw: &Json,
   known: &KnownNames,
   map_kinds: &Json,
   at: &str,
) -> Outcome<RuleValue> {
   let one_of = |words: &[&str]| -> Outcome<RuleValue> {
      match raw.as_text().filter(|text| words.contains(text)) {
         Some(_) => Ok(RuleValue::One(raw.clone())),
         None => refuse!("{at}: one of {}", words.join(", ")),
      }
   };
   let declared = |names: &[Json], what: &str| -> Outcome<RuleValue> {
      if names.contains(raw) {
         return Ok(RuleValue::One(raw.clone()));
      }

      refuse!(
         "{at}: {} is not one of the world's {what} ({})",
         shown(Some(raw)),
         joined(names)
      )
   };

   match key {
      "can_run" | "escape_point" if raw.as_bool().is_none() => refuse!("{at}: true or false"),
      "darkness" => {
         let darkest = known.darkest;

         if !raw
            .as_integer()
            .is_some_and(|level| (0..=darkest).contains(&level))
         {
            refuse!("{at}: a level from 0 to the world's darkest, {darkest}");
         }

         Ok(RuleValue::One(raw.clone()))
      }
      "tags" => read_names(raw, Some(&known.tags), TAG_LIST, at),
      "rule_modules" => read_names(raw, None, MODULE_NAMES, at),
      "flight_menu" => one_of(&FLIGHT_MENUS),
      "encounters" => match raw.as_text() {
         Some(path) if !path.is_empty() && !is_absolute(path) => Ok(RuleValue::One(raw.clone())),
         _ => refuse!("{at}: a capsule.encounters/1 file, relative to the world file"),
      },
      "location" => declared(&known.locations, "locations"),
      "kind" => declared(&known.kinds, "map_kinds"),
      "transition" => one_of(&TRANSITIONS),
      "fade_rules" => {
         let world = Json::object([("map_kinds", map_kinds.clone()), ("fade_rules", raw.clone())]);
         let rules = fade_rules_of(&world).map_err(|e| {
            StudioError::new(format!(
               "{at}: {}",
               e.message().replace("world fade rule", "rule")
            ))
         })?;
         Ok(RuleValue::Fades(rules))
      }
      _ => Ok(RuleValue::One(raw.clone())),
   }
}

/// Reads the tree of a world manifest; nothing when the world has none.
pub fn load(world: &Json, map_names: &[String]) -> Outcome<Option<WorldTree>> {
   let Some(raw) = world.given(TREE_KEY) else {
      return Ok(None);
   };
   let Some(worlds) = raw.as_array().filter(|worlds| !worlds.is_empty()) else {
      refuse!("world {TREE_KEY}: a list of one or more worlds");
   };
   let mut reader = TreeReader {
      world,
      map_kinds: world.get("map_kinds").cloned().unwrap_or(Json::Array(Vec::new())),
      map_names: map_names.iter().map(String::as_str).collect(),
      names: HashMap::new(),
      tree: WorldTree {
         worlds: Vec::new(),
         regions: Vec::new(),
         subregions: Vec::new(),
         subregion_of: HashMap::new(),
         modules: Vec::new(),
         known: KnownNames::of(world),
      },
   };

   for (i, source) in worlds.iter().enumerate() {
      reader.world(source, &format!("world {TREE_KEY} {i}"))?;
   }

   reader.finish(map_names).map(Some)
}

struct TreeReader<'a> {
   world: &'a Json,
   map_kinds: Json,
   map_names: std::collections::HashSet<&'a str>,
   /// Names in use, with where.
   names: HashMap<(LevelKind, String), String>,
   tree: WorldTree,
}

impl TreeReader<'_> {
   fn world(&mut self, source: &Json, at: &str) -> Outcome<()> {
      check_keys(Some(source), WORLD_KEYS, at)?;
      let level = self.level(source, LevelKind::World, 0, at)?;
      let at = level.label();
      let index = self.tree.worlds.len();
      self.tree.worlds.push(level);
      let Some(regions) = source.list("regions").filter(|regions| !regions.is_empty()) else {
         refuse!("{at}: regions lists one or more regions");
      };

      for (i, region) in regions.iter().enumerate() {
         self.region(region, index, &format!("{at} region {i}"))?;
      }

      Ok(())
   }

   fn region(&mut self, source: &Json, world: usize, at: &str) -> Outcome<()> {
      check_keys(Some(source), REGION_KEYS, at)?;
      let level = self.level(source, LevelKind::Region, world, at)?;
      let at = level.label();
      let index = self.tree.regions.len();
      self.tree.regions.push(level);
      let Some(subregions) = source.list("subregions").filter(|listed| !listed.is_empty()) else {
         refuse!("{at}: subregions lists one or more subregions");
      };

      for (i, subregion) in subregions.iter().enumerate() {
         self.subregion(subregion, index, &format!("{at} subregion {i}"))?;
      }

      Ok(())
   }

   fn subregion(&mut self, source: &Json, region: usize, at: &str) -> Outcome<()> {
      check_keys(Some(source), SUBREGION_KEYS, at)?;
      let mut level = self.level(source, LevelKind::Subregion, region, at)?;
      let at = level.label();
      let index = self.tree.subregions.len();
      let maps: Option<Vec<&str>> = match source.get("maps") {
         None => Some(Vec::new()),
         Some(maps) => maps
            .as_array()
            .and_then(|maps| maps.iter().map(Json::as_text).collect()),
      };
      let Some(maps) = maps else {
         refuse!("{at}: maps lists map names");
      };

      for map in &maps {
         let name = repr_text(map);

         if !self.map_names.contains(map) {
            refuse!("{at}: unknown map {name}");
         }

         if let Some(&other) = self.tree.subregion_of.get(*map) {
            let other = if other == index {
               level.label()
            } else {
               self.tree.subregions[other].label()
            };
            refuse!("{at}: map {name} is already in {other} (a map is in exactly one subregion)");
         }

         self.tree.subregion_of.insert(map.to_string(), index);
      }

      level.maps = maps.into_iter().map(str::to_string).collect();
      self.tree.subregions.push(level);
      Ok(())
   }

   fn level(&mut self, source: &Json, kind: LevelKind, parent: usize, at: &str) -> Outcome<Level> {
      let Some(name) = source.text("name").filter(|name| is_level_name(name)) else {
         refuse!("{at}: needs a name (letters, digits and underscores, a letter first)");
      };
      let named = (kind, name.to_string());

      if let Some(other) = self.names.get(&named) {
         refuse!(
            "{at}: another {} is named {} ({other})",
            kind.text(),
            repr_text(name)
         );
      }

      self.names.insert(named, at.to_string());
      let mut level = Level {
         kind,
         name: name.to_string(),
         parent,
         rules: IndexMap::new(),
         maps: Vec::new(),
         shown: None,
      };
      let at = level.label();
      level.shown = match source.given("label") {
         None => None,
         Some(Json::Text(label)) if !label.trim().is_empty() => Some(label.clone()),
         Some(_) => refuse!("{at} label: a name to show (text, not empty)"),
      };
      level.rules = self.rules(source.given("rules"), &at)?;
      Ok(level)
   }

   fn rules(&self, raw: Option<&Json>, at: &str) -> Outcome<IndexMap<&'static str, RuleValue>> {
      let mut out = IndexMap::new();
      let Some(raw) = raw else {
         return Ok(out);
      };
      let Some(groups) = raw.as_object() else {
         refuse!("{at} rules: expected an object of groups ({})", GROUPS.join(", "));
      };

      for (group, body) in groups {
         if !GROUPS.contains(&group.as_str()) {
            refuse!(
               "{at} rules: unknown group {} (the groups: {})",
               repr_text(group),
               GROUPS.join(", ")
            );
         }

         let at = format!("{at} rules {group}");
         let Some(entries) = body.as_object() else {
            refuse!("{at}: expected an object");
         };

         for (key, value) in entries {
            let of_group = || PROPERTIES.iter().filter(|property| property.group == group);
            let Some(property) = of_group().find(|property| property.key == key) else {
               let known: Vec<&str> = of_group().map(|property| property.key).collect();
               refuse!(
                  "{at}: unknown rule {} (the {group} rules: {})",
                  repr_text(key),
                  known.join(", ")
               );
            };
            let at = format!("{at} {key}");
            let value = check_rule(key, value, &self.tree.known, &self.map_kinds, &at)?;
            out.insert(property.key, value);
         }
      }

      Ok(out)
   }

   fn finish(mut self, map_names: &[String]) -> Outcome<WorldTree> {
      let tree = &mut self.tree;

      for (what, levels) in [
         ("worlds", &tree.worlds),
         ("regions", &tree.regions),
         ("subregions", &tree.subregions),
      ] {
         if levels.len() > MAX_LEVELS {
            refuse!("world {TREE_KEY}: {} {what}; at most {MAX_LEVELS}", levels.len());
         }

         let shown = levels
            .iter()
            .filter_map(|level| Some((level.label(), level.shown.clone()?)));

         if let Some(error) = repeated_name(shown, self.world) {
            refuse!("world {TREE_KEY}: {error}");
         }
      }

      let missing: Vec<String> = map_names
         .iter()
         .filter(|map| !tree.subregion_of.contains_key(*map))
         .map(|map| repr_text(map))
         .collect();

      if !missing.is_empty() {
         refuse!(
            "world {TREE_KEY}: map(s) {} are in no subregion (with a tree, every map is in exactly one)",
            missing.join(", ")
         );
      }

      let mut modules = Vec::new();

      for level in tree.worlds.iter().chain(&tree.regions).chain(&tree.subregions) {
         if let Some(RuleValue::Names { names, .. }) = level.rules.get("rule_modules") {
            add_new(&mut modules, names);
         }
      }

      tree.modules = modules;
      Ok(self.tree)
   }
}

pub(super) fn add_new(modules: &mut Vec<String>, names: &[Json]) {
   for name in names.iter().filter_map(Json::as_text) {
      if !modules.iter().any(|known| known == name) {
         modules.push(name.to_string());
      }
   }
}

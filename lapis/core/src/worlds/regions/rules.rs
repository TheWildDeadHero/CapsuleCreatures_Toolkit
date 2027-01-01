//! The rules levels give their maps: a level's own, the ones it inherits, and what a map resolves to.

use super::{LevelKind, known_place, level_mut, levels, name_of};
use crate::compilers::world::explain::{ExplainedMap, explain};
use crate::compilers::world::tree::{Combine, PROPERTIES, Property, REPLACE_KEY, Resolved, property_of};
use crate::error::Outcome;
use crate::json::{Json, python_line, repr_text};
use crate::refuse;
use crate::worlds::World;

use indexmap::IndexMap;

/// A level's key of its rules.
const RULES_KEY: &str = "rules";

/// The rule whose value is a list of rules that name map kinds on two sides.
const FADE_RULES: &str = "fade_rules";

/// The sides of a fade rule.
const SIDES: [&str; 2] = ["from", "to"];

/// What a level's own value is called as a source.
const HERE: &str = "here";

/// A rule as a level or a map sees it.
#[derive(Clone, Debug)]
pub struct RuleRow {
   /// The rule.
   pub rule: &'static Property,
   /// Its value; nothing when no level gives one.
   pub value: Option<Resolved>,
   /// Where the value comes from: "here", "map" or levels' "kind 'name'".
   pub source: String,
}

impl RuleRow {
   /// The value as an editor shows it.
   pub fn shown(&self) -> Option<String> {
      Some(match self.value.as_ref()? {
         Resolved::One(value) => python_line(value),
         Resolved::Names(names) => python_line(&Json::Array(names.clone())),
         Resolved::Fades(rules) => {
            let text = |(rule, _): &(crate::compilers::world::rules::FadeRule, String)| {
               let out = if rule.white_out { " (white out)" } else { "" };
               let into = if rule.white_in { " (white in)" } else { "" };
               format!("{}{out}{into}", rule.text)
            };
            rules.iter().map(text).collect::<Vec<_>>().join(", ")
         }
      })
   }
}

fn known_rule(key: &str) -> Outcome<&'static Property> {
   match property_of(key) {
      Some(property) => Ok(property),
      None => {
         let known: Vec<&str> = PROPERTIES.iter().map(|property| property.key).collect();
         refuse!(
            "unknown rule {} (the rules: {})",
            repr_text(key),
            known.join(", ")
         )
      }
   }
}

/// A level's own value of a rule.
pub fn rule_of<'a>(level: &'a Json, key: &str) -> Option<&'a Json> {
   level.get(RULES_KEY)?.get(property_of(key)?.group)?.given(key)
}

fn rule_mut<'a>(level: &'a mut Json, key: &str) -> Option<&'a mut Json> {
   level
      .get_mut(RULES_KEY)?
      .get_mut(property_of(key)?.group)?
      .get_mut(key)
}

/// Sets a rule of a level; without a value the level gives none. Whether the value fits is the compiler's to say.
pub fn set_rule(
   manifest: &mut Json,
   kind: LevelKind,
   name: &str,
   key: &str,
   value: Option<Json>,
) -> Outcome<()> {
   let level = level_mut(manifest, kind, name)?;
   let group = known_rule(key)?.group;

   if let Some(value) = value.filter(|value| !value.is_null()) {
      level
         .object_or_new(RULES_KEY)
         .object_or_new(group)
         .set(key, value);
      return Ok(());
   }

   let rules = level.object_or_new(RULES_KEY);
   let values = rules.object_or_new(group);
   values.remove(key);

   if !values.is_true() {
      rules.remove(group);
   }

   if !rules.is_true() {
      level.remove(RULES_KEY);
   }

   Ok(())
}

/// A map's own value of a rule.
pub fn own_rule<'a>(map: &'a Json, key: &str) -> Option<&'a Json> {
   map.given(property_of(key)?.key)
}

/// Sets a map's own value of an advanced rule; without a value its levels give it.
pub fn set_map_rule(map: &mut Json, key: &str, value: Option<Json>) -> Outcome<()> {
   let advanced = PROPERTIES.iter().filter(|property| property.is_advanced());
   let known: Vec<&str> = advanced.map(|property| property.key).collect();

   if !known.contains(&key) {
      refuse!(
         "a map gives itself {} on its own tabs; the advanced rules here are {}",
         repr_text(key),
         known.join(", ")
      );
   }

   match value.filter(|value| !value.is_null()) {
      Some(value) => map.set(key, value),
      None => {
         map.remove(key);
      }
   }

   Ok(())
}

// -- names in rules --------------------------------------------------------------------------------------------------

/// The names of a rule's value: a list, or an object that starts over with one.
fn names_of(value: &Json) -> Option<&Vec<Json>> {
   value.as_array().or_else(|| value.list(REPLACE_KEY))
}

/// Whether a rule's value names a tag, a map kind or a location.
fn is_naming(value: &Json, key: &str, name: &str) -> bool {
   if key == FADE_RULES {
      let rules = value.as_array().into_iter().flatten();
      return rules
         .filter(|rule| rule.as_object().is_some())
         .any(|rule| SIDES.iter().any(|side| rule.text(side) == Some(name)));
   }

   match names_of(value) {
      Some(names) => names.iter().any(|named| named.as_text() == Some(name)),
      None => value.as_text() == Some(name),
   }
}

/// The levels whose rules name a tag, a map kind or a location, as "kind 'name' rule".
pub fn rule_users(manifest: &Json, keys: &[&str], name: &str) -> Vec<String> {
   let mut users = Vec::new();

   for kind in LevelKind::ALL {
      for level in levels(manifest, kind) {
         let naming = keys
            .iter()
            .filter(|key| rule_of(level, key).is_some_and(|value| is_naming(value, key, name)));
         users.extend(naming.map(|key| format!("{} {} {key}", kind.text(), repr_text(&name_of(level)))));
      }
   }

   users
}

/// Follows a renamed tag, map kind or location into the levels' rules. Gives the rules changed.
pub fn rename_in_rules(manifest: &mut Json, keys: &[&str], old: &str, new: &str) -> usize {
   let mut changed = 0;

   for place in LevelKind::ALL
      .into_iter()
      .flat_map(|kind| super::places(manifest, kind))
      .collect::<Vec<_>>()
   {
      let Some(level) = place.get_mut(manifest) else {
         continue;
      };

      for key in keys {
         let Some(value) = rule_mut(level, key).filter(|value| is_naming(value, key, old)) else {
            continue;
         };
         changed += 1;
         rename_in_value(value, key, old, new);
      }
   }

   changed
}

fn rename_in_value(value: &mut Json, key: &str, old: &str, new: &str) {
   if key == FADE_RULES {
      for rule in value.as_array_mut().into_iter().flatten() {
         for side in SIDES {
            if rule.text(side) == Some(old) {
               rule.set(side, new);
            }
         }
      }

      return;
   }

   if value.as_text().is_some() {
      *value = new.into();
      return;
   }

   let names = match value {
      Json::Array(names) => Some(names),
      value => value.list_mut(REPLACE_KEY),
   };
   let named = names
      .into_iter()
      .flatten()
      .find(|named| named.as_text() == Some(old));
   named.into_iter().for_each(|named| *named = new.into());
}

// -- what counts -----------------------------------------------------------------------------------------------------

/// A level's rules: its own, else the nearest value of the levels above; lists of names are joined, the world's
/// first.
pub fn level_rows(manifest: &Json, kind: LevelKind, name: &str) -> Outcome<Vec<RuleRow>> {
   let mut path = Vec::new();
   let mut at = Some((known_place(manifest, kind, name)?, kind));

   while let Some((place, kind)) = at {
      path.extend(place.get(manifest).map(|level| (kind, level)));
      at = place.above().zip(kind.above());
   }

   let source = |(of, level): &(LevelKind, &Json)| {
      if *of == kind {
         HERE.to_string()
      } else {
         format!("{} {}", of.text(), repr_text(&name_of(level)))
      }
   };
   let row = |rule: &'static Property| {
      let values = path.iter();
      let found: Vec<(&Json, String)> = values
         .filter_map(|at| Some((rule_of(at.1, rule.key)?, source(at))))
         .collect();
      let Some((nearest, nearest_source)) = found.first().cloned() else {
         return RuleRow {
            rule,
            value: None,
            source: String::new(),
         };
      };

      if rule.combine != Combine::Names {
         return RuleRow {
            rule,
            value: Some(Resolved::One(nearest.clone())),
            source: nearest_source,
         };
      }

      let mut names: Vec<Json> = Vec::new();

      for (value, _) in found.iter().rev() {
         if value.as_object().is_some() {
            names.clear();
         }

         // A text in the place of a list shows letter by letter.
         let letters = value.as_text().unwrap_or_default().chars();
         let new: Vec<Json> = names_of(value)
            .into_iter()
            .flatten()
            .cloned()
            .chain(letters.map(|letter| letter.to_string().into()))
            .filter(|name| !names.contains(name))
            .collect();
         names.extend(new);
      }

      let sources: Vec<&str> = found.iter().rev().map(|(_, source)| source.as_str()).collect();
      RuleRow {
         rule,
         value: Some(Resolved::Names(names)),
         source: sources.join(", "),
      }
   };
   Ok(PROPERTIES.iter().map(row).collect())
}

/// What a map resolves to, rule by rule.
pub fn map_rows(map: Option<&ExplainedMap>) -> Vec<RuleRow> {
   let row = |rule: &'static Property| {
      let found = map.and_then(|map| map.rules.get(rule.key)).cloned();
      let (value, source) = found.unzip();
      RuleRow {
         rule,
         value,
         source: source.unwrap_or_default(),
      }
   };
   PROPERTIES.iter().map(row).collect()
}

impl World {
   /// Every map's place in the tree and what it resolves to, unsaved changes included; nothing without a tree.
   pub fn explain_rules(&self) -> Outcome<Option<IndexMap<String, ExplainedMap>>> {
      explain(self.file().path(), self.current_sources())
   }
}

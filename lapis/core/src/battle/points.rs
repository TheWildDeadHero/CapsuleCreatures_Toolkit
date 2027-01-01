//! The ruleset's modifier points: values of a pipeline that handlers of passives, items, statuses and other owners can
//! change.

use super::effect_owners::owner_list;
use super::effect_sources::owner_name;
use super::pipelines::{PIPELINES_KEY, checked_range, swap_beside};
use super::project::BattleProject;
use super::renames::{REFERENCES_SHOWN, shown_name};
use crate::compilers::battle::pipelines::OwnerList;
use crate::compilers::ruleset::contract::{
   HOLDER_SOURCES, HOLDERS, MAX_POINTS, MOVE_TYPE_POINT, POINT_SOURCES, POINT_VALUE_RANGE,
};
use crate::compilers::ruleset::is_formula_name;
use crate::error::Outcome;
use crate::json::{Json, JsonObject, plain, repr_text};
use crate::refuse;

/// The ruleset's key of the points.
pub const POINTS_KEY: &str = "points";

/// The keys of a point.
pub const POINT_KEYS: [&str; 3] = ["holder", "sources", "range"];

/// Whose handlers of a point run when the ruleset does not say.
pub const DEFAULT_HOLDER: &str = "user";

/// The points the engine itself runs, with what it does with them.
pub const RESERVED_POINTS: [(&str, &str); 1] = [(
   MOVE_TYPE_POINT,
   "reserved name: the engine runs this point on a move's type before each hit's chart and same-type checks (move.type \
    then reads the hit's type); a value that names no type keeps the move's own. Its handlers are typically the move's \
    own (source move).",
)];

/// A point of the ruleset.
#[derive(Clone, Debug, PartialEq)]
pub struct PointRow {
   /// Its name.
   pub name: String,
   /// Its number.
   pub id: usize,
   /// Whose handlers run.
   pub holder: String,
   /// What they come from, in the order they run.
   pub sources: Vec<Json>,
   /// The range of its value; empty when the ruleset has none.
   pub range: Vec<Json>,
}

/// The points of a ruleset as it writes them.
fn listed(ruleset: &Json) -> impl Iterator<Item = (&String, &Json)> {
   let points = ruleset.get(POINTS_KEY).and_then(Json::as_object);
   points.into_iter().flatten()
}

/// The names of a ruleset's points, in the order of their numbers.
pub fn point_names(ruleset: &Json) -> Vec<String> {
   listed(ruleset).map(|(name, _)| name.clone()).collect()
}

/// What a point can come from: a battler's things, the weather and the move; then the things of its holder.
pub fn point_sources() -> impl Iterator<Item = &'static str> {
   POINT_SOURCES.into_iter().chain(HOLDER_SOURCES)
}

/// Refuses a point the ruleset does not have.
fn check_point(ruleset: &Json, name: &str) -> Outcome<()> {
   if listed(ruleset).any(|(own, point)| own == name && point.as_object().is_some()) {
      return Ok(());
   }

   let names = point_names(ruleset);
   let names = if names.is_empty() {
      "none".to_string()
   } else {
      names.join(", ")
   };
   refuse!("no point {} (points: {names})", repr_text(name))
}

/// A point, to change.
fn point_mut<'a>(ruleset: &'a mut Json, name: &str) -> Outcome<&'a mut Json> {
   check_point(ruleset, name)?;
   Ok(ruleset.object_or_new(POINTS_KEY).object_or_new(name))
}

/// Checks a point's sources: known ones, each once.
fn checked_sources(value: &Json) -> Outcome<Json> {
   let known: Vec<&str> = point_sources().collect();
   let is_known = |source: &Json| source.as_text().is_some_and(|source| known.contains(&source));
   let Some(sources) = value.as_array().filter(|sources| sources.iter().all(is_known)) else {
      refuse!("sources are a list of {}", known.join(", "));
   };

   if (1..sources.len()).any(|index| sources[..index].contains(&sources[index])) {
      refuse!("a source is listed twice");
   }

   Ok(value.clone())
}

fn check_holder(holder: Option<&str>) -> Outcome<()> {
   if !holder.is_some_and(|holder| HOLDERS.contains(&holder)) {
      refuse!("holder: one of {}", HOLDERS.join(", "));
   }

   Ok(())
}

/// Adds a point; without a range its value keeps the one handlers see.
pub fn add_point(
   ruleset: &mut Json,
   name: &str,
   holder: &str,
   sources: &Json,
   range: Option<&Json>,
) -> Outcome<()> {
   if !is_formula_name(name) {
      refuse!(
         "a point name is a lower-case identifier (got {})",
         repr_text(name)
      );
   }

   let names = point_names(ruleset);

   if names.iter().any(|own| own == name) {
      refuse!("there is already a point {}", repr_text(name));
   }

   if names.len() >= MAX_POINTS {
      refuse!("at most {MAX_POINTS} points");
   }

   check_holder(Some(holder))?;
   let sources = checked_sources(sources)?;
   let range = match range {
      Some(range) => checked_range(range)?,
      None => Json::array([POINT_VALUE_RANGE.0, POINT_VALUE_RANGE.1]),
   };
   let point = Json::object([("holder", holder.into()), ("sources", sources), ("range", range)]);
   ruleset.object_or_new(POINTS_KEY).set(name, point);
   Ok(())
}

/// Changes a point's holder, its sources or its range.
pub fn set_point(ruleset: &mut Json, name: &str, key: &str, value: &Json) -> Outcome<()> {
   let point = point_mut(ruleset, name)?;
   let value = match key {
      "holder" => {
         check_holder(value.as_text())?;
         value.clone()
      }
      "sources" => checked_sources(value)?,
      "range" => checked_range(value)?,
      _ => refuse!("a point has {}, not {}", POINT_KEYS.join(", "), repr_text(key)),
   };
   point.set(key, value);
   Ok(())
}

/// Adds a source to a point, before the one at a place or at the end.
pub fn add_source(ruleset: &mut Json, name: &str, source: &str, index: Option<usize>) -> Outcome<()> {
   let point = point_mut(ruleset, name)?;
   let mut sources = point.entries("sources").to_vec();
   let index = index.unwrap_or(sources.len()).min(sources.len());
   sources.insert(index, source.into());
   point.set("sources", checked_sources(&Json::Array(sources))?);
   Ok(())
}

/// The place of a source among a point's.
fn source_index(point: &Json, name: &str, source: &str) -> Outcome<usize> {
   let mut sources = point.entries("sources").iter();

   match sources.position(|own| own.as_text() == Some(source)) {
      Some(index) => Ok(index),
      None => refuse!("point {name} has no source {}", repr_text(source)),
   }
}

/// Takes a source from a point.
pub fn remove_source(ruleset: &mut Json, name: &str, source: &str) -> Outcome<()> {
   let point = point_mut(ruleset, name)?;
   let index = source_index(point, name, source)?;

   if let Some(sources) = point.list_mut("sources") {
      sources.remove(index);
   }

   Ok(())
}

/// Moves a source of a point, which changes the order of the handlers. Tells whether it moved.
pub fn move_source(ruleset: &mut Json, name: &str, source: &str, moves_down: bool) -> Outcome<bool> {
   let point = point_mut(ruleset, name)?;
   let index = source_index(point, name, source)?;
   let sources = point.list_mut("sources");
   Ok(sources.is_some_and(|sources| swap_beside(sources, index, moves_down)))
}

impl BattleProject {
   /// The ruleset's points, in the order of their numbers.
   pub fn point_catalog(&self) -> Vec<PointRow> {
      let ruleset = self.ruleset().data();
      let row = |(id, (name, point)): (usize, (&String, &Json))| PointRow {
         name: name.clone(),
         id,
         holder: point.get("holder").map_or(DEFAULT_HOLDER.to_string(), plain),
         sources: point.entries("sources").to_vec(),
         range: point.entries("range").to_vec(),
      };
      listed(&ruleset).enumerate().map(row).collect()
   }

   /// The owners whose logic handles a point, as their list and name; sources that cannot be read are left out.
   fn logic_point_owners(&self, point: &str) -> Vec<(&'static str, String)> {
      let mut found = Vec::new();

      for file in self.effects().keys() {
         let Ok(source) = self.shared_source(file) else {
            continue;
         };

         for (owner, _) in &source.owners {
            let (kind, name) = owner_name(owner);
            let mut handlers = owner.entries("handlers").iter();

            if let Some(list) = owner_list(kind)
               && handlers.any(|handler| handler.text("point") == Some(point))
            {
               found.push((list, name.to_string()));
            }
         }
      }

      found
   }

   /// What uses a point: the steps that run it, and the owners with a handler for it.
   pub fn point_users(&self, name: &str) -> Vec<String> {
      let mut found = Vec::new();
      let ruleset = self.ruleset().data();
      let pipelines = ruleset.get(PIPELINES_KEY).and_then(Json::as_object);

      for (pipeline, steps) in pipelines.into_iter().flat_map(JsonObject::iter) {
         for (index, step) in steps.as_array().into_iter().flatten().enumerate() {
            if step.text("point") == Some(name) && step.has("on") {
               found.push(format!("pipeline {pipeline} step {index}"));
            }
         }
      }

      let in_logic = self.logic_point_owners(name);

      for list in OwnerList::ALL {
         for entry in self
            .list(list.key())
            .iter()
            .filter(|entry| entry.as_object().is_some())
         {
            let mut handlers = entry.entries("handlers").iter();
            let is_owner = |(own, owner): &(&str, String)| {
               *own == list.key() && entry.text("name") == Some(owner.as_str())
            };

            if handlers.any(|handler| handler.text("point") == Some(name)) || in_logic.iter().any(is_owner) {
               found.push(format!("{} {}", list.kind(), shown_name(entry)));
            }
         }
      }

      found
   }

   /// Removes a point that nothing uses; the numbers of those after it move down.
   pub fn remove_point(&self, name: &str, label: &str) -> Outcome<()> {
      check_point(&self.ruleset().data(), name)?;
      let users = self.point_users(name);

      if !users.is_empty() {
         let shown = &users[..users.len().min(REFERENCES_SHOWN)];
         refuse!("point {} is still used by: {}", repr_text(name), shown.join(", "));
      }

      self.ruleset().edit(label, |ruleset| {
         ruleset.object_or_new(POINTS_KEY).remove(name);
         Ok(())
      })
   }
}

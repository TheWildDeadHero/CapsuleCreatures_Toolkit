//! The events of imported maps: what still fits in this world comes along.

use indexmap::IndexMap;

use super::importer::ImportContext;
use crate::compilers::script_names::ScriptNames;
use crate::compilers::world::rules::is_truthy;
use crate::error::Outcome;
use crate::json::{Json, repr};

/// A map's warps.
fn warps(map: &Json) -> Vec<&Json> {
   let listed = map
      .get("events")
      .map(|events| events.entries("warps"))
      .unwrap_or_default();
   listed.iter().filter(|warp| warp.as_object().is_some()).collect()
}

/// The number of the warp a warp lands on.
fn landing(warp: &Json) -> Option<usize> {
   let number = if warp.has("warp") {
      warp.integer("warp")?
   } else {
      0
   };
   usize::try_from(number).ok()
}

/// Which warps of each new map stay: those that land on a warp that stays.
fn kept_warps(
   maps: &IndexMap<String, String>,
   new_maps: &IndexMap<String, Json>,
) -> IndexMap<String, Vec<bool>> {
   let lands = |warp: &Json| warp.text("to").and_then(|to| maps.get(to));
   let mut kept: IndexMap<String, Vec<bool>> = new_maps
      .iter()
      .map(|(name, map)| {
         let lands = warps(map).into_iter().map(|warp| lands(warp).is_some());
         (name.clone(), lands.collect())
      })
      .collect();

   loop {
      let mut dropped = Vec::new();

      for (name, map) in new_maps {
         for (i, warp) in warps(map).into_iter().enumerate().filter(|(i, _)| kept[name][*i]) {
            let arrives = lands(warp)
               .and_then(|to| kept.get(to))
               .zip(landing(warp))
               .is_some_and(|(arrivals, number)| arrivals.get(number) == Some(&true));

            if !arrives {
               dropped.push((name.clone(), i));
            }
         }
      }

      if dropped.is_empty() {
         return kept;
      }

      for (name, i) in dropped {
         kept[&name][i] = false;
      }
   }
}

/// Whether this world has every name an event gives.
fn is_known(event: &Json, names: &Outcome<ScriptNames>) -> bool {
   let Ok(names) = names else {
      return false;
   };
   let has = |key: &str| match (event.given(key), key) {
      (None, _) => true,
      (name, "script") => names.script(name, "").is_ok(),
      (name, "var") => names.variable(name, "").is_ok(),
      (name, _) => names.flag(name, "").is_ok(),
   };
   event.as_object().is_some() && ["script", "var", "flag"].iter().all(|key| has(key))
}

/// Keeps the events that still fit: warps between imported maps, with their new numbers, and triggers and signs whose
/// scripts, flags and variables this world has.
pub(super) fn import(context: &mut ImportContext) -> Outcome<Vec<String>> {
   let mut lines = follow_areas(context);
   let kept = kept_warps(context.maps, context.new_maps);
   let mut dropped = 0;

   for (name, map) in context.new_maps.iter_mut() {
      let Some(mut events) = map.get("events").filter(|e| e.as_object().is_some()).cloned() else {
         continue;
      };
      let warps: Vec<Json> = events
         .entries("warps")
         .iter()
         .filter(|warp| warp.as_object().is_some())
         .cloned()
         .collect();
      let mut staying = Vec::new();

      for (i, mut warp) in warps.into_iter().enumerate() {
         let to = warp
            .text("to")
            .and_then(|to| context.maps.get(to))
            .filter(|_| kept[name][i]);
         let (Some(to), Some(number)) = (to, landing(&warp)) else {
            dropped += 1;
            continue;
         };
         let before = kept[to][..number].iter().filter(|stays| **stays).count() as i64;
         warp.set("to", to.as_str());
         warp.set("warp", before);
         staying.push(warp);
      }

      events.set("warps", Json::Array(staying));

      for kind in ["triggers", "signs"] {
         let listed = events.entries(kind).to_vec();
         let count = listed.len();
         let fitting: Vec<Json> = listed
            .into_iter()
            .filter(|event| is_known(event, context.names))
            .collect();
         dropped += count - fitting.len();
         events.set(kind, Json::Array(fitting));
      }

      if let Some(kinds) = events.as_object_mut() {
         kinds.retain(|_, listed| is_truthy(Some(listed)));
      }

      if is_truthy(Some(&events)) {
         map.set("events", events);
      } else {
         map.remove("events");
      }
   }

   if dropped > 0 {
      let why = match context.names {
         Ok(_) => "they name maps not imported, or scripts, flags or variables this world lacks".to_string(),
         Err(problem) => problem.to_string(),
      };
      lines.push(format!("events: {dropped} left out ({why})"));
   }

   Ok(lines)
}

/// Maps that share an area keep it when its first map came along.
fn follow_areas(context: &mut ImportContext) -> Vec<String> {
   let mut lines = Vec::new();

   for (name, map) in context.new_maps.iter_mut() {
      let Some(area) = map.get("area").cloned() else {
         continue;
      };

      match area.as_text().and_then(|area| context.maps.get(area)) {
         Some(new) => map.set("area", new.as_str()),
         None => {
            map.remove("area");
            lines.push(format!(
               "map {name}: its area {} was not imported; it is its own area now",
               repr(&area)
            ));
         }
      }
   }

   lines
}

//! Objects of imported maps: only those whose scripts, flags and variables the world has are kept.

use crate::compilers::script_names::ScriptNames;
use crate::error::Outcome;
use crate::json::Json;
use crate::python_text;
use crate::worlds::importer::ImportContext;

/// Keeps the imported maps' objects that the world's scripts allow.
pub fn import(context: &mut ImportContext) -> Outcome<Vec<String>> {
   let names = context.names.as_ref().ok();
   let left_out: usize = context
      .new_maps
      .values_mut()
      .map(|map| import_map(map, names))
      .sum();

   if left_out == 0 {
      return Ok(Vec::new());
   }

   let why = match context.names {
      Ok(_) => "they name scripts, flags or variables this world lacks",
      Err(problem) => problem.message(),
   };
   Ok(vec![format!("objects: {left_out} left out ({why})")])
}

/// Turns the fields that older worlds replace while a flag is set (the first counts) into pages (the last counts).
fn turn_overrides(object: &mut Json) {
   let Some(Json::Array(overrides)) = object.remove("overrides") else {
      return;
   };
   let page = |replaced: &Json| {
      let mut fields = replaced.as_object()?.clone();
      let flag = fields.shift_remove("flag")?;
      let mut page = Json::object([("when", Json::object([("flag", flag)]))]);

      for (field, value) in fields {
         page.set(&field, value);
      }

      Some(page)
   };
   let pages: Vec<Json> = overrides.iter().rev().filter_map(page).collect();

   if !pages.is_empty() {
      object.list_or_new("pages").extend(pages);
   }
}

/// The flags that a route sets and clears.
fn route_flags(target: &Json) -> Vec<Json> {
   let steps = target
      .get("route")
      .map_or(&[][..], |route| route.entries("steps"));
   let flag = |step: &Json| match python_text::words(step.as_text()?).as_slice() {
      ["set" | "clear", flag] => Some(Json::from(*flag)),
      _ => None,
   };
   steps.iter().filter_map(flag).collect()
}

/// Whether the world has all names an object uses.
fn is_known(object: &Json, names: Option<&ScriptNames>) -> bool {
   let given = |target: &Json, field: &str| target.given(field).cloned();
   let mut scripts = vec![given(object, "script")];
   let mut flags = vec![given(object, "flag")];
   let mut variables = Vec::new();
   flags.extend(route_flags(object).into_iter().map(Some));
   flags.extend(object.get("spotter").map(|spotter| given(spotter, "until")));

   for page in object.entries("pages") {
      if let Some(when) = page.get("when") {
         flags.push(given(when, "flag"));
         variables.push(given(when, "var"));
      }

      scripts.push(given(page, "script"));
      flags.extend(route_flags(page).into_iter().map(Some));
   }

   let mut needed = [scripts, flags, variables].map(|names| names.into_iter().flatten().collect::<Vec<_>>());
   let Some(names) = names else {
      return needed.iter().all(Vec::is_empty);
   };
   let is_missing = |name: &Json, has: &dyn Fn(&str) -> bool| !name.as_text().is_some_and(has);
   let [scripts, flags, variables] = &mut needed;
   let known = names.scripts.as_ref();
   scripts.retain(|name| is_missing(name, &|name| known.is_some_and(|known| known.contains_key(name))));
   flags.retain(|name| is_missing(name, &|name| names.flags.contains_key(name)));
   variables.retain(|name| is_missing(name, &|name| names.variables.contains_key(name)));
   needed.iter().all(Vec::is_empty)
}

/// Keeps a map's known objects, and gives how many it left out.
fn import_map(map: &mut Json, names: Option<&ScriptNames>) -> usize {
   // The objects keep their place among the map's keys.
   let mut objects = match map.get("objects").cloned() {
      None | Some(Json::Null) => return 0,
      Some(Json::Array(objects)) => objects,
      Some(_) => {
         map.remove("objects");
         return 1;
      }
   };
   let count = objects.len();
   objects.retain_mut(|object| {
      turn_overrides(object);
      object.as_object().is_some() && is_known(object, names)
   });
   let left_out = count - objects.len();

   if objects.is_empty() {
      map.remove("objects");
   } else {
      map.set("objects", Json::Array(objects));
   }

   left_out
}

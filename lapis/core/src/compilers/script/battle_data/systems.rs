//! The structure's eggs, nurseries and contacts.

use super::super::language::index_in;
use super::{is_lower_name, is_short, keys};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

use super::super::super::manifests::shown;

/// What happens around a call that may run a script.
pub const CALL_EVENTS: [&str; 3] = ["ring", "arrive", "lose"];

/// What the only nursery of a game is called.
const ONLY_NURSERY: &str = "nursery";

/// Longest name of a nursery, a contact list or a call method.
const MAX_NAME: usize = 24;

/// Longest label.
const MAX_LABEL: usize = 16;

/// Who calls.
const CALL_DIRECTIONS: [&str; 2] = ["outgoing", INCOMING];

/// The direction of a method whose contacts call the player.
const INCOMING: &str = "incoming";

/// The moments of a call that may change a contact.
const CALL_MOMENTS: [&str; 4] = ["answered", "unanswered", "arrived", "lost"];

/// The keys of a nursery in a list of several.
const NURSERY_KEYS: [&str; 7] = ["name", "slots", "method", "check", "odds_scale", "gain", "fee"];

/// A game's eggs and nurseries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Eggs {
   /// Whether it has eggs.
   pub has_eggs: bool,
   /// Its nurseries' names.
   pub nurseries: Vec<String>,
   /// The script that runs when an egg hatches.
   pub hatch_script: Option<String>,
}

/// A way to call contacts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallMethod {
   /// Its name.
   pub name: String,
   /// Whether the contacts call the player.
   pub is_incoming: bool,
}

/// A game's contacts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calls {
   /// The contact lists' names.
   pub lists: Vec<String>,
   /// The call methods.
   pub methods: Vec<CallMethod>,
   /// The scripts of the events, by [`CALL_EVENTS`].
   pub scripts: [Option<String>; CALL_EVENTS.len()],
}

/// Reads the eggs and nurseries of a battle.
pub fn eggs(battle: &Json, file: &str) -> Outcome<Eggs> {
   let eggs = battle.get("eggs").filter(|eggs| eggs.as_object().is_some());
   Ok(Eggs {
      has_eggs: eggs.is_some(),
      nurseries: nurseries(battle, file)?,
      hatch_script: eggs
         .and_then(|eggs| eggs.text("hatch_script"))
         .map(str::to_string),
   })
}

fn nurseries(battle: &Json, file: &str) -> Outcome<Vec<String>> {
   let one = battle.given("nursery");
   let Some(several) = battle.given("nurseries") else {
      return Ok(one.map(|_| ONLY_NURSERY.to_string()).into_iter().collect());
   };

   if one.is_some() {
      refuse!("{file}: nursery or nurseries, not both");
   }

   let list = several.as_array().filter(|list| !list.is_empty());
   let Some(list) = list else {
      refuse!("{file}: nurseries: a list of one or more nurseries");
   };
   let mut names: Vec<String> = Vec::new();

   for (k, nursery) in list.iter().enumerate() {
      let at = format!("{file}: nurseries[{k}]");
      keys::check(Some(nursery), &NURSERY_KEYS, &at)?;
      let name = short_name(nursery, &at)?;

      if names.contains(&name) {
         refuse!("{at}.name: '{name}' is the name of two nurseries");
      }

      names.push(name);
   }

   Ok(names)
}

fn short_name(record: &Json, at: &str) -> Outcome<String> {
   match record.text("name") {
      Some(name) if is_lower_name(name) && name.len() <= MAX_NAME => Ok(name.to_string()),
      _ => refuse!("{at}.name: 1 to {MAX_NAME} lower-case letters, digits and _ (a letter first)"),
   }
}

/// Every expression of the nurseries.
pub fn nursery_expressions(battle: &Json) -> Vec<String> {
   let nurseries = battle
      .get("nursery")
      .into_iter()
      .chain(battle.entries("nurseries"));
   nurseries
      .flat_map(|nursery| ["gain", "fee"].map(|key| nursery.get(key)?.text("value").map(str::to_string)))
      .flatten()
      .collect()
}

/// Reads the contacts of a battle.
pub fn calls(battle: &Json, file: &str) -> Outcome<Calls> {
   let Some(section) = battle.given("calls") else {
      return Ok(Calls::default());
   };
   let at = format!("{file}: calls");
   keys::check(Some(section), &["lists", "methods", "scripts"], &at)?;
   let list_keys = ["name", "label", "capacity", "accepts"];
   let lists = named(section, "lists", &list_keys, &at)?;

   if lists.is_empty() {
      refuse!("{at}.lists: a list of one or more contact lists");
   }

   let mut methods = Vec::new();
   let method_names = named(section, "methods", &keys::CALL_METHOD, &at)?;

   for (k, (name, method)) in method_names
      .into_iter()
      .zip(section.entries("methods"))
      .enumerate()
   {
      let at = format!("{at}.methods[{k}]");
      let list = method.text("list");

      if !lists.iter().any(|known| Some(known.as_str()) == list) {
         refuse!(
            "{at}.list: {} is not a contact list ({})",
            shown(method.get("list")),
            lists.join(", ")
         );
      }

      let direction = if method.has("direction") {
         method.text("direction")
      } else {
         Some(CALL_DIRECTIONS[0])
      };

      if !direction.is_some_and(|direction| CALL_DIRECTIONS.contains(&direction)) {
         refuse!("{at}.direction: one of {}", CALL_DIRECTIONS.join(", "));
      }

      methods.push(CallMethod {
         name,
         is_incoming: direction == Some(INCOMING),
      });
   }

   let mut scripts = [const { None }; CALL_EVENTS.len()];

   if section.has("scripts") {
      let given = section.get("scripts");
      keys::check(given, &CALL_EVENTS, &format!("{at}.scripts"))?;

      for (event, script) in given.and_then(Json::as_object).into_iter().flatten() {
         let name = script.as_text().filter(|name| !name.is_empty());
         let (Some(place), Some(name)) = (index_in(&CALL_EVENTS, event), name) else {
            refuse!("{at}.scripts.{event}: a script name (or leave it out)");
         };
         scripts[place] = Some(name.to_string());
      }
   }

   Ok(Calls {
      lists,
      methods,
      scripts,
   })
}

/// The names of one of the section's lists, with their keys and labels checked.
fn named(section: &Json, key: &str, allowed: &[&str], at: &str) -> Outcome<Vec<String>> {
   if section.has(key) && section.list(key).is_none() {
      refuse!("{at}.{key}: a list");
   }

   let mut names: Vec<String> = Vec::new();

   for (k, entry) in section.entries(key).iter().enumerate() {
      let at = format!("{at}.{key}[{k}]");
      keys::check(Some(entry), allowed, &at)?;
      let name = short_name(entry, &at)?;

      if names.contains(&name) {
         refuse!("{at}.name: '{name}' is there twice");
      }

      if entry.has("label") && is_short(entry.get("label"), MAX_LABEL).is_none() {
         refuse!("{at}.label: 1 to {MAX_LABEL} letters");
      }

      names.push(name);
   }

   Ok(names)
}

/// Every expression of the contacts.
pub fn call_expressions(battle: &Json) -> Vec<String> {
   let Some(section) = battle.get("calls") else {
      return Vec::new();
   };
   let mut found: Vec<Option<&str>> = section
      .entries("lists")
      .iter()
      .map(|list| list.text("accepts"))
      .collect();

   fn value_in<'a>(from: Option<&'a Json>, outer: &str, inner: &str) -> Option<&'a str> {
      from?.get(outer)?.text(inner)
   }

   for method in section.entries("methods") {
      let arrives = method.get("arrives");
      found.extend([
         method.text("requires"),
         value_in(Some(method), "odds", "value"),
         value_in(Some(method), "fee", "value"),
         arrives.and_then(|arrives| arrives.text("after")),
         value_in(arrives, "odds", "value"),
         method.text("rest"),
      ]);

      for moment in CALL_MOMENTS {
         let changes = method
            .get("changes")
            .map_or(&[][..], |changes| changes.entries(moment));
         found.extend(changes.iter().map(|change| change.text("value")));
      }
   }

   found.into_iter().flatten().map(str::to_string).collect()
}

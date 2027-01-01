//! Objects and pages in one line each.

use super::{DEFAULT_FREQUENCY, DEFAULT_SPEED, STATIC, TRIGGERS, is_ranged};
use crate::json::{Json, plain};
use crate::map_contents::shown_plainly;

fn or(target: &Json, field: &str, without: &str) -> String {
   target.get(field).map_or(without.to_string(), plain)
}

fn joined(values: &[Json]) -> String {
   values.iter().map(plain).collect::<Vec<_>>().join(", ")
}

/// A pair of cells as "2x1".
fn range_text(range: &Json) -> Option<String> {
   match range.as_array()?.as_slice() {
      [x, y] => Some(format!("{}x{}", plain(x), plain(y))),
      _ => None,
   }
}

/// How something moves. An object's defaults are left out; what a page replaces is not.
fn motion_parts(target: &Json, is_object: bool) -> Vec<String> {
   let mut parts = Vec::new();
   let fields: [(&str, Json); 2] = [
      ("speed", DEFAULT_SPEED.into()),
      ("frequency", DEFAULT_FREQUENCY.into()),
   ];

   for (field, default) in fields {
      if let Some(value) = target.get(field).filter(|value| !is_object || **value != default) {
         parts.push(format!("{field} {}", plain(value)));
      }
   }

   if let Some(options) = target
      .get("options")
      .and_then(Json::as_object)
      .filter(|options| !is_object || !options.is_empty())
   {
      let of = |wanted: bool, prefix: &'static str| {
         let found = options
            .iter()
            .filter(move |(_, value)| value.as_bool() == Some(wanted));
         found.map(move |(option, _)| format!("{prefix}{option}"))
      };
      let named = of(true, "").chain(of(false, "no ")).collect::<Vec<_>>();
      let named = match named.is_empty() {
         true => "default".to_string(),
         false => named.join(", "),
      };
      parts.push(format!("options {named}"));
   }

   if let Some(route) = target.get("route").filter(|route| route.as_object().is_some()) {
      let once = match route.get("repeat") {
         Some(repeats) if !repeats.is_true() => ", once",
         _ => "",
      };
      parts.push(format!("route of {} step(s){once}", route.entries("steps").len()));
   }

   if let Some(trigger) = target
      .get("trigger")
      .filter(|trigger| !is_object || trigger.as_text() != Some(TRIGGERS[0]))
   {
      parts.push(format!("trigger {}", plain(trigger)));
   }

   parts
}

fn describe_settings(settings: &Json) -> String {
   let settings = settings.as_object().into_iter().flatten();
   let parts = settings.map(|(name, value)| match value {
      Json::Bool(true) => name.replace('_', " "),
      Json::Array(values) => format!("{name} {}", joined(values)),
      value => format!("{name} {}", plain(value)),
   });
   parts.collect::<Vec<_>>().join("; ")
}

/// An object in one line.
pub fn describe(object: &Json) -> String {
   let mut movement = or(object, "movement", STATIC);

   if is_ranged(&movement) {
      let range = object.get("range").cloned().unwrap_or(Json::array([1, 1]));
      movement += &range_text(&range).map_or(String::new(), |range| format!(" {range}"));
   }

   let settings = object
      .get("movement_args")
      .map(describe_settings)
      .unwrap_or_default();

   if !settings.is_empty() {
      movement += &format!(" ({settings})");
   }

   let mut parts = vec![format!(
      "{}, {movement}, facing {}",
      or(object, "sprite", "?"),
      or(object, "facing", "down")
   )];
   parts.extend(motion_parts(object, true));

   if let Some(spotter) = object
      .get("spotter")
      .filter(|spotter| spotter.as_object().is_some())
   {
      let until = match spotter.get("until") {
         Some(until) => format!(" until {}", plain(until)),
         None => String::new(),
      };
      let sight = shown_plainly(spotter.get("sight"));
      parts.push(format!("spotter, sight {sight}{until}"));
   }

   for (field, words) in [("script", "talk: "), ("flag", "hidden while ")] {
      if let Some(value) = object.get(field) {
         parts.push(format!("{words}{}", plain(value)));
      }
   }

   if object.get("self_switches").is_some_and(Json::is_true) {
      parts.push("self switches".to_string());
   }

   match object.entries("pages").len() {
      0 => {}
      count => parts.push(format!("{count} page(s)")),
   }

   if let Some(level) = object.get("elevation").filter(|level| level.is_true()) {
      parts.push(format!("level {}", plain(level)));
   }

   parts.join("; ")
}

/// A page's conditions: "badge_1, coins >= 5, self A".
pub fn describe_when(when: Option<&Json>) -> String {
   let Some(when) = when.filter(|when| when.as_object().is_some()) else {
      return "?".to_string();
   };
   let mut parts: Vec<String> = when.get("flag").map(plain).into_iter().collect();

   if let Some(variable) = when.get("var") {
      let sign = match when.get("equal").is_some_and(Json::is_true) {
         true => "==",
         false => ">=",
      };
      parts.push(format!("{} {sign} {}", plain(variable), or(when, "value", "?")));
   }

   match when.get("self").filter(|letters| letters.is_true()) {
      Some(Json::Array(letters)) => {
         let letters: Vec<String> = letters.iter().map(plain).collect();
         parts.push(format!("self {}", letters.join("+")));
      }
      Some(letter) => parts.push(format!("self {}", plain(letter))),
      None => {}
   }

   match parts.is_empty() {
      true => "nothing".to_string(),
      false => parts.join(", "),
   }
}

/// A page in one line.
pub fn describe_page(page: &Json) -> String {
   let when = format!("when {}: ", describe_when(page.get("when")));

   if page.get("hidden").is_some_and(Json::is_true) {
      return when + "hidden";
   }

   let mut parts: Vec<String> = ["sprite", "movement", "facing", "script"]
      .into_iter()
      .filter_map(|field| Some(format!("{field} {}", plain(page.get(field)?))))
      .collect();

   if let Some(range) = page.get("range") {
      parts.push(format!("range {}", range_text(range).unwrap_or("?".to_string())));
   }

   parts.extend(motion_parts(page, false));
   when
      + &match parts.is_empty() {
         true => "nothing".to_string(),
         false => parts.join(", "),
      }
}

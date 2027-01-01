//! What the fields of objects and pages can be.

use super::{FREQUENCIES, MAX_RANGE, MAX_SIGHT, OPTIONS, SPEEDS};
use crate::compilers::event_compiler::{DIRECTIONS, MAX_ELEVATION};
use crate::compilers::object_compiler::{self, DELAYS, MOVEMENTS, PACES, TRIGGERS};
use crate::compilers::route_compiler::{self, RouteError, RouteNames, words_of};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::python_text;
use crate::refuse;

/// The movement that waits for the world clock.
const SCHEDULE: &str = "schedule";

/// What the references of sprites start with.
const SPRITE_PREFIX: &str = "sprite:";

/// Every setting of the movements, in the order of their names.
const SETTINGS: [&str; 9] = [
   "choices",
   "clockwise",
   "delays",
   "facing",
   "keep_facing",
   "keep_to",
   "legs",
   "pace",
   "watch_runner",
];

/// Settings that are on or off.
const SWITCHES: [&str; 3] = ["watch_runner", "clockwise", "keep_facing"];

/// Counts of directions a turning object chooses from, and of a circuit's legs.
const CHOICE_COUNTS: [usize; 2] = [2, 4];
const LEG_COUNT: usize = 4;

const ROUTE_FIELDS: [&str; 3] = ["steps", "repeat", "skip"];

/// The movements an object can have.
pub fn movements() -> Vec<&'static str> {
   MOVEMENTS
      .into_iter()
      .filter(|movement| *movement != SCHEDULE)
      .collect()
}

/// The settings a movement takes.
pub fn settings_of(movement: &str) -> &'static [&'static str] {
   object_compiler::settings_of(movement).unwrap_or_default()
}

fn check_whole(value: &Json, range: [i64; 2], what: &str) -> Outcome<()> {
   let [lowest, highest] = range;

   match value.as_integer() {
      Some(number) if (lowest..=highest).contains(&number) => Ok(()),
      _ => refuse!("{what} is {lowest}-{highest}"),
   }
}

fn check_word(value: &Json, words: &[&str], what: &str) -> Outcome<()> {
   if value.as_text().is_some_and(|word| words.contains(&word)) {
      Ok(())
   } else {
      refuse!("{what} is one of {}", words.join(", "));
   }
}

fn is_named(value: &Json) -> bool {
   value.as_text().is_some_and(|name| !name.is_empty())
}

/// Checks a field and gives its value as it is stored.
pub(super) fn checked(field: &str, value: &Json) -> Outcome<Json> {
   match field {
      "elevation" => check_whole(value, [0, MAX_ELEVATION], "elevation (0: any level)")?,
      "sprite" => {
         let name = value
            .as_text()
            .and_then(|sprite| sprite.strip_prefix(SPRITE_PREFIX));

         if name.is_none_or(str::is_empty) {
            refuse!("sprite is a sprite asset reference, 'sprite:NAME'");
         }
      }
      "facing" => check_word(value, &DIRECTIONS, field)?,
      "movement" => {
         let hint = match value.as_text() {
            Some(SCHEDULE) => " (schedule needs the world clock, C-05)",
            _ => "",
         };

         if let Err(refused) = check_word(value, &movements(), field) {
            refuse!("{}{hint}", refused.message());
         }
      }
      "movement_args" => check_settings(value)?,
      "range" => {
         let sides = value.as_array().filter(|sides| sides.len() == 2);
         let is_side = |side: &Json| {
            side
               .as_integer()
               .is_some_and(|side| (0..=MAX_RANGE).contains(&side))
         };

         if !sides.is_some_and(|sides| sides.iter().all(is_side)) {
            refuse!("range is [x, y], each 0-{MAX_RANGE}");
         }
      }
      "route" => return checked_route(value),
      "speed" => check_whole(value, SPEEDS, field)?,
      "frequency" => check_whole(value, FREQUENCIES, field)?,
      "options" => check_options(value)?,
      "trigger" => check_word(value, &TRIGGERS, field)?,
      "self_switches" | "hidden" => {
         if value.as_bool().is_none() {
            refuse!("{field} is true or false");
         }
      }
      "sight" => check_whole(value, [0, MAX_SIGHT], "sight (0: not a spotter)")?,
      "script" | "flag" | "until" if !is_named(value) => {
         refuse!("{field} is a name from the scripts manifest");
      }
      // The compile knows the world's kinds.
      "kind" if !is_named(value) => refuse!("kind is one of the world's object kinds (core.map_field)"),
      _ => {}
   }

   Ok(value.clone())
}

fn check_options(value: &Json) -> Outcome<()> {
   let known = OPTIONS.map(|(option, _)| option);
   let Some(options) = value.as_object() else {
      refuse!("options is an object of {}: true / false", known.join(", "));
   };

   for (option, value) in options {
      if !known.contains(&option.as_str()) {
         refuse!("no option {} (options: {})", repr_text(option), known.join(", "));
      }

      if value.as_bool().is_none() {
         refuse!("option {option} is true or false");
      }
   }

   Ok(())
}

/// Checks a movement's settings; which of them it takes is seen to by [`tidy_settings`].
fn check_settings(value: &Json) -> Outcome<()> {
   let Some(settings) = value.as_object() else {
      refuse!("movement_args is an object of a movement's settings");
   };
   let is_ways = |value: &Json, counts: &[usize]| {
      let is_way = |way: &Json| way.as_text().is_some_and(|way| DIRECTIONS.contains(&way));
      let ways = value.as_array();
      ways.is_some_and(|ways| counts.contains(&ways.len()) && ways.iter().all(is_way))
   };

   for (name, value) in settings {
      match name.as_str() {
         unknown if !SETTINGS.contains(&unknown) => refuse!(
            "no movement setting {} (settings: {})",
            repr_text(unknown),
            SETTINGS.join(", ")
         ),
         switch if SWITCHES.contains(&switch) && value.as_bool().is_none() => {
            refuse!("{switch} is true or false");
         }
         "choices" if !is_ways(value, &CHOICE_COUNTS) => {
            refuse!("choices lists 2 or 4 directions ({})", DIRECTIONS.join(", "));
         }
         "legs" if !is_ways(value, &[LEG_COUNT]) => refuse!("legs lists four directions"),
         "facing" => check_word(value, &DIRECTIONS, name)?,
         "delays" => check_word(value, &DELAYS, name)?,
         "pace" => check_word(value, &PACES, name)?,
         "keep_to" if !is_named(value) => refuse!("keep_to names a vehicle class of the world"),
         _ => {}
      }
   }

   Ok(())
}

/// Keeps only the settings a movement takes, and none when nothing is left. A page without a movement keeps the
/// settings its object's movement may take.
pub(super) fn tidy_settings(target: &mut Json, movement: Option<&str>) {
   let settings = target.get_mut("movement_args").and_then(Json::as_object_mut);
   let Some(settings) = settings else {
      return;
   };

   if let Some(movement) = movement {
      let taken = settings_of(movement);
      settings.retain(|name, _| taken.contains(&name.as_str()));
   }

   if settings.is_empty() {
      target.remove("movement_args");
   }
}

/// The steps of a route: a list, or a text with one in each line. Blank lines and lines that start with "#" are left
/// out.
pub fn route_steps(given: &Json) -> Outcome<Vec<String>> {
   let mut steps = Vec::new();
   let mut take = |line: &str| {
      let line = python_text::words(line).join(" ");

      if !line.is_empty() && !line.starts_with('#') {
         steps.push(line);
      }
   };

   match given {
      Json::Array(lines) => {
         for line in lines {
            match line.as_text() {
               Some(line) => take(line),
               None => refuse!("a route step is text, got {}", repr(line)),
            }
         }
      }
      text => {
         let text = crate::json::plain(text);
         python_text::lines(&python_text::plain_line_ends(&text))
            .into_iter()
            .for_each(take);
      }
   }

   Ok(steps)
}

/// Checks a route as the compiler does. The flags it may name are only checked when they are given.
pub fn route_error(steps: &[String], repeats: bool, skips: bool, flags: Option<&[String]>) -> Outcome<()> {
   if steps.is_empty() {
      refuse!("a route needs at least one step");
   }

   let flag = |name: &str| match flags {
      Some(flags) if !flags.iter().any(|flag| flag == name) => {
         refuse!("unknown flag {}", repr_text(name));
      }
      _ => Ok(0),
   };
   let names = RouteNames {
      flag: &flag,
      sprite: &|_| Ok(0),
      step: None,
   };
   let steps: Vec<Json> = steps.iter().map(|step| step.as_str().into()).collect();
   let words = steps.iter().map(words_of).collect::<Outcome<Vec<_>>>()?;

   for (index, words) in words.iter().enumerate() {
      if let Err(RouteError::Rule(problem) | RouteError::Name(problem)) = route_compiler::step(words, &names)
      {
         refuse!("step {} ({}): {problem}", index + 1, words.join(" "));
      }
   }

   match route_compiler::compile(&words, repeats, skips, &names) {
      Ok(_) => Ok(()),
      Err(RouteError::Rule(problem) | RouteError::Name(problem)) => Err(problem),
   }
}

fn checked_route(value: &Json) -> Outcome<Json> {
   let Some(route) = value.as_object() else {
      refuse!("a route is {{\"steps\": [...], \"repeat\": true / false, \"skip\": true / false}}");
   };
   let mut unknown: Vec<&str> = route.keys().map(String::as_str).collect();
   unknown.retain(|field| !ROUTE_FIELDS.contains(field));
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "a route has no field(s) {} (known: {})",
         unknown.join(", "),
         ROUTE_FIELDS.join(", ")
      );
   }

   let steps = value.get("steps").filter(|steps| steps.is_true());
   let steps = steps.map_or(Ok(Vec::new()), route_steps)?;
   let flag = |field: &str, default: bool| value.get(field).map_or(Some(default), Json::as_bool);
   let (Some(repeats), Some(skips)) = (flag("repeat", true), flag("skip", false)) else {
      refuse!("a route's repeat and skip are true or false");
   };
   route_error(&steps, repeats, skips, None)
      .map_err(|problem| StudioError::new(format!("route: {}", problem.message())))?;
   let mut route = Json::object([("steps", Json::array(steps))]);

   if !repeats {
      route.set("repeat", false);
   }

   if skips {
      route.set("skip", true);
   }

   Ok(route)
}

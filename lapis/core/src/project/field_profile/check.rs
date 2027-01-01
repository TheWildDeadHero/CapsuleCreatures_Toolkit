//! What the build refuses in a field profile, in the build's order and words.

use std::collections::HashMap;

use super::sections::{FADE_FLAGS, FADE_STYLES, FULL_FADE, MOST_FRAMES, WARP_CHOICES, WARP_LISTS};
use super::steps::{
   BEHAVIOR_KINDS, CELL_HOOKS, EVENT, FIELD_CELLS, RELEASE_HOOK, SCRIPT_HOOKS, STEP_HOOKS, STEP_ITEMS,
};
use super::{CONDITIONS, END, HOOK, HOOK_IF, HOOK_INTENT, NOT, PART, SCHEMA, STAGES, is_identifier};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The keys of a profile.
const KEYS: [&str; 10] = [
   "schema",
   "frame",
   "parts",
   "fade",
   "warp",
   "step_events",
   "scripts",
   "intent",
   FIELD_CELLS,
   "editor",
];

const LINEAR_KEYS: [&str; 2] = ["style", "frames"];

const STEPPED_KEYS: [&str; 6] = [
   "style",
   "delta",
   "alternate",
   "hold",
   "from_shown",
   "first_at_once",
];

const WARP_KEYS: [&str; 12] = [
   "door_enter",
   "leave",
   "covered_until",
   "load_frames",
   "on_load_frame",
   "arrive_with",
   "arrive",
   "fade_in",
   "exit_door",
   "exit_hook",
   "field_runs",
   "starting",
];

/// The word for the engine's own load.
const ARRIVE_WITH_ENGINE: &str = "engine";

/// The stage that lets go of what a script held, and the condition it needs.
const RELEASE: &str = "release";
const RELEASE_NEEDS: &str = "script_running";

/// What is before the name of the function that is told a warp starts.
const HOOK_WARP: &str = "hook_warp:";

/// The kinds of functions: each name is of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
   Stage,
   Condition,
   /// One of its own kind, by its place in the profile.
   Typed(&'static str),
}

/// What was seen of a profile so far.
#[derive(Default)]
struct Checked {
   hooks: HashMap<String, Kind>,
   parts: Vec<String>,
}

/// What the build would refuse in a profile; nothing when it takes it.
pub fn problem(data: &Json) -> Option<String> {
   check(data, "profile")
      .err()
      .map(|refused| refused.message().to_string())
}

/// The keys of an object that are not known, as a list; nothing when all are.
fn unknown_keys(value: &Json, known: &[&str]) -> Option<String> {
   let keys = value.as_object()?.keys().map(String::as_str);
   let mut unknown: Vec<&str> = keys.filter(|key| !known.contains(key)).collect();
   unknown.sort_unstable();
   (!unknown.is_empty()).then(|| repr(&Json::array(unknown)))
}

fn is_object(value: &Json) -> bool {
   value.as_object().is_some()
}

/// Whether a value is an object with exactly some keys.
fn has_keys(value: &Json, keys: &[&str]) -> bool {
   value
      .as_object()
      .is_some_and(|entries| entries.len() == keys.len() && keys.iter().all(|key| entries.contains_key(*key)))
}

fn check(data: &Json, place: &str) -> Outcome<()> {
   if !is_object(data) {
      refuse!("{place}: an object");
   }

   if let Some(unknown) = unknown_keys(data, &KEYS) {
      refuse!("{place}: unknown keys {unknown}");
   }

   if data.text("schema") != Some(SCHEMA) {
      refuse!("{place}: schema is not {SCHEMA}");
   }

   let Some(frame) = data.get("frame") else {
      refuse!("{place}: no \"frame\"");
   };
   let mut checked = Checked::default();
   let empty = Json::object([]);
   let part_of = |key: &str| data.get(key).unwrap_or(&empty);
   checked.check_parts(part_of("parts"), &format!("{place}: parts"))?;
   checked.check_items(frame, &format!("{place}: frame"), &[], false)?;

   if let Some(fade) = data.get("fade") {
      check_fade(fade, &format!("{place}: fade"))?;
   }

   checked.check_warp(part_of("warp"), &format!("{place}: warp"))?;

   if let Some(steps) = data.get("step_events") {
      checked.check_steps(steps, &format!("{place}: step_events"))?;
   }

   checked.check_scripts(part_of("scripts"), &format!("{place}: scripts"))?;

   checked.check_cells(part_of(FIELD_CELLS), &format!("{place}: {FIELD_CELLS}"))?;

   if let Some(intent) = data.get("intent") {
      checked.check_typed(intent, HOOK_INTENT, "intent", &format!("{place}: intent"))?;
   }

   Ok(())
}

/// The name after a prefix.
fn name_after<'a>(text: &'a str, prefix: &str, place: &str) -> Outcome<&'a str> {
   let name = text.strip_prefix(prefix).unwrap_or(text);

   if !is_identifier(name) {
      refuse!(
         "{place}: hook name {} is not a lower-case identifier",
         repr_text(name)
      );
   }

   Ok(name)
}

impl Checked {
   /// Notes a function that is a stage or a condition.
   fn note(&mut self, name: &str, kind: Kind, place: &str) -> Outcome<()> {
      let seen = *self.hooks.entry(name.to_string()).or_insert(kind);

      if seen == kind {
         return Ok(());
      }

      match seen {
         Kind::Typed(_) => refuse!(
            "{place}: hook {} is already used as another kind of hook",
            repr_text(name)
         ),
         _ => refuse!(
            "{place}: hook {} is used both as a hook and as a condition",
            repr_text(name)
         ),
      }
   }

   /// A function the warp or the scripts name.
   fn check_hook(&mut self, hook: &Json, prefix: &str, place: &str) -> Outcome<()> {
      let Some(text) = hook.as_text().filter(|text| text.starts_with(prefix)) else {
         refuse!("{place}: \"{prefix}NAME\"");
      };
      let kind = if prefix == HOOK_IF {
         Kind::Condition
      } else {
         Kind::Stage
      };
      self.note(name_after(text, prefix, place)?, kind, place)
   }

   /// A function of a kind of its own.
   fn check_typed(&mut self, hook: &Json, prefix: &str, kind: &'static str, place: &str) -> Outcome<()> {
      let Some(text) = hook.as_text().filter(|text| text.starts_with(prefix)) else {
         refuse!("{place}: \"{prefix}NAME\"");
      };
      let name = name_after(text, prefix, place)?;
      let kind = Kind::Typed(kind);

      if *self.hooks.entry(name.to_string()).or_insert(kind) != kind {
         refuse!(
            "{place}: hook {} is already used as another kind of hook",
            repr_text(name)
         );
      }

      Ok(())
   }

   fn check_parts(&mut self, parts: &Json, place: &str) -> Outcome<()> {
      let Some(parts) = parts.as_object() else {
         refuse!("{place}: an object of named lists of items");
      };

      for (name, items) in parts {
         let here = format!("{place}.{name}");

         if !is_identifier(name) {
            refuse!(
               "{here}: part name {} is not a lower-case identifier",
               repr_text(name)
            );
         }

         self.check_items(items, &here, &[], true)?;
         self.parts.push(name.clone());
      }

      Ok(())
   }

   /// Checks a list of items; some conditions hold where it is.
   fn check_items(&mut self, items: &Json, place: &str, holding: &[&str], is_part: bool) -> Outcome<()> {
      let Some(items) = items.as_array() else {
         refuse!("{place}: a list of items");
      };

      for (i, item) in items.iter().enumerate() {
         let here = format!("{place}[{i}]");
         let Some(text) = item.as_text() else {
            if !has_keys(item, &["first"]) {
               refuse!("{here}: a stage, \"hook:NAME\", \"part:NAME\", \"end\" or {{\"first\": [...]}}");
            }

            let branches = item.get("first").unwrap_or(&Json::Null);
            self.check_choice(branches, &format!("{here}.first"), holding, is_part)?;
            continue;
         };

         if text == END {
            if is_part {
               refuse!("{here}: a part does not end the frame");
            }

            if i + 1 != items.len() {
               refuse!("{here}: \"end\" is the last item of its list");
            }
         } else if text.starts_with(HOOK) {
            self.note(name_after(text, HOOK, &here)?, Kind::Stage, &here)?;
         } else if text.starts_with(PART) {
            let name = name_after(text, PART, &here)?;

            if is_part {
               refuse!("{here}: a part runs no part");
            }

            if !self.parts.iter().any(|part| part == name) {
               refuse!("{here}: no part {} in \"parts\"", repr_text(name));
            }
         } else if !STAGES.contains(&text) {
            refuse!("{here}: unknown stage {}", repr_text(text));
         } else if text == RELEASE && !holding.contains(&RELEASE_NEEDS) {
            refuse!("{here}: \"{RELEASE}\" runs only inside a branch when \"{RELEASE_NEEDS}\"");
         }
      }

      Ok(())
   }

   fn check_choice(&mut self, branches: &Json, place: &str, holding: &[&str], is_part: bool) -> Outcome<()> {
      let Some(branches) = branches.as_array().filter(|branches| !branches.is_empty()) else {
         refuse!("{place}: a non-empty list of branches");
      };

      for (i, branch) in branches.iter().enumerate() {
         let here = format!("{place}[{i}]");

         if has_keys(branch, &["else"]) {
            if i + 1 != branches.len() {
               refuse!("{here}: \"else\" is the last branch");
            }

            let items = branch.get("else").unwrap_or(&Json::Null);
            self.check_items(items, &format!("{here}.else"), holding, is_part)?;
         } else if has_keys(branch, &["when", "do"]) {
            let condition = self.check_condition(branch.get("when"), &format!("{here}.when"))?;
            let holding = match condition.strip_prefix(NOT) {
               Some(_) => holding.to_vec(),
               None => [holding, &[condition]].concat(),
            };
            let items = branch.get("do").unwrap_or(&Json::Null);
            self.check_items(items, &format!("{here}.do"), &holding, is_part)?;
         } else {
            refuse!("{here}: {{\"when\": ..., \"do\": [...]}} or, last, {{\"else\": [...]}}");
         }
      }

      Ok(())
   }

   fn check_condition<'a>(&mut self, condition: Option<&'a Json>, place: &str) -> Outcome<&'a str> {
      let Some(text) = condition.and_then(Json::as_text) else {
         refuse!("{place}: a condition is a string");
      };
      let own = text.strip_prefix(NOT).unwrap_or(text);

      if own.starts_with(HOOK_IF) {
         self.note(name_after(own, HOOK_IF, place)?, Kind::Condition, place)?;
      } else if !CONDITIONS.contains(&own) {
         refuse!(
            "{place}: unknown condition {} (one of {}, or {HOOK_IF}NAME)",
            repr_text(own),
            CONDITIONS.join(", ")
         );
      }

      Ok(text)
   }

   fn check_warp(&mut self, warp: &Json, place: &str) -> Outcome<()> {
      if !is_object(warp) {
         refuse!("{place}: an object");
      }

      if let Some(unknown) = unknown_keys(warp, &WARP_KEYS) {
         refuse!("{place}: unknown keys {unknown}");
      }

      for (key, [usual, other]) in WARP_CHOICES {
         let value = warp.get(key);

         if value.is_some_and(|value| {
            !value
               .as_text()
               .is_some_and(|value| value == usual || value == other)
         }) {
            refuse!("{place}.{key}: \"{usual}\" or \"{other}\"");
         }
      }

      for (key, prefix) in WARP_LISTS {
         let Some(hooks) = warp.get(key) else {
            continue;
         };
         let Some(hooks) = hooks.as_array() else {
            refuse!("{place}.{key}: a list");
         };

         for (i, hook) in hooks.iter().enumerate() {
            self.check_hook(hook, prefix, &format!("{place}.{key}[{i}]"))?;
         }
      }

      let frames = check_number(
         warp.get("load_frames"),
         0,
         MOST_FRAMES,
         &format!("{place}.load_frames"),
      )?;

      if let Some(hooks) = warp.get("on_load_frame") {
         let Some(hooks) = hooks.as_object() else {
            refuse!("{place}.on_load_frame: an object of frame numbers");
         };

         for (key, hook) in hooks {
            let here = format!("{place}.on_load_frame[{key}]");
            let is_number = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_digit());
            let frame = key.parse::<i64>().ok().filter(|_| is_number);

            if !frame.is_some_and(|frame| (1..=frames).contains(&frame)) {
               refuse!("{here}: a covered frame, 1 to load_frames ({frames})");
            }

            self.check_hook(hook, HOOK, &here)?;
         }
      }

      let is_engine = |hook: &&Json| hook.as_text() == Some(ARRIVE_WITH_ENGINE);

      if let Some(hook) = warp.get("arrive_with").filter(|hook| !is_engine(hook)) {
         self.check_hook(hook, HOOK, &format!("{place}.arrive_with"))?;
      }

      if let Some(fade_in) = warp.given("fade_in") {
         if !has_keys(fade_in, &["when", "step"]) {
            refuse!("{place}.fade_in: {{\"when\": \"hook_if:NAME\", \"step\": N}}");
         }

         let when = fade_in.get("when").unwrap_or(&Json::Null);
         self.check_hook(when, HOOK_IF, &format!("{place}.fade_in.when"))?;
         check_number(
            fade_in.get("step"),
            1,
            FULL_FADE,
            &format!("{place}.fade_in.step"),
         )?;
      }

      if let Some(hook) = warp.given("exit_hook") {
         self.check_hook(hook, HOOK_IF, &format!("{place}.exit_hook"))?;
      }

      check_flag(warp.get("field_runs"), &format!("{place}.field_runs"))?;

      if let Some(hook) = warp.given("starting") {
         self.check_typed(hook, HOOK_WARP, "warp_start", &format!("{place}.starting"))?;
      }

      Ok(())
   }

   fn check_steps(&mut self, steps: &Json, place: &str) -> Outcome<()> {
      let is_known = is_object(steps) && unknown_keys(steps, &["order", "no_step_on"]).is_none();
      let Some(order) = steps.get("order").filter(|_| is_known) else {
         refuse!("{place}: {{\"order\": [...], \"no_step_on\": [...]}}");
      };
      let Some(order) = order.as_array().filter(|order| !order.is_empty()) else {
         refuse!("{place}.order: a non-empty list");
      };
      let mut names: Vec<&str> = Vec::new();

      for (i, item) in order.iter().enumerate() {
         let here = format!("{place}.order[{i}]");
         let entry = item
            .as_object()
            .filter(|entries| entries.len() == 1)
            .and_then(|entries| entries.first());
         let hooked = entry.and_then(|(key, hook)| {
            let known = STEP_HOOKS.iter().find(|(known, _)| known == key)?;
            Some((known, hook))
         });

         match (item.as_text(), hooked) {
            (Some(item), _) if STEP_ITEMS.contains(&item) => names.push(item),
            (_, Some(((key, prefix), hook))) => {
               names.push(key);
               self.check_typed(hook, prefix, key, &here)?;
            }
            _ => refuse!(
               "{here}: one of {}, or {{\"on_step\" | \"check\" | \"event\": HOOK}}",
               STEP_ITEMS.join(", ")
            ),
         }
      }

      let count = |name: &str| names.iter().filter(|own| **own == name).count();
      let is_single = |name: &&&str| STEP_ITEMS.contains(*name);

      if let Some(name) = names.iter().filter(is_single).find(|name| count(name) > 1) {
         refuse!("{place}.order: {} more than once", repr_text(name));
      }

      if count(EVENT) != 1 {
         refuse!("{place}.order: \"event\" exactly once (the field's event is taken there)");
      }

      let is_kind = |kind: &Json| kind.as_text().is_some_and(|kind| BEHAVIOR_KINDS.contains(&kind));
      let kinds = steps.get("no_step_on");

      if kinds.is_some_and(|kinds| !kinds.as_array().is_some_and(|kinds| kinds.iter().all(is_kind))) {
         refuse!("{place}.no_step_on: a list of {}", BEHAVIOR_KINDS.join(", "));
      }

      Ok(())
   }

   fn check_scripts(&mut self, scripts: &Json, place: &str) -> Outcome<()> {
      const KEYS: [&str; 5] = ["end", RELEASE_HOOK, "spotters_stop", "start", "stop"];

      if !is_object(scripts) || unknown_keys(scripts, &KEYS).is_some() {
         refuse!("{place}: an object of {}", KEYS.join(", "));
      }

      for (key, prefix) in SCRIPT_HOOKS {
         let here = format!("{place}.{key}");

         match scripts.get(key) {
            None => {}
            Some(hook) if prefix == HOOK_IF || key == RELEASE_HOOK => self.check_hook(hook, prefix, &here)?,
            Some(hook) => self.check_typed(hook, prefix, key, &here)?,
         }
      }

      check_flag(scripts.get("spotters_stop"), &format!("{place}.spotters_stop")).map(drop)
   }

   fn check_cells(&mut self, cells: &Json, place: &str) -> Outcome<()> {
      let keys = CELL_HOOKS.map(|(key, _)| key);

      if !is_object(cells) || unknown_keys(cells, &keys).is_some() {
         refuse!("{place}: an object of {}", keys.join(", "));
      }

      for (key, prefix) in CELL_HOOKS {
         if let Some(hook) = cells.get(key) {
            self.check_typed(hook, prefix, key, &format!("{place}.{key}"))?;
         }
      }

      Ok(())
   }
}

/// A whole number in a range; without one it is 0.
fn check_number(value: Option<&Json>, lowest: i64, highest: i64, place: &str) -> Outcome<i64> {
   match value {
      None => Ok(0),
      Some(Json::Integer(number)) if (lowest..=highest).contains(number) => Ok(*number),
      Some(_) => refuse!("{place}: a whole number from {lowest} to {highest}"),
   }
}

fn check_flag(value: Option<&Json>, place: &str) -> Outcome<()> {
   if value.is_some_and(|value| value.as_bool().is_none()) {
      refuse!("{place}: true or false");
   }

   Ok(())
}

fn check_fade(fade: &Json, place: &str) -> Outcome<()> {
   let Some(style) = fade.text("style").filter(|style| FADE_STYLES.contains(style)) else {
      refuse!(
         "{place}: an object whose style is one of {}",
         FADE_STYLES.join(", ")
      );
   };
   let is_linear = style == FADE_STYLES[0];
   let known = if is_linear {
      &LINEAR_KEYS[..]
   } else {
      &STEPPED_KEYS
   };

   if let Some(unknown) = unknown_keys(fade, known) {
      refuse!("{place}: unknown keys {unknown} for a {style} fade");
   }

   if is_linear {
      return check_number(fade.get("frames"), 0, MOST_FRAMES, &format!("{place}.frames")).map(drop);
   }

   if !fade.has("delta") {
      refuse!("{place}: a stepped fade needs \"delta\"");
   }

   check_number(fade.get("delta"), 1, FULL_FADE, &format!("{place}.delta"))?;
   check_number(fade.get("hold"), 0, MOST_FRAMES, &format!("{place}.hold"))?;
   FADE_FLAGS
      .iter()
      .try_for_each(|key| check_flag(fade.get(key), &format!("{place}.{key}")))
}

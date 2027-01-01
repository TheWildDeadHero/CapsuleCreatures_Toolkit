//! What happens after a finished step, in order, and what field scripts tell the game.

use super::{HOOK, HOOK_IF, function_name, hook_name, optional_hook, set_or_remove};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

const STEP_EVENTS: &str = "step_events";

const ORDER: &str = "order";

const NO_STEP_ON: &str = "no_step_on";

const SCRIPTS: &str = "scripts";

const SPOTTERS_STOP: &str = "spotters_stop";

/// What can be checked after a step.
pub const STEP_ITEMS: [&str; 6] = ["spotter", "on_frame", EVENT, "expiry", "trigger", "frame_trigger"];

/// What a function of the game's checks after a step, with what is before its name.
pub const STEP_HOOKS: [(&str, &str); 3] = [
   ("on_step", "hook_script:"),
   ("check", HOOK),
   (EVENT, "hook_event:"),
];

/// The field's own event, which is taken exactly once.
pub const EVENT: &str = "event";

/// The order without one in the profile.
pub(super) const DEFAULT_ORDER: [&str; 3] = [EVENT, "expiry", "trigger"];

/// The kinds of behaviors a step can count as none on.
pub const BEHAVIOR_KINDS: [&str; 4] = ["slide", "ledge", "push", "counter"];

/// The functions field scripts call: the key, and what is before the name.
pub const SCRIPT_HOOKS: [(&str, &str); 4] = [
   ("start", "hook_start:"),
   ("end", HOOK),
   ("stop", HOOK_IF),
   (RELEASE_HOOK, HOOK),
];

/// The function called as a script lets go of the field.
pub(super) const RELEASE_HOOK: &str = "release";

/// The key of what the map edits of scripts call.
pub(super) const FIELD_CELLS: &str = "field_cells";

/// The functions that translate the game's own metatiles and movement types in scripts: the key, and what is before
/// the name.
pub const CELL_HOOKS: [(&str, &str); 2] = [("metatile", "hook_metatile:"), ("movement", "hook_movement:")];

/// Something checked after a step, with the game's function for it.
pub type StepItem = (String, Option<String>);

/// What is checked after a step, in order.
pub fn step_order(data: &Json) -> Vec<StepItem> {
   let Some(steps) = data.get(STEP_EVENTS).filter(|steps| steps.as_object().is_some()) else {
      return DEFAULT_ORDER.map(|item| (item.to_string(), None)).to_vec();
   };
   let item = |item: &Json| match item {
      Json::Text(item) => Some((item.clone(), None)),
      Json::Object(entries) if entries.len() == 1 => {
         let (item, hook) = entries.first()?;
         Some((item.clone(), Some(hook_name(Some(hook)))))
      }
      _ => None,
   };
   steps.entries(ORDER).iter().filter_map(item).collect()
}

/// The kinds of behaviors a step counts as none on.
pub fn no_step_on(data: &Json) -> Vec<String> {
   let kinds = data.get(STEP_EVENTS).map(|steps| steps.entries(NO_STEP_ON));
   let kinds = kinds.unwrap_or_default().iter().filter_map(Json::as_text);
   kinds.map(str::to_string).collect()
}

fn write_steps(data: &mut Json, order: &[StepItem], kinds: &[String]) -> Outcome<()> {
   let mut written = Vec::new();

   for (item, hook) in order {
      let prefix = STEP_HOOKS.iter().find(|(known, _)| known == item);

      match (hook, prefix) {
         (None, _) if STEP_ITEMS.contains(&item.as_str()) => written.push(item.as_str().into()),
         (Some(hook), Some((_, prefix))) => {
            let hook = format!("{prefix}{}", function_name(hook)?);
            written.push(Json::object([(item.as_str(), hook.into())]));
         }
         _ => refuse!(
            "{}: one of {}, or {} with a hook",
            repr_text(item),
            STEP_ITEMS.join(", "),
            STEP_HOOKS.map(|(item, _)| item).join(", ")
         ),
      }
   }

   if kinds.iter().any(|kind| !BEHAVIOR_KINDS.contains(&kind.as_str())) {
      refuse!("no_step_on: one of {}", BEHAVIOR_KINDS.join(", "));
   }

   let kinds: Vec<&str> = BEHAVIOR_KINDS
      .into_iter()
      .filter(|kind| kinds.iter().any(|own| own == kind))
      .collect();
   let is_default = kinds.is_empty() && Json::Array(written.clone()) == Json::array(DEFAULT_ORDER);
   let mut steps = Json::object([(ORDER, Json::Array(written))]);

   if !kinds.is_empty() {
      steps.set(NO_STEP_ON, Json::array(kinds));
   }

   set_or_remove(data, STEP_EVENTS, (!is_default).then_some(steps));
   Ok(())
}

/// Adds a check at the end. The field's event is there once: another one takes its place. Gives where it is.
pub fn add_step_item(data: &mut Json, item: &str, hook: Option<&str>) -> Outcome<usize> {
   let mut order = step_order(data);
   let kinds = no_step_on(data);
   let known = order.iter().position(|(own, _)| own == item);
   let new = (item.to_string(), hook.map(str::to_string));
   let place = match known {
      Some(place) if item == EVENT => {
         order[place] = new;
         place
      }
      Some(_) if hook.is_none() => refuse!("{} is already in the step events", repr_text(item)),
      _ => {
         order.push(new);
         order.len() - 1
      }
   };
   write_steps(data, &order, &kinds)?;
   Ok(place)
}

/// Takes out a check, but not the field's event.
pub fn remove_step_item(data: &mut Json, place: usize) -> Outcome<()> {
   let mut order = step_order(data);
   let kinds = no_step_on(data);

   match order.get(place) {
      None => refuse!("no step item {}", place + 1),
      Some((item, _)) if item == EVENT => {
         refuse!("the field's event is taken exactly once: move it, or give it a hook")
      }
      Some(_) => order.remove(place),
   };

   write_steps(data, &order, &kinds)
}

/// Moves a check one place. Gives where it is then.
pub fn move_step_item(data: &mut Json, place: usize, down: bool) -> Outcome<usize> {
   let mut order = step_order(data);
   let kinds = no_step_on(data);
   let other = if down {
      Some(place + 1)
   } else {
      place.checked_sub(1)
   };
   let Some(other) = other.filter(|other| place.max(*other) < order.len()) else {
      return Ok(place);
   };
   order.swap(place, other);
   write_steps(data, &order, &kinds)?;
   Ok(other)
}

/// Sets the kinds of behaviors a step counts as none on.
pub fn set_no_step_on(data: &mut Json, kinds: &[String]) -> Outcome<()> {
   write_steps(data, &step_order(data), kinds)
}

/// The function of one of [`SCRIPT_HOOKS`].
pub fn script_hook(data: &Json, key: &str) -> Option<String> {
   let hook = data.get(SCRIPTS)?.get(key)?;
   Some(hook_name(Some(hook)))
}

/// Changes what scripts tell the game; an empty object is taken out.
fn edit_scripts(data: &mut Json, key: &str, value: Option<Json>) {
   set_or_remove(data.object_or_new(SCRIPTS), key, value);
   super::drop_empty(data, SCRIPTS);
}

/// Sets the function of one of [`SCRIPT_HOOKS`], or takes it out.
pub fn set_script_hook(data: &mut Json, key: &str, name: Option<&str>) -> Outcome<()> {
   let Some((_, prefix)) = SCRIPT_HOOKS.iter().find(|(known, _)| *known == key) else {
      refuse!("the scripts have no hook {} in the engine in use", repr_text(key));
   };
   edit_scripts(data, key, optional_hook(prefix, name)?);
   Ok(())
}

/// The function of one of [`CELL_HOOKS`].
pub fn cell_hook(data: &Json, key: &str) -> Option<String> {
   let hook = data.get(FIELD_CELLS)?.get(key)?;
   hook.as_text().map(|_| hook_name(Some(hook)))
}

/// Sets the function of one of [`CELL_HOOKS`], or takes it out: then the engine's own numbers count.
pub fn set_cell_hook(data: &mut Json, key: &str, name: Option<&str>) -> Outcome<()> {
   let Some((_, prefix)) = CELL_HOOKS.iter().find(|(known, _)| *known == key) else {
      refuse!("the map edits have no hook {}", repr_text(key));
   };
   let hook = optional_hook(prefix, name)?;
   set_or_remove(data.object_or_new(FIELD_CELLS), key, hook);
   super::drop_empty(data, FIELD_CELLS);
   Ok(())
}

/// Whether the group of a spotter whose script ended stops looking.
pub fn spotters_stop(data: &Json) -> bool {
   let scripts = data.get(SCRIPTS);
   scripts
      .and_then(|scripts| scripts.get(SPOTTERS_STOP))
      .is_some_and(Json::is_true)
}

/// Sets whether the group of a spotter whose script ended stops looking.
pub fn set_spotters_stop(data: &mut Json, stops: bool) -> Outcome<()> {
   edit_scripts(data, SPOTTERS_STOP, stops.then(|| true.into()));
   Ok(())
}

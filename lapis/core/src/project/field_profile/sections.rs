//! The style of the fades, and the phases of a warp.

use super::{HOOK, HOOK_IF, drop_empty, function_name, hook_name, optional_hook, set_or_remove};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

const FADE: &str = "fade";

const WARP: &str = "warp";

const STYLE: &str = "style";

/// The styles a fade can have.
pub const FADE_STYLES: [&str; 2] = ["linear", "stepped"];

/// The full strength of a fade.
pub const FULL_FADE: i64 = 16;

/// The highest count of frames, and hold.
pub const MOST_FRAMES: i64 = 255;

/// The step a stepped fade starts with.
const NEW_STEP: i64 = 2;

/// The number a stepped fade cannot be without.
const DELTA: &str = "delta";

/// A fade's numbers, with the style each belongs to.
pub const FADE_NUMBERS: [(&str, &str); 3] = [("frames", "linear"), (DELTA, "stepped"), ("hold", "stepped")];

/// A stepped fade's switches.
pub const FADE_FLAGS: [&str; 3] = ["alternate", "from_shown", "first_at_once"];

/// A choice of the warp: its key, the usual value and the other one.
pub const WARP_CHOICES: [(&str, [&str; 2]); 2] = [
   ("door_enter", ["toward", "walk_up"]),
   ("exit_door", ["door_data", "walk_down"]),
];

/// The warp's lists of functions: the key, and what is before each name.
pub const WARP_LISTS: [(&str, &str); 3] = [("leave", HOOK), ("covered_until", HOOK_IF), ("arrive", HOOK)];

/// The warp's single functions: the key, and what is before the name.
pub const WARP_HOOKS: [(&str, &str); 3] = [
   ("arrive_with", HOOK),
   ("exit_hook", HOOK_IF),
   (WARP_STARTING, "hook_warp:"),
];

/// The function that is told each warp a script or a warp slot starts.
pub const WARP_STARTING: &str = "starting";

const LOAD_FRAMES: &str = "load_frames";

const ON_LOAD_FRAME: &str = "on_load_frame";

const FIELD_RUNS: &str = "field_runs";

const FADE_IN: &str = "fade_in";

// -- the fade ---------------------------------------------------------------------------------------------------------

/// The profile's fade; without one the engine's own runs.
pub fn fade(data: &Json) -> Option<&Json> {
   data.get(FADE).filter(|fade| fade.as_object().is_some())
}

/// The fade's style.
pub fn fade_style(data: &Json) -> Option<&str> {
   fade(data)?.text(STYLE)
}

/// Sets the fade's style, its numbers at their usual values; or takes the fade out.
pub fn set_fade_style(data: &mut Json, style: Option<&str>) -> Outcome<()> {
   let Some(style) = style else {
      data.remove(FADE);
      return Ok(());
   };

   if !FADE_STYLES.contains(&style) {
      refuse!("a fade's style is one of {}", FADE_STYLES.join(", "));
   }

   if fade_style(data) != Some(style) {
      let mut fade = Json::object([(STYLE, style.into())]);

      if style != FADE_STYLES[0] {
         fade.set(DELTA, NEW_STEP);
      }

      data.set(FADE, fade);
   }

   Ok(())
}

/// Sets one of the fade's numbers or switches; a usual value (0, false) is left out.
pub fn set_fade_value(data: &mut Json, key: &str, value: Json) -> Outcome<()> {
   let Some(fade) = data.get_mut(FADE).filter(|fade| fade.as_object().is_some()) else {
      refuse!("choose the fade's style first");
   };
   let style = fade.get(STYLE).map_or_else(|| "None".to_string(), plain);
   let number = FADE_NUMBERS.iter().find(|(own, _)| *own == key);
   let wanted = match number {
      Some((_, style)) => Some(*style),
      None => FADE_FLAGS.contains(&key).then_some(FADE_STYLES[1]),
   };

   if wanted != Some(style.as_str()) {
      refuse!("a {style} fade has no {}", repr_text(key));
   }

   let is_kept = key == DELTA || value.is_true();
   set_or_remove(fade, key, is_kept.then_some(value));
   Ok(())
}

// -- the warp ---------------------------------------------------------------------------------------------------------

/// The profile's warp; without one the engine's own runs.
fn warp(data: &Json) -> Option<&Json> {
   data.get(WARP)
}

/// Changes the warp, which is made for it; an empty one is taken out.
fn edit_warp(data: &mut Json, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<()> {
   change(data.object_or_new(WARP))?;
   drop_empty(data, WARP);
   Ok(())
}

/// The value of one of [`WARP_CHOICES`].
pub fn warp_choice<'a>(data: &'a Json, key: &str) -> &'a str {
   let own = warp(data).and_then(|warp| warp.text(key));
   let choice = WARP_CHOICES.iter().find(|(known, _)| *known == key);
   let values = choice.map(|(_, values)| values).unwrap_or(&[""; 2]);
   own.filter(|own| values.contains(own)).unwrap_or(values[0])
}

/// Sets one of [`WARP_CHOICES`]; its usual value is left out.
pub fn set_warp_choice(data: &mut Json, key: &str, value: &str) -> Outcome<()> {
   let choice = WARP_CHOICES.iter().find(|(known, _)| *known == key);
   let values = choice.map(|(_, values)| &values[..]).unwrap_or_default();

   if !values.contains(&value) {
      refuse!("{} is one of {}", repr_text(key), values.join(", "));
   }

   edit_warp(data, |warp| {
      set_or_remove(warp, key, (value != values[0]).then(|| value.into()));
      Ok(())
   })
}

/// The names in one of [`WARP_LISTS`].
pub fn warp_list(data: &Json, key: &str) -> Vec<String> {
   let hooks = warp(data).map(|warp| warp.entries(key)).unwrap_or_default();
   hooks.iter().map(|hook| hook_name(Some(hook))).collect()
}

/// Sets the names in one of [`WARP_LISTS`].
pub fn set_warp_list(data: &mut Json, key: &str, names: &[&str]) -> Outcome<()> {
   let Some((_, prefix)) = WARP_LISTS.iter().find(|(known, _)| *known == key) else {
      refuse!("the warp has no hook list {}", repr_text(key));
   };
   let hooks = names
      .iter()
      .map(|name| Ok(format!("{prefix}{}", function_name(name)?)))
      .collect::<Outcome<Vec<_>>>()?;
   edit_warp(data, |warp| {
      set_or_remove(warp, key, (!hooks.is_empty()).then(|| Json::array(hooks)));
      Ok(())
   })
}

/// The name of one of [`WARP_HOOKS`].
pub fn warp_hook(data: &Json, key: &str) -> Option<String> {
   let hook = warp(data)?.get(key)?;
   Some(hook_name(Some(hook)))
}

/// Sets one of [`WARP_HOOKS`], or takes it out.
pub fn set_warp_hook(data: &mut Json, key: &str, name: Option<&str>) -> Outcome<()> {
   let Some((_, prefix)) = WARP_HOOKS.iter().find(|(known, _)| *known == key) else {
      refuse!("the warp has no hook {}", repr_text(key));
   };
   let hook = optional_hook(prefix, name)?;
   edit_warp(data, |warp| {
      set_or_remove(warp, key, hook);
      Ok(())
   })
}

/// Frames the screen stays covered before the destination loads.
pub fn load_frames(data: &Json) -> i64 {
   let frames = warp(data).and_then(|warp| warp.integer(LOAD_FRAMES));
   frames.filter(|frames| *frames >= 0).unwrap_or(0)
}

/// Sets the frames the screen stays covered; none of the ones taken away may have a function.
pub fn set_load_frames(data: &mut Json, frames: i64) -> Outcome<()> {
   if !(0..=MOST_FRAMES).contains(&frames) {
      refuse!("load frames: 0 to {MOST_FRAMES}");
   }

   edit_warp(data, |warp| {
      let hooks = warp.get(ON_LOAD_FRAME).and_then(Json::as_object);
      let numbers = hooks
         .into_iter()
         .flatten()
         .filter_map(|(key, _)| key.parse::<i64>().ok());

      if let Some(last) = numbers.max().filter(|last| *last > frames) {
         refuse!("covered frame {last} has a hook: clear it first");
      }

      set_or_remove(warp, LOAD_FRAMES, (frames != 0).then(|| frames.into()));
      Ok(())
   })
}

/// The function that runs on a covered frame, counted from 1.
pub fn load_frame_hook(data: &Json, frame: i64) -> Option<String> {
   let hook = warp(data)?.get(ON_LOAD_FRAME)?.get(&frame.to_string())?;
   Some(hook_name(Some(hook)))
}

/// Sets the function that runs on a covered frame, or takes it out.
pub fn set_load_frame_hook(data: &mut Json, frame: i64, name: Option<&str>) -> Outcome<()> {
   edit_warp(data, |warp| {
      let frames = warp.integer(LOAD_FRAMES).unwrap_or(0);

      if !(1..=frames).contains(&frame) {
         refuse!("a covered frame is 1 to the load frames ({frames})");
      }

      let hook = optional_hook(HOOK, name)?;
      let hooks = warp.object_or_new(ON_LOAD_FRAME);
      set_or_remove(hooks, &frame.to_string(), hook);

      if let Some(hooks) = hooks.as_object_mut() {
         hooks.sort_by_key(|frame, _| frame.parse::<i64>().unwrap_or(i64::MAX));
      }

      drop_empty(warp, ON_LOAD_FRAME);
      Ok(())
   })
}

/// Whether the field runs in every phase of a warp, not only at its doors.
pub fn field_runs(data: &Json) -> bool {
   warp(data).and_then(|warp| warp.get(FIELD_RUNS)) == Some(&Json::Bool(true))
}

/// Sets whether the field runs in every phase of a warp.
pub fn set_field_runs(data: &mut Json, runs: bool) -> Outcome<()> {
   edit_warp(data, |warp| {
      set_or_remove(warp, FIELD_RUNS, runs.then(|| true.into()));
      Ok(())
   })
}

/// The slow fade-in: the condition it runs under, and its step a frame.
pub fn fade_in(data: &Json) -> Option<(String, i64)> {
   let fade_in = warp(data)?.get(FADE_IN)?;
   fade_in.as_object()?;
   Some((
      hook_name(fade_in.get("when")),
      fade_in.integer("step").unwrap_or(1),
   ))
}

/// Sets the slow fade-in, or takes it out.
pub fn set_fade_in(data: &mut Json, name: Option<&str>, step: i64) -> Outcome<()> {
   let fade_in = match name.filter(|name| !name.is_empty()) {
      None => None,
      Some(_) if !(1..=FULL_FADE).contains(&step) => {
         refuse!("the slow fade-in's step: 1 to {FULL_FADE}")
      }
      Some(name) => Some(Json::object([
         ("when", format!("{HOOK_IF}{}", function_name(name)?).into()),
         ("step", step.into()),
      ])),
   };
   edit_warp(data, |warp| {
      set_or_remove(warp, FADE_IN, fade_in);
      Ok(())
   })
}

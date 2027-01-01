//! The Fade page of the Field frame tab: how the screen goes dark and comes back.

use super::field_profile::Profile;
use crate::json::Json;
use crate::project::field_profile::{
   FADE_FLAGS, FADE_NUMBERS, FADE_STYLES, FULL_FADE, MOST_FRAMES, fade, fade_style, set_fade_style,
   set_fade_value,
};
use crate::studio::form::{Element, Input, Kind};

const NOTE: &str = "The style the warps' fade and white transitions use, and the script fade op. A `fade` stage in \
                    the frame steps it; without one the warp steps it. Which warps fade white is the world's: its \
                    fade rules (the World page's Field tab).";

const STYLE: &str = "fade.style";

/// What the ids of the numbers and switches start with; the key follows.
const VALUE: &str = "fade.value:";

/// The number of a linear fade's frames.
const FRAMES: &str = "frames";

/// The choice of the engine's own fade.
const ENGINE_FADE: &str = "the runner's own (linear)";

/// The numbers' names and lowest and highest values, as [`FADE_NUMBERS`] lists them.
const NUMBERS: [(&str, i64, i64); FADE_NUMBERS.len()] = [
   ("Frames (linear)", 0, MOST_FRAMES),
   ("Step (stepped, of 16 levels)", 1, FULL_FADE),
   ("Hold the last step (calls)", 0, MOST_FRAMES),
];

/// What the switches do, as [`FADE_FLAGS`] lists them.
const FLAGS: [&str; FADE_FLAGS.len()] = [
   "Alternate: the background and sprite palettes take turns, two calls a step",
   "From the shown: a fade-out starts from the coefficient on screen (under a tint)",
   "First at once: the first call steps without waiting the delay",
];

/// The page.
pub fn form(profile: &Profile) -> Element {
   let is_own = profile.is_own();
   let fade = profile.read(|data| fade(data).cloned()).flatten();
   let style = fade.as_ref().and_then(|fade| fade.text("style"));
   let styles = FADE_STYLES.map(|style| (style, style));
   let mut elements = vec![
      Element::choice(
         STYLE,
         "Style",
         style.unwrap_or_default(),
         [("", ENGINE_FADE)].into_iter().chain(styles),
      )
      .when(is_own),
   ];

   for ((key, needs), (label, lowest, highest)) in FADE_NUMBERS.into_iter().zip(NUMBERS) {
      let value = fade.as_ref().and_then(|fade| fade.integer(key)).unwrap_or(lowest);
      let number = Element::number(format!("{VALUE}{key}"), label, value, lowest, highest);
      let number = if key == FRAMES {
         number.lowest_as("the engine's")
      } else {
         number
      };
      elements.push(number.when(is_own && style == Some(needs)));
   }

   for (key, label) in FADE_FLAGS.into_iter().zip(FLAGS) {
      let is_on = fade
         .as_ref()
         .and_then(|fade| fade.get(key))
         .is_some_and(Json::is_true);
      let is_usable = is_own && style == Some(FADE_STYLES[1]);
      elements.push(Element::check(format!("{VALUE}{key}"), label, is_on).when(is_usable));
   }

   elements.push(Element::note("fade.note", NOTE));
   Element::group(Kind::Scroll, "fade", elements)
}

/// Takes what the user did. Tells whether it was for this page.
pub fn input(profile: &mut Profile, id: &str, input: &Input) -> bool {
   if id == STYLE {
      let style = input.text().filter(|style| !style.is_empty());
      let is_same = profile.read(|data| fade_style(data) == style) == Some(true);

      if !is_same {
         profile.edit("Fade style", |data| set_fade_style(data, style));
      }

      return true;
   }

   let Some(key) = id.strip_prefix(VALUE) else {
      return false;
   };
   let value = if FADE_FLAGS.contains(&key) {
      Some(Json::Bool(input.flag()))
   } else {
      input.number().map(Json::from)
   };
   let is_same = |value: &Json| {
      let shown = profile.read(|data| fade(data)?.get(key).cloned()).flatten();
      shown.map_or(!value.is_true(), |shown| shown == *value)
   };

   if let Some(value) = value.filter(|value| !is_same(value)) {
      profile.edit(&format!("Fade {key}"), |data| set_fade_value(data, key, value));
   }

   true
}

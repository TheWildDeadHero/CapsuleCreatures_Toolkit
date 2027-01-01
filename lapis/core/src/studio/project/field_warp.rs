//! The Warp page of the Field frame tab: what happens from leaving a map to standing in the next one.

use super::field_profile::{Profile, typed};
use crate::json::Json;
use crate::project::field_profile::{
   FULL_FADE, MOST_FRAMES, WARP_CHOICES, WARP_STARTING, fade_in, field_runs, load_frame_hook, load_frames,
   set_fade_in, set_field_runs, set_load_frame_hook, set_load_frames, set_warp_choice, set_warp_hook,
   set_warp_list, warp_choice, warp_hook, warp_list,
};
use crate::studio::form::{CellForm, Element, Input, Kind, Row};

const NOTE: &str = "Hooks are functions of the game's (a link error if it does not define them); a condition answers \
                    true or false. Empty fields keep the runner's own warp.";

/// What the ids of the choices, lists and functions start with; the key follows.
const CHOICE: &str = "warp.choice:";
const LIST: &str = "warp.list:";
const HOOK: &str = "warp.hook:";

const FRAMES: &str = "warp.load_frames";

const FRAME_HOOKS: &str = "warp.frame_hooks";

const FADE_WHEN: &str = "warp.fade_when";

const FADE_STEP: &str = "warp.fade_step";

const RUNS: &str = "warp.field_runs";

/// What the choices are called, and what their values do, as [`WARP_CHOICES`] lists them.
const CHOICES: [(&str, [&str; 2]); WARP_CHOICES.len()] = [
   ("Enters a door", ["toward the door's cell", "walks up into it"]),
   (
      "Leaves a door",
      ["the door's exit direction", "walks down out of it"],
   ),
];

/// Between names in a list.
const SEPARATOR: &str = ", ";

fn list_line(profile: &Profile, key: &str, label: &str) -> Element {
   let names = profile.read(|data| warp_list(data, key)).unwrap_or_default();
   Element::line(format!("{LIST}{key}"), label, names.join(SEPARATOR))
      .with_hint("none (names, separated by commas)")
      .when(profile.is_own())
}

fn hook_line(profile: &Profile, key: &str, label: &str, without: &str) -> Element {
   let name = profile.read(|data| warp_hook(data, key)).flatten();
   Element::line(format!("{HOOK}{key}"), label, name.unwrap_or_default())
      .with_hint(format!("none: {without}"))
      .when(profile.is_own())
}

/// The page.
pub fn form(profile: &Profile) -> Element {
   let is_own = profile.is_own();
   let mut elements = Vec::new();

   for ((key, values), (label, texts)) in WARP_CHOICES.into_iter().zip(CHOICES) {
      let chosen = profile.read(|data| warp_choice(data, key).to_string());
      let options = values.into_iter().zip(texts);
      elements.push(
         Element::choice(
            format!("{CHOICE}{key}"),
            label,
            chosen.unwrap_or_default(),
            options.map(|(value, text)| (value, format!("{value}: {text}"))),
         )
         .when(is_own),
      );
   }

   let frames = profile.read(load_frames).unwrap_or(0);
   let rows = (1..=frames.min(MOST_FRAMES)).map(|frame| {
      let name = profile.read(|data| load_frame_hook(data, frame)).flatten();
      Row::new(frame.to_string(), [frame.to_string(), name.unwrap_or_default()])
   });
   let hook_column = if is_own { CellForm::Edit } else { CellForm::Text };
   let slow = profile.read(fade_in).flatten();
   let (when, step) = slow.unwrap_or((String::new(), 1));
   elements.extend([
      list_line(profile, "leave", "As it covers (hooks)"),
      list_line(profile, "covered_until", "Covered until (conditions)"),
      Element::number(FRAMES, "Covered frames", frames, 0, MOST_FRAMES)
         .lowest_as("0 (it loads the frame it is covered)")
         .when(is_own),
      Element::text("warp.frame_hooks_title", "On a covered frame"),
      Element::table(
         FRAME_HOOKS,
         "",
         [
            ("Covered frame", CellForm::Text),
            ("Hook (empty: none)", hook_column),
         ],
         rows.collect(),
      ),
      hook_line(
         profile,
         "arrive_with",
         "Loads with (hook)",
         "the runner loads the destination",
      ),
      list_line(profile, "arrive", "Once it shows (hooks)"),
      Element::group(
         Kind::Row,
         "warp.slow",
         vec![
            Element::line(FADE_WHEN, "Slow fade-in while (condition)", when)
               .with_hint("none: the fade-in's own speed")
               .growing()
               .when(is_own),
            Element::number(FADE_STEP, "step", step, 1, FULL_FADE).when(is_own),
         ],
      ),
      hook_line(
         profile,
         "exit_hook",
         "Game's exit (condition)",
         "the runner's fade-in",
      ),
      Element::check(
         RUNS,
         "The field runs (idle) in every phase, not only at the doors",
         profile.read(field_runs) == Some(true),
      )
      .when(is_own),
      hook_line(
         profile,
         WARP_STARTING,
         "A script's or a slot's warp starts (hook)",
         "the runner's own warp",
      ),
      Element::note("warp.note", NOTE),
   ]);
   Element::group(Kind::Scroll, "warp", elements)
}

fn change_list(profile: &mut Profile, key: &str, text: &str) {
   let names: Vec<&str> = text.split(',').filter_map(typed).collect();

   if profile.read(|data| warp_list(data, key) == names) != Some(true) {
      profile.edit(&format!("Warp {key}"), |data| set_warp_list(data, key, &names));
   }
}

fn change_hook(profile: &mut Profile, key: &str, text: &str) {
   let name = typed(text);

   if profile.read(|data| warp_hook(data, key).as_deref() == name) != Some(true) {
      let label = if key == WARP_STARTING {
         "Warp starting hook".to_string()
      } else {
         format!("Warp {key}")
      };
      profile.edit(&label, |data| set_warp_hook(data, key, name));
   }
}

fn change_frame_hook(profile: &mut Profile, frame: i64, text: &str) {
   let name = typed(text);

   if profile.read(|data| load_frame_hook(data, frame).as_deref() == name) != Some(true) {
      profile.edit("Covered frame hook", |data| {
         set_load_frame_hook(data, frame, name)
      });
   }
}

/// Sets the slow fade-in from its condition or its step.
fn change_fade_in(profile: &mut Profile, when: Option<&str>, step: Option<i64>) {
   let was = profile.read(fade_in).flatten();
   let (old_when, old_step) = was.clone().unwrap_or((String::new(), 1));
   let name = typed(when.unwrap_or(&old_when)).map(str::to_string);
   let step = step.unwrap_or(old_step);

   if was != name.clone().map(|name| (name, step)) {
      profile.edit("Slow fade-in", |data| set_fade_in(data, name.as_deref(), step));
   }
}

/// Takes what the user did. Tells whether it was for this page.
pub fn input(profile: &mut Profile, id: &str, input: &Input) -> bool {
   let text = input.text().unwrap_or_default();

   if let Some(key) = id.strip_prefix(CHOICE) {
      if profile.read(|data: &Json| warp_choice(data, key) == text) != Some(true) {
         profile.edit(&format!("Warp {key}"), |data| set_warp_choice(data, key, text));
      }
   } else if let Some(key) = id.strip_prefix(LIST) {
      change_list(profile, key, text);
   } else if let Some(key) = id.strip_prefix(HOOK) {
      change_hook(profile, key, text);
   } else {
      match (id, input) {
         (FRAMES, _) => {
            let changed = input
               .number()
               .filter(|frames| profile.read(load_frames) != Some(*frames));

            if let Some(frames) = changed {
               profile.edit("Covered frames", |data| set_load_frames(data, frames));
            }
         }
         (FRAME_HOOKS, Input::EditCell(frame, _, name)) => {
            let frame = frame.parse().unwrap_or(0);
            change_frame_hook(profile, frame, name);
         }
         (FRAME_HOOKS, _) => {}
         (FADE_WHEN, _) => change_fade_in(profile, Some(text), None),
         (FADE_STEP, _) => change_fade_in(profile, None, input.number()),
         (RUNS, _) => {
            profile.edit("Warp field_runs", |data| set_field_runs(data, input.flag()));
         }
         _ => return false,
      }
   }

   true
}

//! The Steps page of the Field frame tab: what is checked after the walker finished a step, in order, and what field
//! scripts tell the game.

use super::field_profile::{Profile, typed};
use crate::project::field_profile::{
   BEHAVIOR_KINDS, EVENT, STEP_HOOKS, STEP_ITEMS, StepItem, add_step_item, cell_hook, move_step_item,
   no_step_on, remove_step_item, script_hook, set_cell_hook, set_no_step_on, set_script_hook,
   set_spotters_stop, spotters_stop, step_order,
};
use crate::studio::form::{Element, Input, Kind, Row};

const NOTE: &str = "After the field moved the runner makes these checks in order; the first that takes the frame wins, \
                    and the field's event is handled where \"event\" stands. While the controls are locked only the \
                    event and frame_trigger run.";

const ORDER: &str = "steps.order";

const ADDED: &str = "steps.added";

const ADDED_HOOK: &str = "steps.added_hook";

const ADD: &str = "steps.add";

const REMOVE: &str = "steps.remove";

const UP: &str = "steps.up";

const DOWN: &str = "steps.down";

const SPOTTERS: &str = "steps.spotters_stop";

/// What the ids of the kinds of behaviors, of the scripts' functions and of their map edits' start with.
const KIND: &str = "steps.kind:";
const SCRIPT: &str = "steps.script:";
const CELL: &str = "steps.cell:";

/// What the checks do.
const TEXTS: [(&str, &str); 8] = [
   ("spotter", "a spotter's approach takes the frame"),
   (
      "on_frame",
      "an on-frame trigger takes it (its script starts at the event's turn)",
   ),
   (
      "on_step",
      "a finished step: the game's hook may name a script (hook)",
   ),
   (
      "check",
      "a game check when nothing took the frame: an encounter check (hook)",
   ),
   (
      "event",
      "the field's event: a warp, a script (with a hook: the game's)",
   ),
   ("expiry", "a timed field effect's expiry message"),
   (
      "trigger",
      "an on-frame trigger when nothing took the frame and the field is free",
   ),
   (
      "frame_trigger",
      "an on-frame trigger whenever no script runs and no event waits",
   ),
];

/// What the scripts' functions are for.
const SCRIPT_LABELS: [(&str, &str); 4] = [
   ("start", "Before a script starts (hook)"),
   ("end", "Once a script ended (hook)"),
   ("stop", "Stops a running script (condition)"),
   ("release", "As a script releases the field (hook)"),
];

/// What the functions of the scripts' map edits are for.
const CELL_LABELS: [(&str, &str); 2] = [
   ("metatile", "A script's metatile (hook)"),
   ("movement", "A script's movement type (hook)"),
];

/// What the page remembers between two inputs.
pub struct Steps {
   chosen: Option<usize>,
   /// The check to add, and its function.
   added: String,
   hook: String,
}

impl Default for Steps {
   fn default() -> Self {
      Self {
         chosen: None,
         added: STEP_ITEMS[0].to_string(),
         hook: String::new(),
      }
   }
}

fn text_of(item: &str) -> &str {
   let known = TEXTS.iter().find(|(known, _)| *known == item);
   known.map_or(item, |(_, text)| text)
}

impl Steps {
   /// The page.
   pub fn form(&self, profile: &Profile) -> Element {
      let is_own = profile.is_own();
      let order: Vec<StepItem> = profile.read(step_order).unwrap_or_default();
      let rows = order.iter().enumerate().map(|(place, (item, hook))| {
         let shown = match hook {
            Some(hook) => format!("{item}: {hook}"),
            None => item.clone(),
         };
         Row::new(place.to_string(), [shown]).with_tip(text_of(item))
      });
      let chosen = self.chosen.map(|place| place.to_string());
      // A check with a function only stands for itself; the event can have one or none.
      let hooked = STEP_HOOKS
         .iter()
         .map(|(item, _)| *item)
         .filter(|item| !STEP_ITEMS.contains(item));
      let addable = STEP_ITEMS.into_iter().chain(hooked);
      let button = |id: &str, label: &str, tip: &str| Element::button(id, label, tip).when(is_own);
      let mut kinds = vec![Element::text("steps.kinds_title", "No step on:")];
      let ticked = profile.read(no_step_on).unwrap_or_default();
      kinds.extend(BEHAVIOR_KINDS.into_iter().map(|kind| {
         let is_on = ticked.iter().any(|own| own == kind);
         Element::check(format!("{KIND}{kind}"), kind, is_on).when(is_own)
      }));
      let mut elements = vec![
         Element::rows(ORDER, chosen.unwrap_or_default(), rows.collect()).growing(),
         Element::group(
            Kind::Row,
            "steps.adding",
            vec![
               Element::choice(
                  ADDED,
                  "",
                  &self.added,
                  addable.map(|item| (item, format!("{item}: {}", text_of(item)))),
               )
               .when(is_own),
               Element::line(ADDED_HOOK, "", &self.hook)
                  .with_hint("hook name (on_step, check; an event's own)")
                  .when(is_own),
               button(ADD, "Add", "Add it at the end (an event replaces the event)"),
               button(REMOVE, "Remove", ""),
               button(UP, "Up", "Earlier: checked first"),
               button(DOWN, "Down", ""),
            ],
         ),
         Element::group(Kind::Row, "steps.kinds", kinds),
      ];

      for (key, label) in SCRIPT_LABELS {
         let name = profile.read(|data| script_hook(data, key)).flatten();
         let line = Element::line(format!("{SCRIPT}{key}"), label, name.unwrap_or_default());
         elements.push(line.with_hint("none").when(is_own));
      }

      for (key, label) in CELL_LABELS {
         let name = profile.read(|data| cell_hook(data, key)).flatten();
         let line = Element::line(format!("{CELL}{key}"), label, name.unwrap_or_default());
         elements.push(line.with_hint("none: the engine's own ids").when(is_own));
      }

      elements.push(
         Element::check(
            SPOTTERS,
            "A spotter's script ended: its group stops spotting until it spawns again",
            profile.read(spotters_stop) == Some(true),
         )
         .when(is_own),
      );
      elements.push(Element::note("steps.note", NOTE));
      Element::group(Kind::Column, "steps", elements)
   }

   /// Takes what the user did. Tells whether it was for this page.
   pub fn input(&mut self, profile: &mut Profile, id: &str, input: &Input) -> bool {
      let text = input.text().unwrap_or_default();

      if let Some(kind) = id.strip_prefix(KIND) {
         let mut kinds = profile.read(no_step_on).unwrap_or_default();
         kinds.retain(|own| own != kind);

         if input.flag() {
            kinds.push(kind.to_string());
         }

         profile.edit("No step on", |data| set_no_step_on(data, &kinds));
         return true;
      }

      if let Some(key) = id.strip_prefix(SCRIPT) {
         let name = typed(text);

         if profile.read(|data| script_hook(data, key).as_deref() == name) != Some(true) {
            profile.edit(&format!("Script {key} hook"), |data| {
               set_script_hook(data, key, name)
            });
         }

         return true;
      }

      if let Some(key) = id.strip_prefix(CELL) {
         let name = typed(text);

         if profile.read(|data| cell_hook(data, key).as_deref() == name) != Some(true) {
            profile.edit(&format!("Map edit {key} hook"), |data| {
               set_cell_hook(data, key, name)
            });
         }

         return true;
      }

      match id {
         ORDER => self.chosen = text.parse().ok(),
         ADDED => self.added = text.to_string(),
         ADDED_HOOK => self.hook = text.to_string(),
         ADD => self.add(profile),
         REMOVE => {
            if let Some(place) = self.chosen_or_told(profile, "Remove") {
               profile.edit("Remove step item", |data| remove_step_item(data, place));
            }
         }
         UP | DOWN => {
            if let Some(place) = self.chosen_or_told(profile, "Move") {
               let moved = profile.edit("Move step item", |data| move_step_item(data, place, id == DOWN));
               self.chosen = moved.or(self.chosen);
            }
         }
         SPOTTERS => {
            profile.edit("Spotters stop", |data| set_spotters_stop(data, input.flag()));
         }
         _ => return false,
      }

      true
   }

   fn chosen_or_told(&self, profile: &mut Profile, verb: &str) -> Option<usize> {
      if self.chosen.is_none() {
         profile.desk.say(format!("{verb} step item: select one first"));
      }

      self.chosen
   }

   fn add(&mut self, profile: &mut Profile) {
      let item = self.added.as_str();
      let takes_hook = item == EVENT || !STEP_ITEMS.contains(&item);
      let hook = typed(&self.hook).filter(|_| takes_hook);
      let added = profile.edit("Add step item", |data| add_step_item(data, item, hook));
      self.chosen = added.or(self.chosen);
   }

   /// Follows what changed: the chosen check may be gone.
   pub fn refresh(&mut self, profile: &Profile) {
      let count = profile.read(|data| step_order(data).len()).unwrap_or(0);
      self.chosen = self.chosen.filter(|place| *place < count);
   }
}

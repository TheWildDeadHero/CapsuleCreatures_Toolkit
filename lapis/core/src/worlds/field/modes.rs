//! Movement modes: how fast each moves, how it is drawn and where it may go. The first is on foot.

use super::{check_movement, guarded};
use crate::compilers::world::rules::{self, plain_text};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::python_text;
use crate::refuse;
use crate::worlds::World;

const MODES_KEY: &str = "vehicle_classes";
const BEHAVIORS_KEY: &str = "behaviors";
const PASSABLE_KEY: &str = "passable";
const SPEEDS_KEY: &str = "speeds";

/// The project's key of the scripts manifest.
const SCRIPTS_KEY: &str = "scripts";

/// The script statement that puts the player in a movement mode.
const VEHICLE_WORD: &str = "vehicle";

/// The fields of a mode besides its name.
pub const FIELDS: [&str; 9] = [
   "walk",
   "run",
   "can_run",
   "first_animation",
   PASSABLE_KEY,
   "dismount",
   "turn_frames",
   "bumps",
   "keeps_moving",
];

/// A movement mode as an editor shows it, with the engine's values where the world gives none.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeRow {
   /// Its name.
   pub name: Option<Json>,
   /// Walking speed, pixels per frame.
   pub walk: Json,
   /// Running speed, pixels per frame.
   pub run: Json,
   /// Whether it may run.
   pub can_run: bool,
   /// The first sprite animation of its set.
   pub first_animation: Json,
   /// The behaviors it may enter; none: every behavior that lets it.
   pub passable: Option<Vec<String>>,
   /// Whether it steps onto land on foot.
   pub dismounts: bool,
   /// Frames a turn in place takes; 0: the field's own.
   pub turn_frames: Json,
   /// Whether it plays its bump when blocked.
   pub bumps: bool,
   /// Whether it goes on without a button.
   pub keeps_moving: bool,
   /// The behaviors it enters, by its list and by theirs.
   pub enters: Vec<String>,
}

/// The modes' names, on foot first.
pub fn names(world: &Json) -> Vec<String> {
   rules::vehicle_names(world)
}

/// The modes.
pub fn rows(world: &Json) -> Vec<ModeRow> {
   let missing = Json::array([rules::ON_FOOT]);
   let given = world.get(MODES_KEY).unwrap_or(&missing).as_array();
   let names = names(world);
   given
      .into_iter()
      .flatten()
      .zip(&names)
      .map(|(mode, name)| row(world, mode, name))
      .collect()
}

fn row(world: &Json, mode: &Json, name: &str) -> ModeRow {
   let no_speeds = Json::Null;
   let speeds = mode.get(SPEEDS_KEY).unwrap_or(&no_speeds);
   let is_on = |key: &str| mode.get(key) == Some(&Json::Bool(true));
   let or = |value: Option<&Json>, missing: i64| value.cloned().unwrap_or(missing.into());
   let passable: Option<Vec<String>> = mode
      .list(PASSABLE_KEY)
      .map(|listed| listed.iter().map(plain_text).collect());
   let lets_in = |behavior: &&Json| {
      let entered = behavior.text("name").unwrap_or_default();
      let lets = behavior
         .list(PASSABLE_KEY)
         .is_none_or(|modes| modes.iter().any(|mode| mode.as_text() == Some(name)));
      !rules::is_truthy(behavior.get("solid"))
         && lets
         && passable
            .as_ref()
            .is_none_or(|listed| listed.iter().any(|listed| listed == entered))
   };
   let behaviors = world.entries(BEHAVIORS_KEY).iter();
   ModeRow {
      name: mode
         .as_text()
         .map(Json::from)
         .or_else(|| mode.given("name").cloned()),
      walk: or(speeds.get("walk"), rules::DEFAULT_WALK),
      run: or(speeds.get("run"), rules::DEFAULT_RUN),
      can_run: mode.get("can_run").is_none_or(|can| rules::is_truthy(Some(can))),
      first_animation: or(mode.get("first_animation"), 0),
      dismounts: is_on("dismount"),
      turn_frames: or(mode.get("turn_frames"), 0),
      bumps: is_on("bumps"),
      keeps_moving: is_on("keeps_moving"),
      enters: behaviors
         .filter(|behavior| behavior.as_object().is_some())
         .filter(lets_in)
         .map(|behavior| behavior.get("name").map_or("None".to_string(), plain_text))
         .collect(),
      passable,
   }
}

/// The modes to edit, written out when the world gives none.
fn own(world: &mut Json) -> &mut Vec<Json> {
   if world.list(MODES_KEY).is_none() {
      world.set(MODES_KEY, Json::array([rules::ON_FOOT]));
   }

   world.list_or_new(MODES_KEY)
}

/// A new name that no mode has.
fn free_name(world: &Json, name: &str) -> Outcome<String> {
   let name = python_text::stripped(name);

   if name.is_empty() {
      refuse!("movement mode names can't be empty");
   }

   if names(world).iter().any(|taken| taken == name) {
      refuse!("there is already a movement mode {}", repr_text(name));
   }

   Ok(name.to_string())
}

fn index_of(world: &Json, name: &str) -> Outcome<usize> {
   match names(world).iter().position(|known| known == name) {
      Some(found) => Ok(found),
      None => refuse!("no movement mode {}", repr_text(name)),
   }
}

/// Adds a mode that moves like on foot. Gives its number.
pub fn add(world: &mut Json, name: &str) -> Outcome<usize> {
   let name = free_name(world, name)?;

   if names(world).len() >= rules::MAX_VEHICLE_CLASSES {
      refuse!(
         "at most {} movement modes (the engine's limit)",
         rules::MAX_VEHICLE_CLASSES
      );
   }

   guarded(world, check_movement, |world| {
      let modes = own(world);
      modes.push(name.into());
      Ok(modes.len() - 1)
   })
}

/// Renames a mode, or takes it out, in the lists of behaviors and encounter methods. Gives what changed.
fn follow(world: &mut Json, old: &str, new: Option<&str>) -> Vec<String> {
   let naming = [
      (BEHAVIORS_KEY, "behavior", PASSABLE_KEY),
      ("encounter_methods", "encounter method", "vehicles"),
   ];
   let mut changed = Vec::new();

   for (key, label, field) in naming {
      for entry in world.list_mut(key).into_iter().flatten() {
         let Some(modes) = entry.list_mut(field) else {
            continue;
         };

         if !modes.iter().any(|mode| mode.as_text() == Some(old)) {
            continue;
         }

         match new {
            Some(new) => modes
               .iter_mut()
               .filter(|mode| mode.as_text() == Some(old))
               .for_each(|mode| *mode = new.into()),
            None => modes.retain(|mode| mode.as_text() != Some(old)),
         }

         let name = entry.get("name").map_or("None".to_string(), plain_text);
         changed.push(format!("{label} {name}"));
      }
   }

   changed
}

/// Renames a mode; the behaviors and the encounter methods follow. Gives what followed. Scripts do not follow:
/// see [`users`].
pub fn rename(world: &mut Json, old: &str, new: &str) -> Outcome<Vec<String>> {
   let new = free_name(world, new)?;
   guarded(world, check_movement, |world| {
      let index = index_of(world, old)?;
      let mode = &mut own(world)[index];

      if mode.as_object().is_some() {
         mode.set("name", new.as_str());
      } else {
         *mode = new.as_str().into();
      }

      Ok(follow(world, old, Some(&new)))
   })
}

/// Removes a mode, and drops it from the behaviors and the encounter methods. Gives what followed.
pub fn remove(world: &mut Json, name: &str) -> Outcome<Vec<String>> {
   let index = index_of(world, name)?;

   if index == 0 {
      refuse!("class 0 is on foot: rename it instead");
   }

   guarded(world, check_movement, |world| {
      own(world).remove(index);
      Ok(follow(world, name, None))
   })
}

/// Moves a mode up (-1) or down (1). On foot stays the first. Says whether it moved.
pub fn shift(world: &mut Json, name: &str, by: isize) -> Outcome<bool> {
   let index = index_of(world, name)?;
   let target = index.checked_add_signed(by);
   let is_free = |target: &usize| index > 0 && *target > 0 && *target < names(world).len();
   let Some(target) = target.filter(is_free) else {
      return Ok(false);
   };
   let modes = own(world);
   let mode = modes.remove(index);
   modes.insert(target, mode);
   Ok(true)
}

/// Changes a field of a mode; without a value it has the engine's.
pub fn set(world: &mut Json, name: &str, field: &str, value: Option<Json>) -> Outcome<()> {
   if !FIELDS.contains(&field) {
      refuse!("a movement mode's fields are {}", FIELDS.join(", "));
   }

   if let Some(value) = value.as_ref().filter(|_| field == PASSABLE_KEY) {
      check_passable(world, value)?;
   }

   guarded(world, check_movement, |world| {
      let known = names(world);
      let Some(index) = known.iter().position(|known| known == name) else {
         refuse!("no movement mode {} ({})", repr_text(name), known.join(", "));
      };
      let mode = &mut own(world)[index];

      if mode.as_object().is_none() {
         *mode = Json::object([("name", mode.clone())]);
      }

      let holder = if matches!(field, "walk" | "run") {
         mode.object_or_new(SPEEDS_KEY)
      } else {
         &mut *mode
      };

      match value {
         Some(value) => holder.set(field, value),
         None => {
            holder.remove(field);
         }
      }

      if mode
         .get(SPEEDS_KEY)
         .and_then(Json::as_object)
         .is_some_and(|speeds| speeds.is_empty())
      {
         mode.remove(SPEEDS_KEY);
      }

      Ok(())
   })
}

fn check_passable(world: &Json, value: &Json) -> Outcome<()> {
   let behaviors = world.entries(BEHAVIORS_KEY).iter();
   let known: Vec<Json> = behaviors
      .filter(|behavior| behavior.as_object().is_some())
      .map(|behavior| behavior.get("name").cloned().unwrap_or(Json::Null))
      .collect();
   let unknown: Vec<Json> = match value.as_array() {
      Some(listed) => listed
         .iter()
         .filter(|name| !known.contains(name))
         .cloned()
         .collect(),
      None => vec![value.clone()],
   };

   if unknown.is_empty() {
      return Ok(());
   }

   let offered: Vec<String> = known.iter().map(plain_text).collect();
   refuse!(
      "passable lists behaviors ({}), got {}",
      offered.join(", "),
      repr(&Json::Array(unknown))
   )
}

/// Where the game's scripts name a mode: a rename or a removal breaks them.
pub fn users(world: &World, name: &str) -> Vec<String> {
   let Some(manifest) = crate::worlds::game_file::named_by_game(world.file().path(), SCRIPTS_KEY) else {
      return Vec::new();
   };
   let Ok(data) = crate::json::load(&manifest) else {
      return Vec::new();
   };
   let folder = manifest.parent().unwrap_or(&manifest);
   let mut found = Vec::new();

   for source in data.entries("sources").iter().map(plain_text) {
      let Ok(text) = std::fs::read_to_string(folder.join(&source)) else {
         continue;
      };
      let text = text.replace("\r\n", "\n").replace('\r', "\n");
      let lines = vehicle_statements(&text)
         .into_iter()
         .filter(|(_, mode)| *mode == name)
         .map(|(at, _)| text[..at].matches('\n').count() + 1);
      found.extend(lines.map(|line| format!("scripts: {source} line {line}")));
   }

   found
}

/// The `vehicle NAME;` statements of a script source: where each starts, and the mode it names.
fn vehicle_statements(text: &str) -> Vec<(usize, &str)> {
   let is_word = |c: char| c == '_' || c.is_alphanumeric();
   let mode_of = |at: usize| {
      let rest = &text[at + VEHICLE_WORD.len()..];
      let name = rest.trim_start_matches(python_text::is_space);
      let end = name
         .find(|c: char| !(c == '_' || c.is_ascii_alphanumeric()))
         .unwrap_or(name.len());
      let is_name = name.len() < rest.len() && end > 0 && !name.starts_with(|c: char| c.is_ascii_digit());
      let ends = name[end..]
         .trim_start_matches(python_text::is_space)
         .starts_with(';');
      (is_name && ends).then_some(&name[..end])
   };
   text
      .match_indices(VEHICLE_WORD)
      .filter(|(at, _)| !text[..*at].chars().next_back().is_some_and(is_word))
      .filter_map(|(at, _)| Some((at, mode_of(at)?)))
      .collect()
}

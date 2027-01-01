//! The vehicle classes of a world.

use super::*;

/// A movement mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleClass {
   /// Its name.
   pub name: String,
   /// Walking speed, in pixels per frame.
   pub walk: i64,
   /// Running speed.
   pub run: i64,
   /// Whether it may run.
   pub can_run: bool,
   /// First animation of its sprite sets.
   pub first_animation: i64,
   /// The behaviors it enters; none: every behavior that lets it.
   pub passable: Option<Vec<String>>,
   /// Whether stepping onto a cell for walkers only ends it.
   pub dismount: bool,
   /// Frames of a turn in place.
   pub turn_frames: i64,
   /// Whether it bumps into walls.
   pub bumps: bool,
   /// Whether it rolls on.
   pub keeps_moving: bool,
}

/// The names of the movement modes, without checks: reading the modes reports bad entries.
pub fn vehicle_names(world: &Json) -> Vec<String> {
   match world.get("vehicle_classes") {
      None => vec![ON_FOOT.to_string()],
      Some(listed) => {
         let listed = listed.as_array().map(Vec::as_slice).unwrap_or_default();
         let name = |class: &Json| {
            class
               .as_text()
               .or(class.text("name"))
               .unwrap_or_default()
               .to_string()
         };
         listed.iter().map(name).collect()
      }
   }
}

/// Reads the world's movement modes.
pub fn read_vehicles(world: &Json) -> Outcome<Vec<VehicleClass>> {
   let missing = Json::array([ON_FOOT]);
   let raw = world.get("vehicle_classes").unwrap_or(&missing);
   let names = vehicle_names(world);
   let is_sound = |listed: &&Vec<Json>| {
      let distinct: HashSet<&String> = names.iter().collect();
      (1..=MAX_VEHICLE_CLASSES).contains(&listed.len())
         && names.iter().all(|name| !name.is_empty())
         && distinct.len() == names.len()
   };
   let Some(listed) = raw.as_array().filter(is_sound) else {
      refuse!("world: vehicle_classes needs 1-8 distinct names (class 0 is on foot)");
   };
   let classes = listed.iter().zip(names).enumerate();
   classes
      .map(|(i, (class, name))| read_vehicle(i, class, name))
      .collect()
}

fn read_vehicle(index: usize, class: &Json, name: String) -> Outcome<VehicleClass> {
   let at = format!("world vehicle class {index} ({name})");
   let plain = Json::object([]);
   let class = if class.as_text().is_some() { &plain } else { class };
   check_keys(Some(class), VEHICLE_KEYS, &at)?;
   let speeds = class.get("speeds").unwrap_or(&plain);
   check_keys(Some(speeds), SPEED_KEYS, &format!("{at} speeds"))?;
   let speed = |what: &str, missing: i64| -> Outcome<i64> {
      match speeds.get(what) {
         None => Ok(missing),
         Some(given) => match whole(given).filter(|speed| VEHICLE_SPEEDS.contains(speed)) {
            Some(speed) => Ok(speed),
            None => refuse!(
               "{at}: speeds {what} is pixels per frame, one of {}",
               VEHICLE_SPEEDS.map(|speed| speed.to_string()).join(", ")
            ),
         },
      }
   };
   let (walk, run) = (speed("walk", DEFAULT_WALK)?, speed("run", DEFAULT_RUN)?);
   let switch = |key: &str, missing: bool| -> Outcome<bool> {
      match class.get(key).map_or(Some(missing), Json::as_bool) {
         Some(on) => Ok(on),
         None => refuse!("{at}: {key} must be true or false"),
      }
   };
   let can_run = switch("can_run", true)?;
   let first_animation = integer_or(
      class,
      "first_animation",
      0,
      (0, MAX_FIRST_ANIMATION),
      &format!("{at} first_animation"),
   )?;

   if first_animation % ANIMATION_SET != 0 {
      refuse!("{at}: first_animation must be a multiple of {ANIMATION_SET} (sets go down, up, left, right)");
   }

   let passable = match class.given("passable") {
      None => None,
      Some(listed) => {
         let names: Option<Vec<String>> = listed.as_array().and_then(|names| {
            names
               .iter()
               .map(|name| name.as_text().map(str::to_string))
               .collect()
         });
         let Some(names) = names else {
            refuse!("{at}: passable lists behavior names");
         };
         Some(names)
      }
   };
   let dismount = class.get("dismount").map_or(Some(false), Json::as_bool);
   let Some(dismount) = dismount.filter(|dismounts| !dismounts || index > 0) else {
      refuse!("{at}: dismount must be true or false (and class 0, on foot, has nothing to leave)");
   };
   let turn_frames = integer_or(
      class,
      "turn_frames",
      0,
      (0, MAX_TURN_FRAMES),
      &format!("{at} turn_frames"),
   )?;
   let (bumps, keeps_moving) = (switch("bumps", false)?, switch("keeps_moving", false)?);
   Ok(VehicleClass {
      name,
      walk,
      run,
      can_run,
      first_animation,
      passable,
      dismount,
      turn_frames,
      bumps,
      keeps_moving,
   })
}

//! What a map object and its pages say of themselves: movements, triggers, ranges and options.

use super::*;

/// The settings a movement takes, by name; none for a movement without settings.
pub fn settings_of(movement: &str) -> Option<&'static [&'static str]> {
   match movement {
      "static" => Some(&["keep_facing"]),
      "turn" => Some(&["choices", "delays", "watch_runner"]),
      "roam" => Some(&["choices", "delays"]),
      "rotate" => Some(&["clockwise", "watch_runner"]),
      "patrol" | "invisible" => Some(&[]),
      "circuit" => Some(&["legs"]),
      "mirror" => Some(&["facing", "keep_to"]),
      "in_place" => Some(&["pace"]),
      _ => None,
   }
}

pub(super) fn directions(value: &Json) -> Option<Vec<usize>> {
   let listed = value.as_array()?;
   listed.iter().map(|way| word(Some(way), &DIRECTIONS)).collect()
}

pub(super) fn packed(directions: &[usize]) -> i64 {
   let shifted = directions.iter().enumerate();
   shifted.map(|(i, way)| (way << (LEG_SHIFT * i)) as i64).sum()
}

pub(super) fn check_runs(trigger: usize, script: i64, place: &str) -> Outcome<()> {
   if [AUTORUN, PARALLEL].contains(&trigger) && script == NO_CONDITION {
      refuse!("{place}: {} objects need a script", TRIGGERS[trigger]);
   }

   Ok(())
}

pub(super) fn read_movement(value: &Json, at: &str) -> Outcome<usize> {
   if value.as_text() == Some(SCHEDULE) {
      refuse!("{at}: movement 'schedule' needs the world clock (C-05), which is not built yet");
   }

   word(Some(value), &MOVEMENTS).ok_or_else(|| {
      let known: Vec<&str> = MOVEMENTS.into_iter().filter(|known| *known != SCHEDULE).collect();
      let (known, got) = (known.join(", "), shown(Some(value)));
      StudioError::new(format!("{at}: movement must be one of {known}, got {got}"))
   })
}

pub(super) fn read_trigger(value: &Json, at: &str) -> Outcome<usize> {
   word(Some(value), &TRIGGERS).ok_or_else(|| {
      let (known, got) = (TRIGGERS.join(", "), shown(Some(value)));
      StudioError::new(format!("{at}: trigger must be one of {known}, got {got}"))
   })
}

pub(super) fn read_facing(value: &Json, at: &str) -> Outcome<usize> {
   word(Some(value), &DIRECTIONS).ok_or_else(|| {
      let (known, got) = (DIRECTIONS.join(", "), shown(Some(value)));
      StudioError::new(format!("{at}: facing must be one of {known}, got {got}"))
   })
}

pub(super) fn read_range(value: &Json, place: &str) -> Outcome<i64> {
   let Some([x, y]) = value.as_array().map(Vec::as_slice) else {
      refuse!("{place}: range must be [x, y]");
   };
   let at = format!("{place} range");
   let x = integer(Some(x), 0, MAX_RANGE, &at)?;
   let y = integer(Some(y), 0, MAX_RANGE, &at)?;
   Ok(x | y << HIGH_HALF_SHIFT)
}

/// Speed and frequency, packed.
pub(super) fn read_pace(source: &Json, place: &str) -> Outcome<i64> {
   let read = |key: &str, missing: i64, highest: i64| match source.get(key) {
      Some(value) => integer(Some(value), 1, highest, &format!("{place} {key}")),
      None => Ok(missing),
   };
   let speed = read("speed", DEFAULT_SPEED, MAX_SPEED)?;
   let frequency = read("frequency", DEFAULT_FREQUENCY, MAX_FREQUENCY)?;
   Ok(speed | frequency << HIGH_HALF_SHIFT)
}

pub(super) fn read_options(value: Option<&Json>, place: &str) -> Outcome<i64> {
   let mut bits = DEFAULT_OPTIONS;
   let Some(value) = value else {
      return Ok(bits);
   };
   let Some(entries) = value.as_object() else {
      refuse!("{place}: options must be an object");
   };

   for (key, on) in entries {
      let Some((_, bit)) = OPTIONS.iter().find(|(known, _)| known == key) else {
         let known = OPTIONS.map(|(known, _)| known).join(", ");
         refuse!("{place} options: unknown option {} ({known})", repr_text(key));
      };

      match on.as_bool() {
         Some(true) => bits |= bit,
         Some(false) => bits &= !bit,
         None => refuse!("{place} options: {key} must be true or false"),
      }
   }

   Ok(bits)
}

/// The key of a "sprite:NAME".
pub(super) fn sprite(value: Option<&Json>, place: &str) -> Outcome<u32> {
   let Some(name) = value
      .and_then(Json::as_text)
      .and_then(|text| text.strip_prefix("sprite:"))
   else {
      refuse!("{place}: sprite must be a sprite asset reference, 'sprite:NAME'");
   };
   asset_key("sprite", name, &format!("{place} sprite"))
}

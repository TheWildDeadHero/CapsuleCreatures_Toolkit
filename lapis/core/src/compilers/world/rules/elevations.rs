//! The elevations of a world.

use super::*;

/// A level as the engine loads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Elevation {
   /// The levels it meets, as bits.
   pub meets: i64,
   /// Whether arriving keeps the walker's level.
   pub keeps: bool,
   /// The priority of sprites on it.
   pub priority: i64,
   /// Its name.
   pub name: String,
}

/// The levels of a world that lists none: 0 meets every level, 15 is a bridge over every level, and the others meet
/// themselves.
pub fn default_elevations(priorities: &[i64]) -> Vec<Json> {
   let level = |i: usize| {
      let (name, meets, arrive) = match i {
         0 => ("any".to_string(), "all", "take"),
         i if i == ELEVATIONS - 1 => ("bridge".to_string(), "all", "keep"),
         i => (format!("level {i}"), "same", "take"),
      };
      Json::object([
         ("name", name.into()),
         ("meets", meets.into()),
         ("on_arrive", arrive.into()),
         (
            "priority",
            priorities.get(i).copied().unwrap_or(DEFAULT_PRIORITY).into(),
         ),
      ])
   };
   (0..ELEVATIONS).map(level).collect()
}

/// Reads the world's levels.
pub fn read_elevations(world: &Json) -> Outcome<Vec<Elevation>> {
   let levels = match world.given("elevations") {
      None => Json::Array(default_elevations(&read_priorities(world)?)),
      Some(_) if world.has("elevation_priority") => {
         refuse!("world: elevations holds the sprite priorities; leave out elevation_priority")
      }
      Some(levels) => levels.clone(),
   };
   let Some(levels) = levels.as_array().filter(|levels| levels.len() == ELEVATIONS) else {
      refuse!("world: elevations needs {ELEVATIONS} levels (a cell's 4 elevation bits)");
   };
   let mut names: Vec<&str> = Vec::new();

   for (i, level) in levels.iter().enumerate() {
      check_keys(Some(level), ELEVATION_KEYS, &format!("world elevation {i}"))?;
      let is_free =
         |name: &&str| !name.trim().is_empty() && !names.contains(name) && !MEETS_WORDS.contains(name);
      let Some(name) = level.text("name").filter(is_free) else {
         refuse!("world elevation {i}: needs a unique name (not 'all' or 'same')");
      };
      names.push(name);
   }

   let read = levels.iter().enumerate();
   read.map(|(i, level)| read_elevation(i, level, &names)).collect()
}

fn read_priorities(world: &Json) -> Outcome<Vec<i64>> {
   let Some(given) = world.get("elevation_priority") else {
      return Ok(vec![DEFAULT_PRIORITY; ELEVATIONS]);
   };
   let Some(given) = given.as_array().filter(|given| given.len() == ELEVATIONS) else {
      refuse!("world: elevation_priority needs 16 sprite priorities (0-3)");
   };
   given
      .iter()
      .map(|priority| integer(Some(priority), 0, MAX_PRIORITY, "world elevation_priority"))
      .collect()
}

fn read_elevation(index: usize, level: &Json, names: &[&str]) -> Outcome<Elevation> {
   let at = format!("world elevation {index} ({})", names[index]);
   let own = 1 << index;
   let meets = match level.get("meets") {
      None => own,
      Some(Json::Text(meets)) if meets == MEETS_WORDS[0] => (1 << ELEVATIONS) - 1,
      Some(Json::Text(meets)) if meets == MEETS_WORDS[1] => own,
      Some(Json::Array(met)) => {
         let mut mask = own;

         for other in met {
            let named = other
               .as_text()
               .and_then(|name| names.iter().position(|n| *n == name));
            let numbered = other
               .as_integer()
               .and_then(|level| usize::try_from(level).ok())
               .filter(|level| *level < ELEVATIONS);
            let Some(met) = named.or(numbered) else {
               refuse!(
                  "{at}: meets lists levels 0-{} or level names, got {}",
                  ELEVATIONS - 1,
                  shown(Some(other))
               );
            };
            mask |= 1 << met;
         }

         mask
      }
      Some(_) => refuse!("{at}: meets is \"all\", \"same\" or a list of levels"),
   };
   let take = Json::from(ON_ARRIVE[0]);
   let Some(arrive) = word(level.get("on_arrive").or(Some(&take)), &ON_ARRIVE) else {
      refuse!("{at}: on_arrive is \"take\" or \"keep\"");
   };
   let priority = integer_or(
      level,
      "priority",
      DEFAULT_PRIORITY,
      (0, MAX_PRIORITY),
      &format!("{at} priority"),
   )?;
   Ok(Elevation {
      meets,
      keeps: arrive == 1,
      priority,
      name: names[index].to_string(),
   })
}

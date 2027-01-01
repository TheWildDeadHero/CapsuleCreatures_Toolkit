//! The 16 elevation levels: whom a mover on each meets, whether arriving takes its level, and its sprite priority.
//! A world without levels has the engine's; the first edit writes them out.

use super::{check_movement, guarded};
use crate::compilers::world::rules::{self, ELEVATIONS, MEETS_WORDS, ON_ARRIVE};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

const LEVELS_KEY: &str = "elevations";

/// The older form: a sprite priority for each of the engine's levels.
const PRIORITIES_KEY: &str = "elevation_priority";

/// The fields of a level besides its name.
pub const FIELDS: [&str; 3] = ["meets", "on_arrive", "priority"];

/// A level as an editor shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelRow {
   /// Its name.
   pub name: Option<Json>,
   /// Whom a mover on it meets, as written: "all", "same" or a list of levels.
   pub meets: Json,
   /// Whether arriving takes the level ("take") or keeps the mover's own ("keep").
   pub on_arrive: Json,
   /// The sprite priority of a mover on it.
   pub priority: Json,
   /// The levels it meets; none while the levels do not compile.
   pub met: Vec<usize>,
}

/// Whether the world leaves its levels to the engine.
pub fn are_default(world: &Json) -> bool {
   world.list(LEVELS_KEY).is_none()
}

/// The engine's levels, with the world's older priorities.
fn defaults(world: &Json) -> Vec<Json> {
   let priorities: Option<Vec<i64>> = world
      .list(PRIORITIES_KEY)
      .filter(|given| given.len() == ELEVATIONS)
      .and_then(|given| given.iter().map(Json::as_integer).collect());
   rules::default_elevations(&priorities.unwrap_or_default())
}

/// The levels.
pub fn rows(world: &Json) -> Vec<LevelRow> {
   let given = match world.list(LEVELS_KEY) {
      Some(given) => given.clone(),
      None => defaults(world),
   };
   let compiled = rules::read_elevations(world).ok();
   let row = |i: usize| {
      let field = |key: &str, missing: Json| {
         given
            .get(i)
            .and_then(|level| level.get(key))
            .cloned()
            .unwrap_or(missing)
      };
      let mask = compiled.as_ref().map_or(0, |levels| levels[i].meets);
      LevelRow {
         name: given.get(i).and_then(|level| level.given("name")).cloned(),
         meets: field("meets", MEETS_WORDS[1].into()),
         on_arrive: field("on_arrive", ON_ARRIVE[0].into()),
         priority: field("priority", rules::DEFAULT_PRIORITY.into()),
         met: (0..ELEVATIONS).filter(|other| mask >> other & 1 == 1).collect(),
      }
   };
   (0..ELEVATIONS).map(row).collect()
}

/// The levels to edit, written out when the world had none.
fn own(world: &mut Json) -> &mut Vec<Json> {
   if are_default(world) {
      let levels = defaults(world);
      world.set(LEVELS_KEY, Json::Array(levels));
      world.remove(PRIORITIES_KEY);
   }

   world.list_or_new(LEVELS_KEY)
}

fn level(world: &mut Json, index: i64) -> Outcome<&mut Json> {
   let Some(place) = usize::try_from(index).ok().filter(|index| *index < ELEVATIONS) else {
      refuse!("levels are 0-{}, got {index}", ELEVATIONS - 1);
   };

   match own(world).get_mut(place) {
      Some(level) if level.as_object().is_some() => Ok(level),
      _ => refuse!("level {index} is not an object"),
   }
}

/// Changes a field of a level.
pub fn set(world: &mut Json, index: i64, field: &str, value: Json) -> Outcome<()> {
   if !FIELDS.contains(&field) {
      refuse!(
         "a level's fields are {} (its name: rename_level())",
         FIELDS.join(", ")
      );
   }

   guarded(world, check_movement, |world| {
      level(world, index)?.set(field, value);
      Ok(())
   })
}

/// Renames a level; the lists of levels that name it follow.
pub fn rename(world: &mut Json, index: i64, name: &str) -> Outcome<()> {
   let name = crate::python_text::stripped(name);

   if name.is_empty() {
      refuse!("level names can't be empty");
   }

   let old = level(world, index)?.get("name").cloned();

   if old.as_ref().and_then(Json::as_text) == Some(name) {
      return Ok(());
   }

   guarded(world, check_movement, |world| {
      for other in own(world) {
         let naming = other.list_mut("meets").into_iter().flatten();
         naming
            .filter(|met| Some(&**met) == old.as_ref())
            .for_each(|met| *met = name.into());
      }

      level(world, index)?.set("name", name);
      Ok(())
   })
}

/// Gives the levels back to the engine.
pub fn reset(world: &mut Json) {
   world.remove(LEVELS_KEY);
}

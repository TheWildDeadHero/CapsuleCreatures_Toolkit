//! Darkness levels: how much a map's darkness leaves lit, and how dark the rest is. A world without levels has the
//! engine's; the first edit writes them out.

use super::map_traits::MapTraits;
use super::{check_field, guarded, names};
use crate::compilers::world::rules::{self, Darkness};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;
use crate::worlds::World;

const LEVELS_KEY: &str = "darkness_levels";

/// The fields of a level.
pub const FIELDS: [&str; 2] = ["lit", "brightness"];

/// The levels, level 1 first; none while they are wrong.
pub fn levels(world: &Json) -> Vec<Darkness> {
   rules::read_darkness(world).unwrap_or_default()
}

/// The darkest level a map can have.
pub fn darkest(world: &Json) -> i64 {
   i64::try_from(levels(world).len()).unwrap_or_default()
}

/// Whether the world leaves its levels to the engine.
pub fn are_default(world: &Json) -> bool {
   !world.has(LEVELS_KEY)
}

fn entry(lit: i64, brightness: i64) -> Json {
   Json::object([(FIELDS[0], lit.into()), (FIELDS[1], brightness.into())])
}

/// The levels to edit, written out when the world had none.
fn own(world: &mut Json) -> &mut Vec<Json> {
   if world.list(LEVELS_KEY).is_none() {
      let written = levels(world)
         .iter()
         .map(|level| entry(level.lit, level.brightness))
         .collect();
      world.set(LEVELS_KEY, Json::Array(written));
   }

   world.list_or_new(LEVELS_KEY)
}

/// Adds a level darker than the others.
pub fn add(world: &mut Json, lit: i64, brightness: i64) -> Outcome<()> {
   own(world);
   guarded(world, check_field, |world| {
      own(world).push(entry(lit, brightness));
      Ok(())
   })
}

/// Changes a field of a level, counted from 1.
pub fn set(world: &mut Json, level: i64, field: &str, value: i64) -> Outcome<()> {
   if !FIELDS.contains(&field) {
      refuse!("a darkness level has {}", FIELDS.join(", "));
   }

   let count = own(world).len();
   let index = usize::try_from(level).ok().and_then(|level| level.checked_sub(1));
   let Some(index) = index.filter(|index| *index < count) else {
      refuse!("no darkness level {level} (1 to {count})");
   };
   guarded(world, check_field, |world| {
      own(world)[index].set(field, value);
      Ok(())
   })
}

/// The maps as dark as a level, or darker.
pub fn users(world: &World, level: i64) -> Vec<String> {
   names::maps(world)
      .into_iter()
      .filter(|(_, map)| MapTraits::of(&map.data()).darkness >= level)
      .map(|(name, _)| name)
      .collect()
}

/// Removes the darkest level, when no map is that dark.
pub fn remove_darkest(world: &World) -> Outcome<()> {
   world.file().step("Remove darkness level", || {
      let count = world
         .file()
         .edit("Darkness levels", |world| Ok(own(world).len()))?;

      if count == 0 {
         refuse!("the world has no darkness levels");
      }

      let users = users(world, i64::try_from(count).unwrap_or(i64::MAX));

      if !users.is_empty() {
         refuse!("darkness level {count} is used by {}", users.join(", "));
      }

      world.file().edit("Remove darkness level", |world| {
         guarded(world, check_field, |world| {
            own(world).pop();
            Ok(())
         })
      })
   })
}

//! The rules of a world that its field engine reads: levels, movement modes, darkness, map kinds, fades and flights.

pub mod darkness;
pub mod fade_rules;
pub mod flight_points;
pub mod levels;
pub mod map_traits;
pub mod modes;
pub mod names;
mod report;

pub use report::{field_lines, rule_lines};

use crate::compilers::world::rules;
use crate::error::Outcome;
use crate::json::Json;

/// What the engine says about the levels and the movement modes.
pub fn check_movement(world: &Json) -> Outcome<()> {
   rules::read_vehicles(world)?;
   rules::read_elevations(world)?;
   Ok(())
}

/// What the engine says about the names, the fades, the darkness and the flights.
pub fn check_field(world: &Json) -> Outcome<()> {
   rules::object_kinds(world)?;
   rules::map_tags(world)?;
   rules::fade_rules_of(world)?;
   rules::read_darkness(world)?;
   rules::read_flight_points(world, &map_names(world))?;
   Ok(())
}

/// Makes a change that a check has to accept. A world that was wrong before may stay wrong: it is repaired in steps.
fn guarded<T>(
   world: &mut Json,
   check: fn(&Json) -> Outcome<()>,
   change: impl FnOnce(&mut Json) -> Outcome<T>,
) -> Outcome<T> {
   let was_sound = check(world).is_ok();
   let result = change(world)?;

   if was_sound {
      check(world)?;
   }

   Ok(result)
}

fn map_names(world: &Json) -> Vec<String> {
   let maps = world.get("maps").and_then(Json::as_object);
   maps
      .map(|maps| maps.keys().cloned().collect())
      .unwrap_or_default()
}

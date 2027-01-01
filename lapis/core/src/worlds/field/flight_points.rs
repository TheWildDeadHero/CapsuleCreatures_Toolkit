//! Flight points: the places a flight menu lists once a script recorded them.

use super::{check_field, guarded, map_names};
use crate::compilers::event_compiler::DIRECTIONS;
use crate::compilers::world::rules::{self, FlightPoint, MAX_FLIGHT_POINTS};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

const POINTS_KEY: &str = "flight_points";

/// The facing a point lands with when it names none.
pub const DEFAULT_FACING: &str = DIRECTIONS[0];

/// The fields of a point besides its name.
pub const FIELDS: [&str; 5] = ["label", "map", "x", "y", "facing"];

/// The points; none while they are wrong.
pub fn of(world: &Json) -> Vec<FlightPoint> {
   rules::read_flight_points(world, &map_names(world)).unwrap_or_default()
}

fn index_of(world: &Json, name: &str) -> Option<usize> {
   let points = world.entries(POINTS_KEY).iter();
   points
      .into_iter()
      .position(|point| point.text("name") == Some(name))
}

fn known(world: &Json, name: &str) -> Outcome<usize> {
   match index_of(world, name) {
      Some(found) => Ok(found),
      None => refuse!("no flight point {}", repr_text(name)),
   }
}

/// Adds a point.
pub fn add(world: &mut Json, point: &FlightPoint) -> Outcome<()> {
   if index_of(world, &point.name).is_some() {
      refuse!("there is already a flight point {}", repr_text(&point.name));
   }

   if world.entries(POINTS_KEY).len() >= MAX_FLIGHT_POINTS {
      refuse!("at most {MAX_FLIGHT_POINTS} flight points");
   }

   let mut record = Json::object([("name", point.name.as_str().into())]);

   if !point.label.is_empty() && point.label != point.name {
      record.set("label", point.label.as_str());
   }

   record.set("map", point.map.as_str());
   record.set("x", point.x);
   record.set("y", point.y);

   if let Some(facing) = DIRECTIONS
      .get(point.facing)
      .filter(|facing| **facing != DEFAULT_FACING)
   {
      record.set("facing", *facing);
   }

   world.list_or_new(POINTS_KEY).push(record);
   check_field(world)
}

/// Changes a field of a point.
pub fn set(world: &mut Json, name: &str, field: &str, value: Json) -> Outcome<()> {
   if !FIELDS.contains(&field) {
      refuse!("a flight point's fields are {}", FIELDS.join(", "));
   }

   let index = known(world, name)?;
   let text = value.as_text();
   let is_default = match field {
      "label" => value.is_null() || text.is_some_and(|label| label.is_empty() || label == name),
      "facing" => text == Some(DEFAULT_FACING),
      _ => false,
   };
   let point = &mut world.list_or_new(POINTS_KEY)[index];

   if is_default {
      point.remove(field);
   } else {
      point.set(field, value);
   }

   check_field(world)
}

/// Removes a point. Scripts that name it do not compile any more.
pub fn remove(world: &mut Json, name: &str) -> Outcome<()> {
   let index = known(world, name)?;
   guarded(world, check_field, |world| {
      world.list_or_new(POINTS_KEY).remove(index);
      Ok(())
   })
}

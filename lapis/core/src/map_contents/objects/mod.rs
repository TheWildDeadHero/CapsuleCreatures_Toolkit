//! Map objects: characters, spotters and pickups, with their pages, triggers, movement and move routes. An object's
//! local ID is its place in the map's list; scripts address objects by it. The functions change a map's manifest in
//! place, inside a step of its document. What is allowed is decided by the object compiler, which [`diagnostics`] runs
//! on the open documents.

mod fields;
mod findings;
mod importing;
mod pages;
mod texts;

pub use crate::compilers::object_compiler::{
   DEFAULT_FREQUENCY, DEFAULT_SPEED, DELAYS, MAX_OBJECTS, MAX_RANGE, MAX_SIGHT, MAX_VIEW_OBJECTS, PACES,
   SELF_SWITCHES, TRIGGERS,
};
pub use fields::{movements, route_error, route_steps, settings_of};
pub use findings::{diagnostics, game_sprites, sight_cells};
pub use importing::import;
pub use pages::{add_page, move_page, pages, remove_page, set_page};
pub use texts::{describe, describe_page, describe_when};

use crate::compilers::map_compiler::MAX_VIEW_CELLS;
use crate::compilers::object_compiler::is_plain_identifier;
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;
use crate::worlds::Cell;

use fields::{checked, tidy_settings};

/// Fields to change: each with its new value, or nothing to take it off.
pub type Fields<'a> = [(&'a str, Option<Json>)];

/// The movement of an object that names none.
pub const STATIC: &str = "static";

/// The movement that follows a route.
pub const CUSTOM: &str = "custom";

/// Movements that stay inside a range.
pub const RANGED: [&str; 7] = [
   "wander",
   "pace_vertical",
   "pace_horizontal",
   "roam",
   "patrol",
   "circuit",
   "mirror",
];

/// Triggers that need a script.
pub const SCRIPTED: [&str; 2] = ["autorun", "parallel"];

/// The movement options, and whether each is on by itself.
pub const OPTIONS: [(&str, bool); 5] = [
   ("walk_anim", true),
   ("step_anim", false),
   ("direction_fix", false),
   ("through", false),
   ("on_top", false),
];

/// Slowest and fastest speed.
pub const SPEEDS: [i64; 2] = [1, 4];

/// Lowest and highest frequency.
pub const FREQUENCIES: [i64; 2] = [1, 5];

/// The sides of a map's object view, in the order it lists them.
pub const VIEW_SIDES: [&str; 4] = ["left", "right", "up", "down"];

/// What an object can have besides its name, cell and pages; "sight" and "until" are its spotter's.
const FIELDS: [&str; 17] = [
   "elevation",
   "sprite",
   "facing",
   "movement",
   "range",
   "route",
   "speed",
   "frequency",
   "options",
   "script",
   "trigger",
   "flag",
   "self_switches",
   "sight",
   "until",
   "kind",
   "movement_args",
];

/// The sprite of a new object.
const NEW_SPRITE: &str = "sprite:NPC";

/// What the names of new objects start with.
const NEW_NAME: &str = "npc";

/// The route a custom movement starts with.
fn new_route() -> Json {
   Json::object([("steps", Json::array(["turn random", "wait 60"]))])
}

// -- reading ----------------------------------------------------------------------------------------------------------

/// A map's objects, in the order of their local IDs.
pub fn objects(map: &Json) -> &[Json] {
   map.entries("objects")
}

/// The local IDs of the objects on a cell.
pub fn objects_at(map: &Json, cell: Cell) -> Vec<usize> {
   let listed = objects(map).iter().enumerate();
   let here = listed.filter(|(_, object)| super::events::cell_of(object) == Some(cell));
   here.map(|(index, _)| index).collect()
}

/// An object's local ID by its name.
pub fn index_of(map: &Json, name: &str) -> Outcome<usize> {
   let found = objects(map)
      .iter()
      .position(|object| object.text("name") == Some(name));

   if let Some(index) = found {
      return Ok(index);
   }

   let names = objects(map)
      .iter()
      .map(|object| super::shown_plainly(object.get("name")));
   refuse!(
      "no object {} (objects: {})",
      repr_text(name),
      names.collect::<Vec<_>>().join(", ")
   );
}

/// An object by its local ID.
pub fn object(map: &Json, index: i64) -> Outcome<&Json> {
   let found = usize::try_from(index)
      .ok()
      .and_then(|index| objects(map).get(index));

   match found.filter(|object| object.as_object().is_some()) {
      Some(object) => Ok(object),
      None => refuse!("no object {index}"),
   }
}

fn object_mut(map: &mut Json, index: i64) -> Outcome<&mut Json> {
   object(map, index)?;
   Ok(&mut map.list_or_new("objects")[index as usize])
}

/// How many objects a map can list: more when they appear around the player only.
pub fn most_objects(map: &Json) -> usize {
   match map.given("object_view") {
      Some(_) => MAX_VIEW_OBJECTS,
      None => MAX_OBJECTS,
   }
}

/// Whether a movement stays inside a range.
pub fn is_ranged(movement: &str) -> bool {
   RANGED.contains(&movement)
}

// -- a map's settings -------------------------------------------------------------------------------------------------

/// Sets the cells around the player that a map's objects appear in: left, right, up and down. With none, every object
/// is there from the start.
pub fn set_view(map: &mut Json, view: Option<&[i64]>) -> Outcome<()> {
   let Some(view) = view else {
      let count = objects(map).len();

      if count > MAX_OBJECTS {
         refuse!(
            "the map lists {count} objects; without an object view at most {MAX_OBJECTS} (remove some first)"
         );
      }

      map.remove("object_view");
      return Ok(());
   };
   let is_whole =
      view.len() == VIEW_SIDES.len() && view.iter().all(|side| (0..=MAX_VIEW_CELLS).contains(side));

   if !is_whole || view.iter().all(|side| *side == 0) {
      refuse!("an object view is [left, right, up, down], each 0-{MAX_VIEW_CELLS}, one at least above 0");
   }

   map.set("object_view", Json::array(view.iter().copied()));
   Ok(())
}

/// Lets a map's objects share a cell, or not.
pub fn set_stacked(map: &mut Json, is_allowed: bool) {
   if is_allowed {
      map.set("stacked_objects", true);
   } else {
      map.remove("stacked_objects");
   }
}

// -- changing objects -------------------------------------------------------------------------------------------------

/// Checks a name that an object gets.
fn check_name(map: &Json, name: &str, this: Option<usize>) -> Outcome<()> {
   if !is_plain_identifier(name) {
      refuse!(
         "{} is not an identifier (letters, digits and _, not starting with a digit)",
         repr_text(name)
      );
   }

   let mut others = objects(map).iter().enumerate();

   if others.any(|(index, other)| Some(index) != this && other.text("name") == Some(name)) {
      refuse!("another object is named {}", repr_text(name));
   }

   Ok(())
}

fn free_name(map: &Json) -> String {
   let is_free = |name: &String| {
      !objects(map)
         .iter()
         .any(|object| object.text("name") == Some(name))
   };
   (1..)
      .map(|number| format!("{NEW_NAME}_{number}"))
      .find(is_free)
      .expect("some number is free")
}

/// Adds an object and gives its local ID. Without a name it gets a free one.
pub fn add(map: &mut Json, x: i64, y: i64, name: Option<&str>, fields: &Fields) -> Outcome<usize> {
   if map
      .given("objects")
      .is_some_and(|objects| objects.as_array().is_none())
   {
      refuse!("\"objects\" must be a list; fix the map file by hand");
   }

   let most = most_objects(map);

   if objects(map).len() >= most {
      let hint = match map.given("object_view") {
         Some(_) => "",
         None => "; an object view allows more",
      };
      refuse!("this map has at most {most} objects (sprite slots 1-15; the walker has slot 0){hint}");
   }

   let name = name.map_or_else(|| free_name(map), str::to_string);
   check_name(map, &name, None)?;
   let listed = map.list_or_new("objects");
   listed.push(Json::object([
      ("name", name.into()),
      ("at", Json::array([x, y])),
      ("sprite", NEW_SPRITE.into()),
   ]));
   let index = listed.len() - 1;

   if !fields.is_empty() {
      set(map, index as i64, fields)?;
   }

   Ok(index)
}

/// Refuses fields that are not among the known ones.
fn check_known(fields: &Fields, known: &[&str], refusal: impl Fn(String) -> String) -> Outcome<()> {
   let mut unknown: Vec<&str> = fields.iter().map(|(field, _)| *field).collect();
   unknown.retain(|field| !known.contains(field));
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!("{} (known: {})", refusal(unknown.join(", ")), known.join(", "));
   }

   Ok(())
}

/// The value given for a field; nothing for a field that is not given.
fn given<'a>(fields: &'a Fields, field: &str) -> Option<&'a Option<Json>> {
   fields
      .iter()
      .find(|(name, _)| *name == field)
      .map(|(_, value)| value)
}

/// Makes the movement fit a route that was given or taken off without one.
fn follow_route(target: &mut Json, fields: &Fields) {
   if given(fields, "movement").is_some() {
      return;
   }

   match given(fields, "route") {
      Some(Some(_)) => target.set("movement", CUSTOM),
      Some(None) if target.text("movement") == Some(CUSTOM) => {
         target.remove("movement");
      }
      _ => {}
   }
}

/// Changes a field of an object's spotter. One that sees nothing is none.
fn set_spotter(object: &mut Json, field: &str, value: Option<Json>) {
   let mut spotter = object
      .get("spotter")
      .filter(|spotter| spotter.as_object().is_some())
      .cloned()
      .unwrap_or(Json::object([]));

   match value {
      Some(value) => spotter.set(field, value),
      None => {
         spotter.remove(field);
      }
   }

   if spotter.get("sight").is_some_and(Json::is_true) {
      object.set("spotter", spotter);
   } else {
      object.remove("spotter");
   }
}

/// Changes an object's fields. A custom movement without a route gets one, and a route makes the movement custom.
pub fn set(map: &mut Json, index: i64, fields: &Fields) -> Outcome<()> {
   let object = object_mut(map, index)?;
   check_known(fields, &FIELDS, |unknown| {
      format!("an object has no field(s) {unknown}")
   })?;

   for (field, value) in fields {
      if *field == "sprite" && value.is_none() {
         refuse!("an object needs a sprite");
      }

      let value = value.as_ref().map(|value| checked(field, value)).transpose()?;

      match value {
         value if ["sight", "until"].contains(field) => set_spotter(object, field, value),
         Some(value) => object.set(field, value),
         None => {
            object.remove(field);
         }
      }
   }

   follow_route(object, fields);

   if object.text("movement") == Some(CUSTOM) && !object.has("route") {
      object.set("route", new_route());
   }

   tidy(object);
   Ok(())
}

/// Drops what means nothing beside the other fields, and what is the default.
fn tidy(object: &mut Json) {
   let movement = object.get("movement").map_or(STATIC.to_string(), plain);

   if !is_ranged(&movement) {
      object.remove("range");
   }

   if movement != CUSTOM {
      object.remove("route");
   }

   tidy_settings(object, Some(&movement));
   let defaults: [(&str, Json); 7] = [
      ("movement", STATIC.into()),
      ("facing", "down".into()),
      ("elevation", 0.into()),
      ("speed", DEFAULT_SPEED.into()),
      ("frequency", DEFAULT_FREQUENCY.into()),
      ("trigger", TRIGGERS[0].into()),
      ("self_switches", false.into()),
   ];

   for (field, default) in defaults {
      if object.get(field) == Some(&default) {
         object.remove(field);
      }
   }

   if let Some(options) = object
      .get_mut("options")
      .filter(|options| options.as_object().is_some())
   {
      for (option, default) in OPTIONS {
         if options.get(option).and_then(Json::as_bool) == Some(default) {
            options.remove(option);
         }
      }

      if !options.is_true() {
         object.remove("options");
      }
   }

   let sees_nothing =
      |spotter: &Json| spotter.as_object().is_some() && !spotter.get("sight").is_some_and(Json::is_true);

   if object.get("spotter").is_some_and(sees_nothing) {
      object.remove("spotter");
   }
}

/// Renames an object.
pub fn rename(map: &mut Json, index: i64, name: &str) -> Outcome<()> {
   object(map, index)?;
   check_name(map, name, usize::try_from(index).ok())?;
   object_mut(map, index)?.set("name", name);
   Ok(())
}

/// Moves an object to another cell.
pub fn shift(map: &mut Json, index: i64, x: i64, y: i64) -> Outcome<()> {
   object_mut(map, index)?.set("at", Json::array([x, y]));
   Ok(())
}

/// Removes an object, and gives the names of the ones after it: their local IDs went down by one.
pub fn remove(map: &mut Json, index: i64) -> Outcome<Vec<String>> {
   object_mut(map, index)?;
   let listed = map.list_or_new("objects");
   listed.remove(index as usize);
   let moved = listed[index as usize..].iter();
   let moved = moved
      .map(|object| super::shown_plainly(object.get("name")))
      .collect();

   if listed.is_empty() {
      map.remove("objects");
   }

   Ok(moved)
}

// -- objects and pages alike ------------------------------------------------------------------------------------------

/// An object, or one of its pages.
pub fn target(map: &Json, index: i64, page: Option<i64>) -> Outcome<&Json> {
   let Some(page) = page else {
      return object(map, index);
   };
   let found = usize::try_from(page).ok();
   let found = pages(map, index)?.get(found.unwrap_or(usize::MAX));

   match found.filter(|page| page.as_object().is_some()) {
      Some(found) => Ok(found),
      None => refuse!("object {index} has no page {page}"),
   }
}

fn target_mut(map: &mut Json, index: i64, page: Option<i64>) -> Outcome<&mut Json> {
   target(map, index, page)?;
   let object = object_mut(map, index)?;
   Ok(match page {
      Some(page) => &mut object.list_or_new("pages")[page as usize],
      None => object,
   })
}

/// A move route to set; what is left out stays, or is as a new route has it.
#[derive(Clone, Debug, Default)]
pub struct RouteChange {
   /// The steps.
   pub steps: Vec<String>,
   /// Whether it starts over at its end.
   pub repeats: Option<bool>,
   /// Whether steps that are blocked are skipped.
   pub skips: Option<bool>,
}

/// Gives an object or a page a move route, which makes its movement custom; or takes the route off, and with it a
/// custom movement.
pub fn set_route(map: &mut Json, index: i64, page: Option<i64>, route: Option<&RouteChange>) -> Outcome<()> {
   let target = target_mut(map, index, page)?;
   let Some(route) = route else {
      target.remove("route");

      if target.text("movement") == Some(CUSTOM) {
         target.remove("movement");
      }

      if page.is_none() {
         tidy(target);
      }

      return Ok(());
   };
   let old = target.get("route").cloned().unwrap_or_default();
   let kept = |field: &str, given: Option<bool>, default: bool| match given {
      Some(given) => given.into(),
      None => old.get(field).cloned().unwrap_or(default.into()),
   };
   let new = Json::object([
      (
         "steps",
         Json::array(route_steps(&Json::array(route.steps.iter().cloned()))?),
      ),
      ("repeat", kept("repeat", route.repeats, true)),
      ("skip", kept("skip", route.skips, false)),
   ]);
   target.set("route", checked("route", &new)?);
   target.set("movement", CUSTOM);

   match page {
      None => tidy(target),
      Some(_) => pages::tidy(target),
   }

   Ok(())
}

/// Turns a movement option of an object or a page on or off, or takes it off: then it is as it is by itself.
pub fn set_option(
   map: &mut Json,
   index: i64,
   page: Option<i64>,
   option: &str,
   value: Option<bool>,
) -> Outcome<()> {
   if !OPTIONS.iter().any(|(known, _)| *known == option) {
      refuse!(
         "no option {} (options: {})",
         repr_text(option),
         OPTIONS.map(|(known, _)| known).join(", ")
      );
   }

   let target = target_mut(map, index, page)?;
   let old = target.get("options").filter(|old| old.as_object().is_some());
   let mut options = old.cloned().unwrap_or(Json::object([]));

   match value {
      Some(value) => options.set(option, value),
      None => {
         options.remove(option);
      }
   }

   target.set("options", options);

   if page.is_none() {
      tidy(target);
   }

   Ok(())
}

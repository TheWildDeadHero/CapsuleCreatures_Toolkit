//! Locations: the named places maps belong to, their name banners and previews, and the transition of warps that name
//! none. The functions that take a manifest change it in place, inside a step of its document. What is allowed is
//! decided by the location compiler, which [`check`] runs on the open documents.

mod changes;
mod importing;

use std::path::PathBuf;
use std::rc::Rc;

pub use changes::{
   Fields, add, add_sequence, add_style, remove, remove_sequence, remove_style, rename, rename_style, set,
   set_of_map, set_preview, set_sequence, set_style, set_transition,
};
pub use importing::import;

use super::shown_plainly;
use crate::compilers::location_compiler::{
   self, DEFAULT_FRAMES, DEFAULT_SLIDE, LocationSource, STYLE_COLORS,
};
pub use crate::compilers::location_compiler::{DEFAULT_TRANSITION, PREVIEW_RULES};
use crate::compilers::text_encoder::default_page;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, plain, repr, repr_text};
use crate::refuse;
use crate::worlds::{Diagnostic, Severity, World};

/// Keys of the world manifest.
const STYLES: &str = "banner_styles";
const LOCATIONS: &str = "locations";

/// The key of a map's location.
const LOCATION: &str = "location";

/// What a broken entry reads as.
const BROKEN: &str = "?";

/// The world's list of encounter conditions.
const CONDITIONS: &str = "encounter_conditions";

// -- reading ----------------------------------------------------------------------------------------------------------

/// The transition of the world's warps that name none.
pub fn transition(world: &Json) -> &str {
   world.text("transition").unwrap_or(DEFAULT_TRANSITION)
}

/// The world's banner styles by their names.
pub fn styles(world: &Json) -> impl Iterator<Item = (&String, &Json)> {
   section(world, STYLES).into_iter().flatten()
}

/// A banner style; nothing when there is none.
pub fn style<'a>(world: &'a Json, name: &str) -> Option<&'a Json> {
   section(world, STYLES)?.get(name)
}

/// The world's locations by their keys.
pub fn locations(world: &Json) -> impl Iterator<Item = (&String, &Json)> {
   section(world, LOCATIONS).into_iter().flatten()
}

fn section<'a>(world: &'a Json, key: &str) -> Option<&'a JsonObject> {
   world.get(key)?.as_object()
}

/// Names in a message; "none" without any.
fn listed<'a>(names: impl Iterator<Item = &'a String>) -> String {
   let names: Vec<&str> = names.map(String::as_str).collect();
   match names.is_empty() {
      true => "none".to_string(),
      false => names.join(", "),
   }
}

/// A location by its key.
pub fn location<'a>(world: &'a Json, key: &str) -> Outcome<&'a Json> {
   let found = section(world, LOCATIONS).and_then(|locations| locations.get(key));

   match found.filter(|location| location.as_object().is_some()) {
      Some(location) => Ok(location),
      None => refuse!(
         "no location {} (locations: {})",
         repr_text(key),
         listed(locations(world).map(|(key, _)| key))
      ),
   }
}

/// The preview entries of a location; none when it is unknown.
pub fn sequences<'a>(world: &'a Json, key: &str) -> &'a [Json] {
   let preview = location(world, key)
      .ok()
      .and_then(|location| location.get("preview"));
   preview.map_or(&[], |preview| preview.entries("sequences"))
}

/// A map's location.
pub fn of_map(map: &Json) -> Option<&str> {
   map.text(LOCATION)
}

/// The maps of a location.
pub fn maps_of(world: &World, key: &str) -> Vec<String> {
   let mut maps = world.map_names();
   maps.retain(|map| world.map_head(map).location.as_ref().and_then(Json::as_text) == Some(key));
   maps
}

/// The names of the world's encounter conditions; one can be an object with a name.
fn conditions(world: &Json) -> Vec<String> {
   let name = |condition: &Json| match condition {
      Json::Text(name) => Some(name.clone()),
      Json::Object(_) => Some(shown_plainly(condition.get("name"))),
      _ => None,
   };
   world.entries(CONDITIONS).iter().filter_map(name).collect()
}

/// The conditions of a preview entry: a list, or one name.
pub fn conditions_of(entry: &Json) -> Vec<String> {
   match entry.get("when") {
      Some(Json::Text(name)) if !name.is_empty() => vec![name.clone()],
      Some(Json::Array(names)) => names.iter().map(plain).collect(),
      _ => Vec::new(),
   }
}

/// A banner style in one line.
pub fn describe_style(style: &Json) -> String {
   if style.as_object().is_none() {
      return BROKEN.to_string();
   }

   let look = match style.get("frame") {
      Some(frame) => format!("frame {}", plain(frame)),
      None => "plain box".to_string(),
   };
   let color = |shown: &str| {
      let (key, default) = STYLE_COLORS
         .into_iter()
         .find(|(key, _)| *key == shown)
         .expect("a color of a style");
      let color = style.get(key).map_or(default.to_string(), plain);
      format!("{key} {color}")
   };
   let frames = style.get("frames").map_or(DEFAULT_FRAMES.to_string(), plain);
   let slide = style.get("slide").map_or(DEFAULT_SLIDE.to_string(), plain);
   format!(
      "{look}; {}, {}; {frames} frames, slide {slide}",
      color("ink"),
      color("fill")
   )
}

/// A preview entry in one line.
pub fn describe_entry(entry: &Json) -> String {
   let sequence = entry.get("sequence").map_or(BROKEN.to_string(), plain);
   let conditions = conditions_of(entry);
   match conditions.is_empty() {
      true => sequence,
      false => format!("{sequence} when {}", conditions.join(" and ")),
   }
}

/// A location in one line.
pub fn describe(location: &Json) -> String {
   if location.as_object().is_none() {
      return BROKEN.to_string();
   }

   let mut parts = vec![location.get("name").map_or(repr_text(BROKEN), repr)];
   parts.push(match location.get("banner") {
      Some(banner) => format!("banner {}", plain(banner)),
      None => "no banner".to_string(),
   });

   if let Some(preview) = location
      .get("preview")
      .filter(|preview| preview.as_object().is_some())
   {
      let shows = preview.get("show").map_or(PREVIEW_RULES[0].to_string(), plain);
      let count = preview.entries("sequences").len();
      parts.push(format!("preview ({shows}, {count} sequence(s))"));
   }

   parts.join("; ")
}

// -- checks -----------------------------------------------------------------------------------------------------------

/// Whether a refusal is about a banner's times: those are told with the area in front.
fn is_about_times(message: &str) -> bool {
   message.starts_with("banner style ") && (message.contains("' frames: ") || message.contains("' slide: "))
}

/// Checks the world's locations by the compiler's rules.
pub fn check(world: &World) -> Outcome<()> {
   let map = |name: String| {
      let mut map = Json::object([]);

      if let Some(location) = world.map_head(&name).location {
         map.set(LOCATION, location);
      }

      (name, (PathBuf::new(), Rc::new(map)))
   };
   let maps = world.map_names().into_iter().map(map).collect();
   let file = world.file().data();
   let checked = location_compiler::compile(&LocationSource {
      world: &file,
      folder: world.file().folder(),
      maps: &maps,
      conditions: &conditions(&file),
      code_page: &*default_page()?,
      field: None,
   });
   checked
      .map(|_| ())
      .map_err(|refused| match is_about_times(refused.message()) {
         true => StudioError::new(format!("locations: {}", refused.message())),
         false => refused,
      })
}

/// What is wrong with the world's locations; also the ones no map is in, and maps that are in none.
pub fn diagnostics(world: &World, map: Option<&str>) -> Outcome<Vec<Diagnostic>> {
   let mut found = Vec::new();

   if let Err(refused) = check(world) {
      found.push(Diagnostic {
         map: map.map(str::to_string),
         ..Diagnostic::new(Severity::Error, refused.message())
      });
   }

   let file = world.file().data();
   let maps = world.map_names();

   if map.is_none() {
      let used: Vec<Json> = maps
         .iter()
         .filter_map(|map| world.map_head(map).location)
         .collect();

      for (key, _) in locations(&file) {
         if !used.iter().any(|used| used.as_text() == Some(key)) {
            let message = format!("location {} has no maps", repr_text(key));
            found.push(Diagnostic::new(Severity::Info, &message));
         }
      }
   }

   if locations(&file).next().is_some() {
      let maps = map.map_or(maps, |map| vec![map.to_string()]);

      for map in maps {
         if world.map_head(&map).location.is_none() {
            let message = format!("map {map}: in no location (no banner or preview on entering it)");
            found.push(Diagnostic::on_map(Severity::Info, &message, &map, None));
         }
      }
   }

   Ok(found)
}

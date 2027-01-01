//! Changes of the world's locations, banner styles and previews.

use super::*;
use crate::compilers::colors::Color5;
use crate::compilers::event_compiler::TRANSITIONS;
use crate::compilers::location_compiler::{
   MAX_BANNER_FRAMES, MAX_BANNER_SLIDE, MAX_LOCATIONS, MAX_NAME, MAX_PREVIEWS, MAX_STYLES,
};
use crate::map_contents::stored_path;
use crate::python_text::stripped;
use crate::worlds::regions;

/// Fields with their new values; nothing takes a field off.
pub type Fields<'a> = [(&'a str, Option<Json>)];

fn check_key(key: &str, what: &str) -> Outcome<()> {
   if stripped(key).is_empty() {
      refuse!("a {what} needs a key");
   }

   Ok(())
}

fn check_name(name: &str) -> Outcome<()> {
   if stripped(name).is_empty() {
      refuse!("a location needs a name (the banner's text)");
   }

   let count = name.chars().count();

   if count > MAX_NAME {
      refuse!(
         "{} is {count} characters; a banner fits {MAX_NAME}",
         repr_text(name)
      );
   }

   Ok(())
}

/// Puts an entry under a new key in the same place.
fn rename_key(world: &mut Json, section: &str, old: &str, new: &str) {
   let Some(entries) = world.get(section).and_then(Json::as_object) else {
      return;
   };
   let renamed = entries.iter().map(|(key, value)| {
      let key = if key == old { new } else { key.as_str() };
      (key.to_string(), value.clone())
   });
   let renamed = Json::Object(renamed.collect());
   world.set(section, renamed);
}

/// Takes an entry out of a section, and the section with its last one.
fn drop_entry(world: &mut Json, section: &str, key: &str) {
   let entries = world.object_or_new(section);
   entries.remove(key);

   if entries.as_object().is_none_or(|entries| entries.is_empty()) {
      world.remove(section);
   }
}

/// Sets the transition of warps that name none; nothing: the default.
pub fn set_transition(world: &mut Json, name: Option<&str>) -> Outcome<()> {
   match name {
      None => {
         world.remove("transition");
      }
      Some(name) if TRANSITIONS.contains(&name) => world.set("transition", name),
      Some(_) => refuse!("transition is one of {}", TRANSITIONS.join(", ")),
   }

   Ok(())
}

// -- banner styles ----------------------------------------------------------------------------------------------------

/// A style field's value as it is stored.
fn style_value(world: &World, field: &str, value: &Json) -> Outcome<Json> {
   let is_within = |highest: i64| {
      value
         .as_integer()
         .is_some_and(|value| (1..=highest).contains(&value))
   };

   match field {
      "frame" => match value.as_text().filter(|path| !path.is_empty()) {
         Some(path) => Ok(stored_path(world, path).into()),
         None => refuse!("frame is a 24x24 PNG"),
      },
      "frames" if !is_within(MAX_BANNER_FRAMES) => {
         refuse!("frames (how long the banner stays) is 1-{MAX_BANNER_FRAMES}")
      }
      "slide" if !is_within(MAX_BANNER_SLIDE) => {
         refuse!("slide (frames to slide in) is 1-{MAX_BANNER_SLIDE}")
      }
      "frames" | "slide" => Ok(value.clone()),
      color => match value.as_text() {
         Some(text) if Color5::parse(Some(value), "").is_ok() => Ok(text.to_lowercase().into()),
         _ => refuse!("{color} is a #rrggbb color, got {}", repr(value)),
      },
   }
}

fn set_style_fields(world: &World, style: &mut Json, fields: &Fields) -> Outcome<()> {
   for (field, value) in fields {
      match value {
         None => {
            style.remove(field);
         }
         Some(value) => style.set(field, style_value(world, field, value)?),
      }
   }

   Ok(())
}

/// Adds a banner style.
pub fn add_style(world: &World, name: &str, fields: &Fields) -> Outcome<()> {
   check_key(name, "banner style")?;
   world.file().edit("Add banner style", |data| {
      if style(data, name).is_some() {
         refuse!("there is a banner style {} already", repr_text(name));
      }

      if styles(data).count() >= MAX_STYLES {
         refuse!("a world has up to {MAX_STYLES} banner styles");
      }

      let mut style = Json::object([]);
      set_style_fields(world, &mut style, fields)?;
      data.object_or_new(STYLES).set(name, style);
      Ok(())
   })
}

/// Changes fields of a banner style.
pub fn set_style(world: &World, name: &str, fields: &Fields) -> Outcome<()> {
   world.file().edit("Change banner style", |data| {
      if style(data, name).is_none_or(|style| style.as_object().is_none()) {
         refuse!("no banner style {}", repr_text(name));
      }

      set_style_fields(world, data.object_or_new(STYLES).object_or_new(name), fields)
   })
}

/// Renames a banner style; the locations that use it follow.
pub fn rename_style(world: &mut Json, old: &str, new: &str) -> Outcome<()> {
   if style(world, old).is_none() {
      refuse!("no banner style {}", repr_text(old));
   }

   check_key(new, "banner style")?;

   if style(world, new).is_some() {
      refuse!("there is a banner style {} already", repr_text(new));
   }

   rename_key(world, STYLES, old, new);
   let users: Vec<String> = users_of(world, old);

   for key in users {
      world
         .object_or_new(LOCATIONS)
         .object_or_new(&key)
         .set("banner", new);
   }

   Ok(())
}

/// The locations that use a banner style.
fn users_of(world: &Json, style: &str) -> Vec<String> {
   let users = locations(world).filter(|(_, location)| location.text("banner") == Some(style));
   users.map(|(key, _)| key.clone()).collect()
}

/// Removes a banner style no location uses.
pub fn remove_style(world: &mut Json, name: &str) -> Outcome<()> {
   if style(world, name).is_none() {
      refuse!("no banner style {}", repr_text(name));
   }

   let users = users_of(world, name);

   if !users.is_empty() {
      refuse!(
         "banner style {} is used by {}; give them another first",
         repr_text(name),
         users.join(", ")
      );
   }

   drop_entry(world, STYLES, name);
   Ok(())
}

// -- locations --------------------------------------------------------------------------------------------------------

fn check_banner(world: &Json, banner: &str) -> Outcome<()> {
   if style(world, banner).is_none() {
      refuse!(
         "no banner style {} (styles: {})",
         repr_text(banner),
         listed(styles(world).map(|(name, _)| name))
      );
   }

   Ok(())
}

fn location_mut<'a>(world: &'a mut Json, key: &str) -> Outcome<&'a mut Json> {
   location(world, key)?;
   Ok(world.object_or_new(LOCATIONS).object_or_new(key))
}

/// Adds a location with its banner's text and style.
pub fn add(world: &mut Json, key: &str, name: &str, banner: Option<&str>) -> Outcome<()> {
   check_key(key, LOCATION)?;

   if locations(world).any(|(known, _)| known == key) {
      refuse!("there is a location {} already", repr_text(key));
   }

   if locations(world).count() >= MAX_LOCATIONS {
      refuse!("a world has up to {MAX_LOCATIONS} locations");
   }

   check_name(name)?;
   let mut location = Json::object([("name", name.into())]);

   if let Some(banner) = banner {
      check_banner(world, banner)?;
      location.set("banner", banner);
   }

   world.object_or_new(LOCATIONS).set(key, location);
   Ok(())
}

/// Changes a location's text, or its banner: another style, or none.
pub fn set(world: &mut Json, key: &str, name: Option<&str>, banner: Option<Option<&str>>) -> Outcome<()> {
   location(world, key)?;

   if let Some(name) = name {
      check_name(name)?;
      location_mut(world, key)?.set("name", name);
   }

   match banner {
      None => {}
      Some(None) => {
         location_mut(world, key)?.remove("banner");
      }
      Some(Some(banner)) => {
         check_banner(world, banner)?;
         location_mut(world, key)?.set("banner", banner);
      }
   }

   Ok(())
}

/// Renames a location; the maps in it follow, each as a step of its own.
pub fn rename(world: &World, old: &str, new: &str) -> Outcome<()> {
   const LABEL: &str = "Rename location";
   let is_known = |key: &str| locations(&world.file().data()).any(|(known, _)| known == key);

   if !is_known(old) {
      refuse!("no location {}", repr_text(old));
   }

   check_key(new, LOCATION)?;

   if is_known(new) {
      refuse!("there is a location {} already", repr_text(new));
   }

   let maps = maps_of(world, old);
   world.file().edit(LABEL, |world| {
      rename_key(world, LOCATIONS, old, new);
      regions::rename_in_rules(world, &[LOCATION], old, new);
      Ok(())
   })?;

   for map in maps {
      world.map(&map)?.edit(LABEL, |map| {
         map.set(LOCATION, new);
         Ok(())
      })?;
   }

   Ok(())
}

/// Removes a location, and gives the maps that were in it: they are in none now. Each is a step of its own.
pub fn remove(world: &World, key: &str) -> Outcome<Vec<String>> {
   const LABEL: &str = "Remove location";
   location(&world.file().data(), key)?;
   let levels = regions::rule_users(&world.file().data(), &[LOCATION], key);

   if !levels.is_empty() {
      refuse!(
         "location {} is named by {}: clear those rules first",
         repr_text(key),
         levels.join(", ")
      );
   }

   let maps = maps_of(world, key);
   world.file().edit(LABEL, |world| {
      drop_entry(world, LOCATIONS, key);
      Ok(())
   })?;

   for map in &maps {
      world.map(map)?.edit(LABEL, |map| {
         map.remove(LOCATION);
         Ok(())
      })?;
   }

   Ok(maps)
}

/// Puts a map into a location, or into none, as a step of the map.
pub fn set_of_map(world: &World, map: &str, key: Option<&str>) -> Outcome<()> {
   if let Some(key) = key {
      location(&world.file().data(), key)?;
   }

   world.map(map)?.edit("Set location", |map| {
      match key {
         Some(key) => map.set(LOCATION, key),
         None => {
            map.remove(LOCATION);
         }
      }

      Ok(())
   })
}

// -- previews ---------------------------------------------------------------------------------------------------------

/// The conditions to store; nothing for none.
fn checked_conditions(world: &Json, when: &[String]) -> Outcome<Option<Json>> {
   let known = conditions(world);

   if let Some(unknown) = when.iter().find(|name| !known.contains(name)) {
      refuse!(
         "no encounter condition {} (the world's: {})",
         repr_text(unknown),
         listed(known.iter())
      );
   }

   Ok((!when.is_empty()).then(|| Json::array(when.iter().cloned())))
}

/// Sets when a location's preview shows; nothing takes the preview off.
pub fn set_preview(world: &mut Json, key: &str, shows: Option<&str>) -> Outcome<()> {
   let location = location_mut(world, key)?;
   let Some(shows) = shows else {
      location.remove("preview");
      return Ok(());
   };

   if !PREVIEW_RULES.contains(&shows) {
      refuse!("a preview shows {}", PREVIEW_RULES.join(" or "));
   }

   let has_preview = location
      .get("preview")
      .is_some_and(|preview| preview.as_object().is_some());

   if !has_preview {
      location.set("preview", Json::object([("sequences", Json::Array(Vec::new()))]));
   }

   let preview = location.object_or_new("preview");

   // The first rule is the default: it is not written.
   if shows == PREVIEW_RULES[0] {
      preview.remove("show");
   } else {
      preview.set("show", shows);
   }

   Ok(())
}

/// Adds a sequence to a location's preview, and gives its place. The last one whose conditions all hold plays.
pub fn add_sequence(world: &World, key: &str, sequence: &str, when: &[String]) -> Outcome<usize> {
   world.file().edit("Add preview sequence", |data| {
      location(data, key)?;
      let count = sequences(data, key).len();

      if count >= MAX_PREVIEWS {
         refuse!("a preview has up to {MAX_PREVIEWS} sequences");
      }

      if sequence.is_empty() {
         refuse!("a preview entry needs a sequence file");
      }

      let when = checked_conditions(data, when)?;
      let mut entry = Json::object([]);

      if let Some(when) = when {
         entry.set("when", when);
      }

      entry.set("sequence", stored_path(world, sequence));
      let preview = location_mut(data, key)?.object_or_new("preview");
      preview.list_or_new("sequences").push(entry);
      Ok(count)
   })
}

fn sequence_place(world: &Json, key: &str, index: i64) -> Outcome<usize> {
   location(world, key)?;
   let count = sequences(world, key).len();

   match usize::try_from(index).ok().filter(|index| *index < count) {
      Some(index) => Ok(index),
      None => refuse!("location {} has no preview entry {index}", repr_text(key)),
   }
}

/// Changes a preview entry's sequence or its conditions.
pub fn set_sequence(
   world: &World,
   key: &str,
   index: i64,
   sequence: Option<&str>,
   when: Option<&[String]>,
) -> Outcome<()> {
   world.file().edit("Change preview sequence", |data| {
      let index = sequence_place(data, key, index)?;
      let when = when.map(|when| checked_conditions(data, when)).transpose()?;
      let preview = location_mut(data, key)?.object_or_new("preview");
      let entry = &mut preview.list_or_new("sequences")[index];

      if let Some(sequence) = sequence {
         entry.set("sequence", stored_path(world, sequence));
      }

      match when {
         None => {}
         Some(None) => {
            entry.remove("when");
         }
         Some(Some(when)) => entry.set("when", when),
      }

      Ok(())
   })
}

/// Removes a preview entry; the preview goes with its last one.
pub fn remove_sequence(world: &mut Json, key: &str, index: i64) -> Outcome<()> {
   let index = sequence_place(world, key, index)?;
   let location = location_mut(world, key)?;
   let sequences = location.object_or_new("preview").list_or_new("sequences");
   sequences.remove(index);

   if sequences.is_empty() {
      location.remove("preview");
   }

   Ok(())
}

//! A tileset's tile animations, and the targets one animation's frames are shown on. Functions that change a tileset
//! belong inside its document's edit().

use super::format::{MAX_TILES, METATILE_TILES};
use super::tileset_place::{is_fixed, whole};
use super::tilesets::{self, METATILE_SIDE};
use crate::compilers::PixelImage;
use crate::compilers::colors::Color5;
use crate::compilers::tile::{TILE_BYTES, TILE_SIZE};
use crate::compilers::tileset::{Palette, TileAnimation, Tileset};
use crate::compilers::tileset_compiler::{
   ANIMATION_KEYS, DEFAULT_ANIMATION_PERIOD, FIXED_ANIMATION_KEYS, FIXED_TARGET_KEYS, MAX_ANIMATION_FRAMES,
   MAX_ANIMATION_PERIOD, MAX_ANIMATION_TARGETS, MAX_ANIMATION_TILES, ON_SHIFT, TARGET_KEYS,
};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, repr};
use crate::refuse;

/// What a map shift does to an animation that says nothing.
pub const DEFAULT_ON_SHIFT: &str = "keep";

/// Bytes of an animation's record in ROM.
const ANIMATION_BYTES: usize = 12;

/// Bytes of a further target's record in ROM.
const TARGET_BYTES: usize = 4;

/// Key of a target's first tile: a "sheet:index", or in a fixed tileset a tile counted from its place.
pub fn first_key(tileset: &Json) -> &'static str {
   if is_fixed(tileset) { "at" } else { "tiles" }
}

/// A tileset's animations.
pub fn of(tileset: &Json) -> &[Json] {
   tileset.entries("animations")
}

/// An animation's targets; none in the form with one target, which is the animation's own tile.
pub fn targets(animation: &Json) -> &[Json] {
   animation.entries("targets")
}

/// The display frames each of an animation's frames is shown.
pub fn period(animation: &Json) -> i64 {
   animation.integer("period").unwrap_or(DEFAULT_ANIMATION_PERIOD)
}

fn animation(tileset: &Json, index: usize) -> Outcome<&Json> {
   of(tileset).get(index).ok_or_else(|| missing(index))
}

fn missing(index: usize) -> StudioError {
   StudioError::new(format!("no animation {index}"))
}

/// Refuses keys an entry does not take.
fn check_keys(entry: &Json, allowed: &[&str], what: &str) -> Outcome<()> {
   let keys = entry.as_object().into_iter().flat_map(JsonObject::keys);
   let mut unknown: Vec<&str> = keys
      .map(String::as_str)
      .filter(|key| !allowed.contains(key))
      .collect();

   if !unknown.is_empty() {
      let mut known = allowed.to_vec();
      unknown.sort_unstable();
      known.sort_unstable();
      refuse!(
         "{what} has no {} (keys: {})",
         unknown.join(", "),
         known.join(", ")
      );
   }

   Ok(())
}

/// Refuses an animation with values out of range; the compiler checks its sheets and frame counts.
fn check_animation(tileset: &Json, animation: &Json) -> Outcome<()> {
   let allowed = if is_fixed(tileset) {
      FIXED_ANIMATION_KEYS
   } else {
      ANIMATION_KEYS
   };
   check_keys(animation, allowed, "an animation of this tileset")?;
   let or = |key: &str, missing: i64| animation.get(key).cloned().unwrap_or(missing.into());
   let period = whole(
      Some(&or("period", DEFAULT_ANIMATION_PERIOD)),
      1,
      MAX_ANIMATION_PERIOD,
      "period",
   )?;
   whole(Some(&or("count", 1)), 1, MAX_ANIMATION_TILES, "count")?;

   if let Some(phase) = animation.given("phase") {
      whole(Some(phase), 0, period - 1, "phase (frames into the period)")?;
   }

   if let Some(first) = animation.get("at") {
      whole(
         Some(first),
         0,
         MAX_TILES as i64 - 1,
         "at (first tile, counted from the placement's)",
      )?;
   }

   if animation
      .get("from_sheet")
      .is_some_and(|flag| flag.as_bool().is_none())
   {
      refuse!("from_sheet is true or false");
   }

   let is_word = |value: &Json| {
      value
         .as_text()
         .is_some_and(|text| ON_SHIFT.iter().any(|(word, _)| *word == text))
   };

   if !animation.get("on_shift").is_none_or(is_word) {
      refuse!("on_shift is one of {}", ON_SHIFT.map(|(word, _)| word).join(", "));
   }

   if let Some(frames) = animation.given("frames") {
      let known = tilesets::names(tileset, "sheets");

      if !frames.as_text().is_some_and(|name| known.contains(&name)) {
         refuse!("frames names a sheet of this tileset, not {}", repr(frames));
      }
   }

   Ok(())
}

/// Adds an animation with its name, its frame sheet and other fields; gives its index.
pub fn add(tileset: &mut Json, name: &str, frames: &str, fields: &[(&str, Json)]) -> Outcome<usize> {
   let mut animation = Json::object([("name", name.into()), ("frames", frames.into())]);

   for (key, value) in fields.iter().filter(|(_, value)| !value.is_null()) {
      animation.set(key, value.clone());
   }

   if !animation.has(first_key(tileset)) {
      if !is_fixed(tileset) {
         refuse!("an animation names its first tile (\"tiles\": \"sheet:index\")");
      }

      animation.set("at", 0);
   }

   check_animation(tileset, &animation)?;
   let all = tileset.list_or_new("animations");
   all.push(animation);
   Ok(all.len() - 1)
}

/// Changes an animation's fields; null removes one, so its default counts. Defaults are left out.
pub fn set(tileset: &mut Json, index: usize, fields: &[(&str, Json)]) -> Outcome<()> {
   let mut changed = animation(tileset, index)?.clone();

   for (key, value) in fields {
      if value.is_null() {
         changed.remove(key);
      } else {
         changed.set(key, value.clone());
      }
   }

   if changed.get("from_sheet").and_then(Json::as_bool) == Some(false) {
      changed.remove("from_sheet");
   }

   if changed.text("on_shift") == Some(DEFAULT_ON_SHIFT) {
      changed.remove("on_shift");
   }

   check_animation(tileset, &changed)?;
   tileset.list_or_new("animations")[index] = changed;
   Ok(())
}

/// Removes an animation.
pub fn remove(tileset: &mut Json, index: usize) -> Outcome<()> {
   animation(tileset, index)?;
   let all = tileset.list_or_new("animations");
   all.remove(index);

   if all.is_empty() {
      tileset.remove("animations");
   }

   Ok(())
}

// -- targets ---------------------------------------------------------------------------------------------------------

/// Refuses targets with values out of range; the compiler checks offsets against the frames, and overlaps.
fn check_targets(tileset: &Json, animation: &Json, items: &[Json]) -> Outcome<()> {
   let most = MAX_ANIMATION_TARGETS + 1;

   if items.is_empty() || items.len() > most {
      refuse!("an animation has 1-{most} targets");
   }

   let allowed = if is_fixed(tileset) {
      FIXED_TARGET_KEYS
   } else {
      TARGET_KEYS
   };

   for (k, target) in items.iter().enumerate() {
      check_keys(target, allowed, &format!("target {k}"))?;

      if !target.has(first_key(tileset)) {
         refuse!("target {k} names its first tile ('{}')", first_key(tileset));
      }

      if let Some(offset) = target.get("offset") {
         let what = format!("target {k} offset (a frame index)");
         whole(Some(offset), 0, MAX_ANIMATION_FRAMES as i64 - 1, &what)?;
      }

      if let Some(phase) = target.given("phase") {
         let what = format!("target {k} phase (frames into the period)");
         whole(Some(phase), 0, period(animation) - 1, &what)?;
      }
   }

   Ok(())
}

/// Gives an animation its targets, without what says nothing; its own tile and phase go.
pub fn set_targets(tileset: &mut Json, index: usize, items: &[Json]) -> Outcome<()> {
   let mut changed = animation(tileset, index)?.clone();
   let is_told = |key: &str, value: &Json| {
      let is_no_offset = key == "offset" && matches!(value, Json::Integer(0) | Json::Bool(false));
      !value.is_null() && !is_no_offset
   };
   let clean: Vec<Json> = items
      .iter()
      .map(|target| {
         let told = target.as_object().into_iter().flatten();
         let told = told.filter(|(key, value)| is_told(key, value));
         Json::Object(told.map(|(key, value)| (key.clone(), value.clone())).collect())
      })
      .collect();

   check_targets(tileset, &changed, &clean)?;
   changed.remove(first_key(tileset));
   changed.remove("phase");
   changed.set("targets", clean);
   check_animation(tileset, &changed)?;
   tileset.list_or_new("animations")[index] = changed;
   Ok(())
}

/// Turns an animation with its own tile into the form with a list of targets.
pub fn use_targets(tileset: &mut Json, index: usize) -> Outcome<()> {
   let own = animation(tileset, index)?;

   if targets(own).is_empty() {
      set_targets(tileset, index, &targets_or_own(tileset, own))?;
   }

   Ok(())
}

/// Returns to the form with one target: the first one's tile and phase become the animation's.
pub fn use_one_target(tileset: &mut Json, index: usize) -> Outcome<()> {
   let mut changed = animation(tileset, index)?.clone();
   let Some(first) = targets(&changed).first().cloned() else {
      return Ok(());
   };

   if first.integer("offset").unwrap_or(0) != 0 {
      refuse!("the first target shows the frames from another offset; keep the targets form");
   }

   let key = first_key(tileset);
   changed.remove("targets");
   changed.set(key, first.get(key).cloned().unwrap_or_default());

   if let Some(phase) = first.given("phase") {
      changed.set("phase", phase.clone());
   }

   check_animation(tileset, &changed)?;
   tileset.list_or_new("animations")[index] = changed;
   Ok(())
}

/// The targets of an animation; one with its own tile has that as its only target.
pub fn targets_or_own(tileset: &Json, animation: &Json) -> Vec<Json> {
   if !targets(animation).is_empty() {
      return targets(animation).to_vec();
   }

   let key = first_key(tileset);
   let missing = if is_fixed(tileset) { 0.into() } else { Json::Null };
   let mut own = Json::object([(key, animation.get(key).cloned().unwrap_or(missing))]);

   if let Some(phase) = animation.given("phase") {
      own.set("phase", phase.clone());
   }

   vec![own]
}

/// Adds a target with its first tile, the frame it shows while the first target shows frame 0, and the display
/// frames into the period at map entry (none: the animation's). Gives its index.
pub fn add_target(
   tileset: &mut Json,
   index: usize,
   first: Json,
   offset: i64,
   phase: Option<i64>,
) -> Outcome<usize> {
   let own = targets_or_own(tileset, animation(tileset, index)?);

   // The tile the animation has is checked before the new one.
   if targets(animation(tileset, index)?).is_empty() {
      set_targets(tileset, index, &own)?;
   }

   let mut items = own;
   items.push(Json::object([
      (first_key(tileset), first),
      ("offset", offset.into()),
      ("phase", phase.into()),
   ]));
   set_targets(tileset, index, &items)?;
   Ok(items.len() - 1)
}

/// Changes a target's fields; null removes its phase, so the animation's counts.
pub fn set_target(tileset: &mut Json, index: usize, target: usize, fields: &[(&str, Json)]) -> Outcome<()> {
   let mut items = targets(animation(tileset, index)?).to_vec();
   let Some(changed) = items.get_mut(target) else {
      refuse!("no target {target}");
   };

   for (key, value) in fields {
      changed.set(key, value.clone());
   }

   set_targets(tileset, index, &items)
}

/// Removes a target. The last one left becomes the animation's own tile when its offset is 0.
pub fn remove_target(tileset: &mut Json, index: usize, target: usize) -> Outcome<()> {
   let mut items = targets(animation(tileset, index)?).to_vec();

   if items.len() == 1 {
      refuse!("an animation keeps one target");
   }

   if target >= items.len() {
      refuse!("no target {target}");
   }

   items.remove(target);
   set_targets(tileset, index, &items)?;

   if items.len() == 1 && items[0].integer("offset").unwrap_or(0) == 0 {
      use_one_target(tileset, index)?;
   }

   Ok(())
}

// -- compiled animations ---------------------------------------------------------------------------------------------

/// The frame each target shows on a display frame, counted from map entry; indices into the compiled frames.
pub fn frames_at(animation: &TileAnimation, time: i64) -> Vec<usize> {
   let own = animation
      .targets
      .first()
      .and_then(|target| target.phase)
      .unwrap_or(0);
   let count = animation.frames.len() as i64;
   let frame = |(k, target): (usize, &crate::compilers::tileset::AnimationTarget)| {
      let phase = if k == 0 { own } else { target.phase.unwrap_or(own) };
      let shown = (time + phase).div_euclid(animation.period) + target.offset as i64;
      shown.rem_euclid(count) as usize
   };
   animation.targets.iter().enumerate().map(frame).collect()
}

/// A frame's tiles as a picture: a square when there are four (a metatile's), else a row.
pub fn frame_picture(animation: &TileAnimation, frame: usize, colors: &Palette) -> PixelImage {
   let tiles = animation.frames.get(frame).map_or(&[][..], Vec::as_slice);
   let across = if tiles.len() == METATILE_TILES {
      METATILE_SIDE
   } else {
      tiles.len().max(1)
   };
   let mut image = PixelImage::new(across * TILE_SIZE, tiles.len().div_ceil(across) * TILE_SIZE);

   for (i, tile) in tiles.iter().enumerate() {
      let (left, top) = (i % across * TILE_SIZE, i / across * TILE_SIZE);

      for (at, &pixel) in tile.0.iter().enumerate().filter(|(_, pixel)| **pixel != 0) {
         let color: Color5 = colors[usize::from(pixel) - 1];
         image.set(left + at % TILE_SIZE, top + at / TILE_SIZE, color.expanded());
      }
   }

   image
}

/// Bytes of ROM a tileset's further targets save, against an animation with frames of its own for each.
pub fn bytes_saved(tileset: &Tileset) -> usize {
   let saved = |animation: &TileAnimation| {
      let frames = animation.frames.len() * animation.count * TILE_BYTES;
      animation.targets.len().saturating_sub(1) * (frames + ANIMATION_BYTES - TARGET_BYTES)
   };
   tileset.animations.iter().map(saved).sum()
}

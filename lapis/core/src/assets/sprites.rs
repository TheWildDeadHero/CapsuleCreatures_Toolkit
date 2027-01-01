//! Sprites: their frames, the steps of their animations and the images behind them.

use std::path::Path;

use super::manifest::{self, AssetFiles};
use super::palette_png::{self, file_problem};
use super::pictures;
use super::python_index;
use crate::compilers::assets::sprite::{CompiledSprite, MAX_FRAME_DURATION, OBJECT_SIZES};
use crate::compilers::tile::TILE_SIZE;
use crate::compilers::{IndexedImage, PixelImage};
use crate::engine;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr};
use crate::refuse;

/// Display frames of a new step.
pub const DEFAULT_DURATION: i64 = 8;
/// Display frames of a step whose animation does not say.
const DEFAULT_PERIOD: i64 = 8;
/// Most steps of an animation.
const MAX_STEPS: usize = 255;
/// Mirrors a step both ways.
pub const MAX_FLIP: i64 = 3;
/// Entries of the table of a walk's steps.
pub const STEP_ENTRIES: usize = 4;
/// The largest animation number in that table.
pub const MAX_TABLE_ENTRY: i64 = 255;
/// Where images of sprites are stored, below the manifest.
const FRAMES_FOLDER: &str = "frames";

/// A step of an animation, as the manifest says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
   /// The frame it shows.
   pub frame: Json,
   /// How many display frames it stays.
   pub duration: Json,
   /// How it is mirrored: 1 across, 2 down.
   pub flip: Json,
}

/// Display frames as milliseconds.
pub fn milliseconds(frames: i64) -> i64 {
   const CLOCK: i64 = 16_777_216;
   const FRAME_CYCLES: i64 = 280_896;
   const PER_SECOND: i64 = 1000;
   (frames * PER_SECOND * FRAME_CYCLES + CLOCK / 2).div_euclid(CLOCK)
}

/// The sizes a sprite can have, the smallest first.
pub fn sizes() -> Vec<(usize, usize)> {
   let mut sizes: Vec<(usize, usize)> = OBJECT_SIZES.iter().map(|&(w, h, ..)| (w, h)).collect();
   sizes.sort_by_key(|&(w, h)| (w * h, w, h));
   sizes
}

/// The smallest size a picture fits in; the largest when it fits in none.
pub fn smallest_size(w: usize, h: usize) -> (usize, usize) {
   const LARGEST: (usize, usize) = (64, 64);
   let fits = |size: &(usize, usize)| size.0 >= w && size.1 >= h;
   sizes().into_iter().find(fits).unwrap_or(LARGEST)
}

fn check_size(w: i64, h: i64) -> Outcome<(usize, usize)> {
   let known = sizes()
      .into_iter()
      .find(|&(own_w, own_h)| (own_w as i64, own_h as i64) == (w, h));
   known.ok_or_else(|| StudioError::new(format!("{w}x{h} is not a sprite size")))
}

/// Tiles one frame takes.
pub fn tiles_per_frame(asset: &Json) -> i64 {
   let tile = TILE_SIZE as i64;
   let side = |key| asset.integer(key).unwrap_or(tile).div_euclid(tile);
   side("width") * side("height")
}

/// The tiles a sprite takes, and how many it may take.
pub fn tile_budget(asset: &Json) -> (i64, i64) {
   let is_streamed = asset.get("stream").and_then(Json::as_bool) == Some(true);
   let frames = if is_streamed {
      1
   } else {
      asset.entries("frames").len() as i64
   };
   (tiles_per_frame(asset) * frames, engine::sprite_tiles_per_slot())
}

fn empty_animation() -> Json {
   Json::object([
      ("frames", Json::Array(Vec::new())),
      ("durations", Json::Array(Vec::new())),
   ])
}

/// Adds an empty sprite.
pub fn new_sprite(data: &mut Json, key: &str, w: i64, h: i64, place: Option<usize>) -> Outcome<()> {
   let (w, h) = check_size(w, h)?;
   let sprite = Json::object([
      ("key", key.into()),
      ("kind", "sprite".into()),
      ("width", w.into()),
      ("height", h.into()),
      ("palette", "auto".into()),
      ("frames", Json::Array(Vec::new())),
      ("animations", Json::Array(vec![empty_animation()])),
   ]);
   manifest::add(data, sprite, place)
}

/// An animation of a sprite, to change it. A sprite without one gets it.
pub fn animation(asset: &mut Json, number: i64) -> Outcome<&mut Json> {
   let animations = asset.list_or_new("animations");

   if animations.is_empty() {
      animations.push(empty_animation());
   }

   let place = python_index(number, animations.len()).ok_or_else(no_animation)?;
   Ok(&mut animations[place])
}

fn no_animation() -> StudioError {
   StudioError::new("list index out of range")
}

/// The steps of an animation. A sprite without animations shows its first frame.
pub fn steps(asset: &Json, number: i64) -> Outcome<Vec<Step>> {
   let step = |frame: &Json, duration: Json, flip: Json| Step {
      frame: frame.clone(),
      duration,
      flip,
   };
   let animations = asset.entries("animations");

   if animations.is_empty() {
      python_index(number, 1).ok_or_else(no_animation)?;
      return Ok(vec![step(&0.into(), 1.into(), 0.into())]);
   }

   let place = python_index(number, animations.len()).ok_or_else(no_animation)?;
   let animation = &animations[place];
   let frames = animation.entries("frames");
   let durations: Vec<Json> = match animation.list("durations") {
      Some(durations) => durations.clone(),
      None => {
         let period = animation.get("period").cloned().unwrap_or(DEFAULT_PERIOD.into());
         vec![period; frames.len()]
      }
   };
   let count = frames.len().min(durations.len());
   let given = animation.list("flips").filter(|flips| flips.len() == count);
   let flips = given.cloned().unwrap_or_else(|| vec![0.into(); count]);
   let together = frames.iter().zip(durations).zip(flips);
   Ok(together
      .map(|((frame, duration), flip)| step(frame, duration, flip))
      .collect())
}

fn is_mirrored(step: &Step) -> bool {
   step.flip.is_true()
}

/// Writes an animation's steps in the shortest form.
fn store(asset: &mut Json, number: i64, steps: &[Step]) -> Outcome<()> {
   let animation = animation(asset, number)?;
   animation.set("frames", Json::array(steps.iter().map(|step| step.frame.clone())));
   animation.remove("period");
   animation.remove("durations");

   match steps.split_first() {
      Some((first, rest)) if rest.iter().all(|step| step.duration == first.duration) => {
         animation.set("period", first.duration.clone());
      }
      _ => animation.set(
         "durations",
         Json::array(steps.iter().map(|step| step.duration.clone())),
      ),
   }

   if steps.iter().any(is_mirrored) {
      animation.set("flips", Json::array(steps.iter().map(|step| step.flip.clone())));
   } else {
      animation.remove("flips");
   }

   Ok(())
}

/// Drops the frames no animation shows, and counts the others anew.
fn drop_unused_frames(asset: &mut Json) {
   let numbers = |animation: &Json| -> Vec<i64> {
      let frames = animation.entries("frames").iter();
      frames.filter_map(Json::as_integer).collect()
   };
   let mut used: Vec<i64> = asset.entries("animations").iter().flat_map(numbers).collect();
   used.sort_unstable();
   used.dedup();
   let frames = asset.entries("frames");

   if used.iter().copied().eq(0..frames.len() as i64) {
      return;
   }

   let kept = used
      .iter()
      .filter_map(|&frame| frames.get(usize::try_from(frame).ok()?).cloned());
   let kept = Json::Array(kept.collect());
   asset.set("frames", kept);

   for animation in asset.list_mut("animations").into_iter().flatten() {
      let frames = numbers(animation);
      let renumbered = frames
         .iter()
         .filter_map(|frame| used.iter().position(|own| own == frame));
      let renumbered = Json::array(renumbered);
      animation.set("frames", renumbered);
   }
}

fn check_steps(steps: &[Step]) -> Outcome<()> {
   if steps.len() > MAX_STEPS {
      refuse!("an animation has at most {MAX_STEPS} steps");
   }

   Ok(())
}

/// The part of file names that stands for a sprite.
fn slug(key: &str) -> String {
   let name = key.split_once(':').map_or(key, |(_, name)| name);
   let slug = name.trim().to_lowercase().replace(' ', "_");
   if slug.is_empty() {
      "sprite".to_string()
   } else {
      slug
   }
}

fn image_entry(path: &str) -> Json {
   Json::object([("image", path.into())])
}

fn is_size(asset: &Json, image: &PixelImage) -> bool {
   let side = |key| asset.integer(key);
   side("width") == Some(image.w as i64) && side("height") == Some(image.h as i64)
}

/// The rows of new steps.
pub type Rows = std::ops::Range<usize>;

/// A picture to add, and what its file is called.
pub struct NewImage {
   /// The picture, in the sprite's size.
   pub image: PixelImage,
   /// The file's name without its suffix.
   pub name: Option<String>,
}

/// Where new steps go, and how long they stay.
#[derive(Clone, Copy, Debug)]
pub struct NewSteps {
   /// The animation.
   pub animation: i64,
   /// The step they go before; the end when not given.
   pub before: Option<i64>,
   /// Their display frames.
   pub duration: i64,
}

impl Default for NewSteps {
   fn default() -> Self {
      Self {
         animation: 0,
         before: None,
         duration: DEFAULT_DURATION,
      }
   }
}

/// The steps new ones are added to: none while the sprite has no frames.
fn steps_to_extend(asset: &Json, animation: i64) -> Outcome<Vec<Step>> {
   if asset.entries("frames").is_empty() {
      Ok(Vec::new())
   } else {
      steps(asset, animation)
   }
}

/// Adds pictures as frames, one step each. Gives the new steps' rows.
pub fn add_images(
   data: &mut Json,
   files: &AssetFiles,
   key: &str,
   images: Vec<NewImage>,
   place: NewSteps,
) -> Outcome<Rows> {
   let slug = slug(key);
   let folder = format!("{FRAMES_FOLDER}/{slug}");
   let mut all = steps_to_extend(manifest::get(data, key)?, place.animation)?;
   let count = all.len() as i64;
   let at = place.before.unwrap_or(count).clamp(0, count) as usize;
   let mut added = Vec::new();

   for (number, NewImage { image, name }) in images.into_iter().enumerate() {
      let asset = manifest::get(data, key)?;

      if !is_size(asset, &image) {
         refuse!(
            "image {number} is {}x{}, the sprite is {}x{}",
            image.w,
            image.h,
            repr(asset.get("width").unwrap_or(&Json::Null)),
            repr(asset.get("height").unwrap_or(&Json::Null))
         );
      }

      let next = asset.entries("frames").len();
      let stem = name.unwrap_or_else(|| format!("{slug}_{next}"));
      let path = files.unique_path(data, &folder, &stem);
      files.images.add(&path, image);
      manifest::get_mut(data, key)?
         .list_or_new("frames")
         .push(image_entry(&path));
      added.push(Step {
         frame: next.into(),
         duration: place.duration.into(),
         flip: 0.into(),
      });
   }

   let rows = at..at + added.len();
   all.splice(at..at, added);
   check_steps(&all)?;
   store(manifest::get_mut(data, key)?, place.animation, &all)?;
   Ok(rows)
}

/// Gives a frame another picture.
pub fn replace_image(
   data: &mut Json,
   files: &AssetFiles,
   key: &str,
   frame: usize,
   image: PixelImage,
   stem: Option<&str>,
) -> Outcome<()> {
   if !is_size(manifest::get(data, key)?, &image) {
      refuse!("image does not match the sprite size");
   }

   let slug = slug(key);
   let stem = stem
      .filter(|stem| !stem.is_empty())
      .map_or_else(|| format!("{slug}_{frame}"), str::to_string);
   let path = files.unique_path(data, &format!("{FRAMES_FOLDER}/{slug}"), &stem);
   files.images.add(&path, image);

   match manifest::get_mut(data, key)?.list_or_new("frames").get_mut(frame) {
      Some(entry) => *entry = image_entry(&path),
      None => refuse!("list assignment index out of range"),
   }

   Ok(())
}

/// Changes the chosen steps of an animation.
fn change_steps(
   data: &mut Json,
   key: &str,
   rows: &[usize],
   animation: i64,
   change: impl Fn(&mut Step),
) -> Outcome<()> {
   let asset = manifest::get_mut(data, key)?;
   let mut all = steps(asset, animation)?;

   for &row in rows {
      change(all.get_mut(row).ok_or_else(no_animation)?);
   }

   store(asset, animation, &all)
}

/// Sets how long steps stay.
pub fn set_durations(
   data: &mut Json,
   key: &str,
   rows: &[usize],
   duration: i64,
   animation: i64,
) -> Outcome<()> {
   if !(1..=MAX_FRAME_DURATION).contains(&duration) {
      refuse!("duration must be 1-{MAX_FRAME_DURATION}");
   }

   change_steps(data, key, rows, animation, |step| step.duration = duration.into())
}

/// Sets how steps are mirrored.
pub fn set_flips(data: &mut Json, key: &str, rows: &[usize], flip: i64, animation: i64) -> Outcome<()> {
   if !(0..=MAX_FLIP).contains(&flip) {
      refuse!("a step's flips are 0-{MAX_FLIP} (1 horizontal, 2 vertical)");
   }

   change_steps(data, key, rows, animation, |step| step.flip = flip.into())
}

fn sorted(rows: &[usize]) -> Vec<usize> {
   let mut rows = rows.to_vec();
   rows.sort_unstable();
   rows.dedup();
   rows
}

/// Copies steps after the last of them. Gives the copies' rows.
pub fn duplicate_steps(data: &mut Json, key: &str, rows: &[usize], animation: i64) -> Outcome<Rows> {
   let asset = manifest::get_mut(data, key)?;
   let mut all = steps(asset, animation)?;
   let copies: Vec<Step> = sorted(rows)
      .iter()
      .filter_map(|&row| all.get(row).cloned())
      .collect();
   let at = rows
      .iter()
      .max()
      .map_or(all.len(), |last| (last + 1).min(all.len()));
   let new = at..at + copies.len();
   all.splice(at..at, copies);
   check_steps(&all)?;
   store(asset, animation, &all)?;
   Ok(new)
}

/// Removes steps, and the frames nothing shows any more.
pub fn remove_steps(data: &mut Json, key: &str, rows: &[usize], animation: i64) -> Outcome<()> {
   let asset = manifest::get_mut(data, key)?;
   let all = steps(asset, animation)?;
   let kept = all.into_iter().enumerate().filter(|(row, _)| !rows.contains(row));
   let kept: Vec<Step> = kept.map(|(_, step)| step).collect();
   store(asset, animation, &kept)?;
   drop_unused_frames(asset);
   Ok(())
}

/// Moves steps up or down together. Gives their new rows.
pub fn move_steps(
   data: &mut Json,
   key: &str,
   rows: &[usize],
   distance: i64,
   animation: i64,
) -> Outcome<Rows> {
   let asset = manifest::get_mut(data, key)?;
   let rows = sorted(rows);
   let (picked, mut rest): (Vec<_>, Vec<_>) = steps(asset, animation)?
      .into_iter()
      .enumerate()
      .partition(|(row, _)| rows.contains(row));
   let first = rows.first().map_or(0, |&row| row as i64);
   let at = (first + distance).clamp(0, rest.len() as i64) as usize;
   let new = at..at + picked.len();
   rest.splice(at..at, picked);
   let all: Vec<Step> = rest.into_iter().map(|(_, step)| step).collect();
   store(asset, animation, &all)?;
   Ok(new)
}

/// Makes an animation start again at its end, or hold its last step.
pub fn set_loop(data: &mut Json, key: &str, is_looped: bool, number: i64) -> Outcome<()> {
   let animation = animation(manifest::get_mut(data, key)?, number)?;

   if is_looped {
      animation.remove("loop");
   } else {
      animation.set("loop", false);
   }

   Ok(())
}

/// Adds an animation, a copy of another one if given. Gives its number.
pub fn add_animation(data: &mut Json, key: &str, copied: Option<usize>) -> Outcome<usize> {
   let asset = manifest::get_mut(data, key)?;
   let frames = if asset.entries("frames").is_empty() {
      Vec::new()
   } else {
      vec![Json::from(0)]
   };
   let first_frame =
      |period: i64| Json::object([("frames", Json::Array(frames.clone())), ("period", period.into())]);
   let animations = asset.list_or_new("animations");

   if animations.is_empty() {
      animations.push(first_frame(1));
   }

   let copy = copied.and_then(|number| animations.get(number)).cloned();
   animations.push(copy.unwrap_or_else(|| first_frame(DEFAULT_DURATION)));
   Ok(animations.len() - 1)
}

/// Removes an animation, and the frames nothing shows any more.
pub fn remove_animation(data: &mut Json, key: &str, number: usize) -> Outcome<()> {
   let asset = manifest::get_mut(data, key)?;
   let animations = asset.list_or_new("animations");

   if animations.len() <= 1 {
      refuse!("a sprite needs at least one animation");
   }

   if number < animations.len() {
      animations.remove(number);
   }

   drop_unused_frames(asset);
   Ok(())
}

/// Keeps only the shown frame in the game's memory, or all of them.
pub fn set_stream(data: &mut Json, key: &str, is_streamed: bool) -> Outcome<()> {
   let asset = manifest::get_mut(data, key)?;

   if is_streamed {
      asset.set("stream", true);
   } else {
      asset.remove("stream");
   }

   Ok(())
}

/// Sets or removes the table of a walk's steps.
pub fn set_step_table(data: &mut Json, key: &str, table: Option<&[i64]>) -> Outcome<()> {
   let asset = manifest::get_mut(data, key)?;
   let Some(table) = table else {
      asset.remove("steps");
      return Ok(());
   };

   if table.len() != STEP_ENTRIES || table.iter().any(|entry| !(0..=MAX_TABLE_ENTRY).contains(entry)) {
      refuse!("a step table has {STEP_ENTRIES} animation entries, 0-{MAX_TABLE_ENTRY}");
   }

   asset.set("steps", Json::array(table.iter().copied()));
   Ok(())
}

/// The frames of a sheet of frames of a size.
pub fn sheet_frame_count(path: &Path, w: usize, h: usize) -> Outcome<usize> {
   let image = palette_png::read(path)?;

   if w == 0 || h == 0 || !image.w.is_multiple_of(w) || !image.h.is_multiple_of(h) {
      let name = path.file_name().unwrap_or_default().to_string_lossy();
      refuse!("{name} is {}x{}, not a sheet of {w}x{h} frames", image.w, image.h);
   }

   Ok(image.w / w * (image.h / h))
}

/// Adds every frame of a palette sheet, its palette indices as they are. The sheet is copied beside the manifest.
/// Gives the new steps' rows.
pub fn add_sheet_frames(
   data: &mut Json,
   files: &AssetFiles,
   key: &str,
   source: &Path,
   place: NewSteps,
) -> Outcome<Rows> {
   let asset = manifest::get(data, key)?;

   if asset.text("palette") == Some("auto") {
      refuse!("indexed frames keep their palette indices: give the sprite a palette of its own first");
   }

   let side = |name| {
      asset
         .integer(name)
         .and_then(|side| usize::try_from(side).ok())
         .unwrap_or_default()
   };
   let count = sheet_frame_count(source, side("width"), side("height"))?;
   let mut all = steps_to_extend(asset, place.animation)?;
   let stem = source.file_stem().unwrap_or_default().to_string_lossy();
   let path = files.unique_path(data, &format!("{FRAMES_FOLDER}/{}", slug(key)), &stem);
   let bytes = std::fs::read(source).map_err(|e| file_problem(&e, source))?;
   palette_png::write_file(&files.folder.join(&path), &bytes)?;

   let asset = manifest::get_mut(data, key)?;
   let first = all.len();
   let frames = asset.list_or_new("frames");

   for number in 0..count {
      all.push(Step {
         frame: frames.len().into(),
         duration: place.duration.into(),
         flip: 0.into(),
      });
      frames.push(Json::object([
         ("image", path.as_str().into()),
         ("frame", number.into()),
         ("indexed", true.into()),
      ]));
   }

   check_steps(&all)?;
   store(asset, place.animation, &all)?;
   Ok(first..first + count)
}

/// Gives a sprite another size; its images are centered in it.
pub fn resize(data: &mut Json, files: &AssetFiles, key: &str, w: i64, h: i64) -> Outcome<()> {
   let (w, h) = check_size(w, h)?;
   let set_size = |asset: &mut Json| {
      asset.set("width", w);
      asset.set("height", h);
   };
   let frames = manifest::get(data, key)?.entries("frames").to_vec();
   let is_indexed = |frame: &Json| frame.get("indexed").is_some_and(Json::is_true);

   if frames.iter().any(is_indexed) {
      refuse!("a sprite of indexed sheet frames keeps its size (its sheet's frames are that size)");
   }

   for (number, path) in frames
      .iter()
      .enumerate()
      .filter_map(|(number, frame)| Some((number, frame.text("image")?)))
   {
      let Some(image) = files.images.get(files.folder, path) else {
         continue;
      };
      let name = path.rsplit('/').next().unwrap_or_default();
      let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
      set_size(manifest::get_mut(data, key)?);
      replace_image(
         data,
         files,
         key,
         number,
         pictures::center(&image, w, h),
         Some(stem),
      )?;
   }

   set_size(manifest::get_mut(data, key)?);
   Ok(())
}

/// The display frames of an animation's steps together.
pub fn total_duration(asset: &Json, number: i64) -> Outcome<i64> {
   let steps = steps(asset, number)?;
   Ok(steps
      .iter()
      .map(|step| step.duration.as_integer().unwrap_or_default())
      .sum())
}

/// The frame shown on each display frame, for a number of passes of an animation that starts again.
pub fn timeline(asset: &Json, number: i64, passes: usize) -> Outcome<Vec<i64>> {
   let animations = asset.entries("animations");
   let is_looped = python_index(number, animations.len())
      .and_then(|place| animations[place].get("loop"))
      .is_none_or(Json::is_true);
   let steps = steps(asset, number)?;
   let pass = steps.iter().flat_map(|step| {
      let frame = step.frame.as_integer().unwrap_or_default();
      let duration = step.duration.as_integer().unwrap_or_default();
      std::iter::repeat_n(frame, usize::try_from(duration).unwrap_or_default())
   });
   let pass: Vec<i64> = pass.collect();
   Ok(pass.repeat(if is_looped { passes } else { 1 }))
}

/// A frame of a compiled sprite as palette indices.
pub fn frame_pixels(sprite: &CompiledSprite, frame: usize) -> IndexedImage {
   let (w, h) = sprite.pixels;
   let columns = w / TILE_SIZE;
   let per_frame = sprite.tiles_per_frame();
   let tiles = sprite.tiles.get(frame * per_frame..).unwrap_or_default();
   let mut image = IndexedImage::new(w, h);

   for (at, index) in image.indices.iter_mut().enumerate() {
      let (x, y) = (at % w, at / w);

      if let Some(tile) = tiles.get(y / TILE_SIZE * columns + x / TILE_SIZE) {
         *index = tile.0[y % TILE_SIZE * TILE_SIZE + x % TILE_SIZE];
      }
   }

   image
}

/// A frame of a compiled sprite in its colors, mirrored if wanted; index 0 is see-through.
pub fn frame_picture(sprite: &CompiledSprite, frame: usize, is_mirrored: bool) -> PixelImage {
   let indices = frame_pixels(sprite, frame);
   let mut picture = PixelImage::new(indices.w, indices.h);

   for (at, &index) in indices
      .indices
      .iter()
      .enumerate()
      .filter(|(_, index)| **index != 0)
   {
      let (x, y) = (at % indices.w, at / indices.w);
      let x = if is_mirrored { indices.w - 1 - x } else { x };
      picture.set(x, y, sprite.palette[usize::from(index)].expanded());
   }

   picture
}

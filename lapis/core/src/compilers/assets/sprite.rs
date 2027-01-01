//! Sprites: frames of one object size and the animations that play them.

use std::collections::HashMap;
use std::rc::Rc;

use super::super::colors::Color5;
use super::super::manifests::{check_keys, loose_integer};
use super::super::pixel_image::{IndexedImage, PixelImage};
use super::super::quantizer::{MAX_COLORS, index_image, make_palette};
use super::super::shape_canvas;
use super::super::tile::{TILE_PIXELS, Tile};
use super::images::{Sheets, load_image, load_indexed_frame, shapes_of};
use super::sprite_grid::GridFacts;
use super::{AssetPalette, AssetSources, PALETTE_ENTRIES, read_palette};
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;

/// The object sizes: width, height, and the hardware's shape and size numbers.
pub const OBJECT_SIZES: [(usize, usize, u8, u8); 12] = [
   (8, 8, 0, 0),
   (16, 16, 0, 1),
   (32, 32, 0, 2),
   (64, 64, 0, 3),
   (16, 8, 1, 0),
   (32, 8, 1, 1),
   (32, 16, 1, 2),
   (64, 32, 1, 3),
   (8, 16, 2, 0),
   (8, 32, 2, 1),
   (16, 32, 2, 2),
   (32, 64, 2, 3),
];

/// The palette that is chosen from the images.
const AUTO_PALETTE: &str = "auto";

/// Most frames of an animation.
pub const MAX_ANIMATION_FRAMES: usize = 255;

/// Longest time a frame shows, in display frames.
pub const MAX_FRAME_DURATION: i64 = 255;

/// Time a frame shows when the animation names none.
const DEFAULT_PERIOD: i64 = 8;

/// Highest flip of an animation's entry: both ways.
const MAX_FLIP: i64 = 3;

/// Entries of the table of a walk's steps.
const STEP_ENTRIES: usize = 4;

/// An animation of a sprite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteAnimation {
   /// The frame each entry shows.
   pub frames: Vec<usize>,
   /// Display frames per entry; 0 when they have their own durations.
   pub period: u8,
   /// Whether it starts again at its end.
   pub is_looped: bool,
   /// Display frames of each entry.
   pub durations: Option<Vec<u8>>,
   /// Flips of each entry: 1 across, 2 down.
   pub flips: Option<Vec<u8>>,
}

/// A compiled sprite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledSprite {
   /// The frames' tiles, frame by frame.
   pub tiles: Vec<Tile>,
   /// Colors.
   pub palette: AssetPalette,
   /// Width and height, pixels.
   pub pixels: (usize, usize),
   /// The hardware's shape number.
   pub shape: u8,
   /// The hardware's size number.
   pub size: u8,
   /// Number of frames.
   pub frame_count: usize,
   /// Tiles it takes in the memory of objects.
   pub tiles_total: usize,
   /// Animations.
   pub animations: Vec<SpriteAnimation>,
   /// Whether only the frame shown is in memory.
   pub is_streamed: bool,
   /// The table of a walk's steps.
   pub steps: Option<Vec<u8>>,
   /// What a direction grid saves.
   pub grid: Option<GridFacts>,
}

impl CompiledSprite {
   /// Tiles of one frame.
   pub fn tiles_per_frame(&self) -> usize {
      self.pixels.0 * self.pixels.1 / TILE_PIXELS
   }
}

/// A frame's picture before it has the sprite's palette.
enum FramePicture {
   /// Drawn from shapes.
   Shapes,
   /// Palette indices of a sheet.
   Indexed(IndexedImage),
   /// Colors.
   Image(Rc<PixelImage>),
}

/// Whole numbers of a list inside a range; nothing when it is no such list.
pub(super) fn numbers_in(value: &Json, range: std::ops::RangeInclusive<i64>) -> Option<Vec<u8>> {
   let read = |entry: &Json| {
      let number = entry.as_integer().filter(|number| range.contains(number))?;
      u8::try_from(number).ok()
   };
   value.as_array()?.iter().map(read).collect()
}

/// Compiles a sprite.
pub fn compile(
   asset: &Json,
   named: Option<&Json>,
   sources: &AssetSources,
   at: &str,
) -> Outcome<CompiledSprite> {
   let side = |key: &str| {
      let value = asset.get(key)?.as_integer()?;
      usize::try_from(value).ok()
   };
   let sides = side("width").zip(side("height"));
   let Some((w, h, shape, size)) = OBJECT_SIZES.into_iter().find(|&(w, h, ..)| sides == Some((w, h))) else {
      let known: Vec<String> = OBJECT_SIZES.iter().map(|(w, h, ..)| format!("{w}x{h}")).collect();
      let given = |key| plain(asset.get(key).unwrap_or(&Json::Null));
      refuse!(
         "{at}: {}x{} is not a sprite size ({})",
         given("width"),
         given("height"),
         known.join(", ")
      );
   };
   let frames = asset.entries("frames");

   if frames.is_empty() {
      refuse!("{at}: needs at least one frame");
   }

   let pictures = read_pictures(frames, (w, h), sources, at)?;
   let (palette, colors) = choose_palette(asset, named, &pictures, at)?;
   let mut tiles = Vec::new();

   for (number, (frame, picture)) in frames.iter().zip(pictures).enumerate() {
      let mut image = match picture {
         FramePicture::Shapes => IndexedImage::new(w, h),
         FramePicture::Indexed(image) => image,
         FramePicture::Image(image) => index_image(&image, &colors),
      };

      for (i, shape) in shapes_of(frame, at)?.iter().enumerate() {
         let place = format!("{at} frame {number} shape {i}");
         shape_canvas::draw(&mut image, shape, MAX_COLORS, &place)?;
      }

      tiles.extend(image.tiles());
   }

   let animations = read_animations(asset, frames.len(), at)?;
   let is_streamed = match asset.get("stream") {
      None => false,
      Some(Json::Bool(stream)) => *stream,
      Some(_) => refuse!("{at}: stream must be true or false"),
   };
   let steps = match asset.given("steps") {
      None => None,
      Some(steps) => {
         let entries = numbers_in(steps, 0..=MAX_ANIMATION_FRAMES as i64);

         match entries.filter(|entries| entries.len() == STEP_ENTRIES) {
            Some(entries) => Some(entries),
            None => refuse!("{at}: steps must be {STEP_ENTRIES} animation entries"),
         }
      }
   };
   Ok(CompiledSprite {
      tiles_total: if is_streamed {
         w * h / TILE_PIXELS
      } else {
         tiles.len()
      },
      tiles,
      palette,
      pixels: (w, h),
      shape,
      size,
      frame_count: frames.len(),
      animations,
      is_streamed,
      steps,
      grid: None,
   })
}

fn read_pictures(
   frames: &[Json],
   size: (usize, usize),
   sources: &AssetSources,
   at: &str,
) -> Outcome<Vec<FramePicture>> {
   let mut sheets: Sheets = HashMap::new();
   let mut pictures = Vec::with_capacity(frames.len());

   for (number, frame) in frames.iter().enumerate() {
      let at = format!("{at} frame {number}");
      check_keys(Some(frame), &["shapes", "image", "frame", "indexed"], &at)?;

      if !frame.has("image") {
         pictures.push(FramePicture::Shapes);
         continue;
      }

      if frame.has("shapes") {
         refuse!("{at}: a frame has shapes or an image, not both");
      }

      if frame.get("indexed").and_then(Json::as_bool) == Some(true) {
         let image = load_indexed_frame(frame, sources.folder, size, &mut sheets, &at)?;
         pictures.push(FramePicture::Indexed(image));
         continue;
      }

      if frame.has("frame") || frame.has("indexed") {
         refuse!("{at}: frame (a sheet's frame) needs indexed: true");
      }

      pictures.push(FramePicture::Image(load_image(
         frame.get("image"),
         size,
         sources,
         &at,
      )?));
   }

   Ok(pictures)
}

/// The sprite's palette, and the colors its images are matched with.
fn choose_palette(
   asset: &Json,
   named: Option<&Json>,
   pictures: &[FramePicture],
   at: &str,
) -> Outcome<(AssetPalette, Vec<Color5>)> {
   if asset.text("palette") != Some(AUTO_PALETTE) {
      let palette = read_palette(asset.get("palette"), named, at)?;
      return Ok((palette, palette[1..].to_vec()));
   }

   let images: Vec<&PixelImage> = pictures
      .iter()
      .filter_map(|picture| match picture {
         FramePicture::Image(image) => Some(&**image),
         _ => None,
      })
      .collect();

   if images.len() != pictures.len() {
      refuse!("{at}: palette 'auto' needs every frame to be an image");
   }

   let colors = make_palette(images);
   let mut palette = [Color5::default(); PALETTE_ENTRIES];
   palette[1..=colors.len()].copy_from_slice(&colors);
   Ok((palette, colors))
}

fn read_animations(asset: &Json, frame_count: usize, at: &str) -> Outcome<Vec<SpriteAnimation>> {
   let Some(listed) = asset.get("animations") else {
      // A sprite without animations shows its first frame.
      return Ok(vec![SpriteAnimation {
         frames: vec![0],
         period: 1,
         is_looped: true,
         durations: None,
         flips: None,
      }]);
   };
   let Some(listed) = listed.as_array() else {
      refuse!("{at}: animations is a list");
   };
   listed
      .iter()
      .enumerate()
      .map(|(i, animation)| read_animation(animation, frame_count, &format!("{at} animation {i}")))
      .collect()
}

fn read_animation(animation: &Json, frame_count: usize, at: &str) -> Outcome<SpriteAnimation> {
   check_keys(
      Some(animation),
      &["frames", "period", "durations", "loop", "flips"],
      at,
   )?;
   let frame = |value: &Json| {
      let number = usize::try_from(loose_integer(value)?).ok()?;
      (number < frame_count).then_some(number)
   };
   let frames: Option<Vec<usize>> = animation.entries("frames").iter().map(frame).collect();
   let Some(frames) = frames.filter(|frames| (1..=MAX_ANIMATION_FRAMES).contains(&frames.len())) else {
      refuse!("{at}: frames must be 1-{MAX_ANIMATION_FRAMES} indices below {frame_count}");
   };
   let per_frame = |values: &Vec<u8>| values.len() == frames.len();
   let (period, durations) = match animation.given("durations") {
      Some(_) if animation.has("period") => refuse!("{at}: use period or durations, not both"),
      Some(durations) => match numbers_in(durations, 1..=MAX_FRAME_DURATION).filter(per_frame) {
         Some(durations) => (0, Some(durations)),
         None => refuse!("{at}: durations must be one 1-{MAX_FRAME_DURATION} value per frame"),
      },
      None => {
         let period = animation
            .get("period")
            .map_or(Some(DEFAULT_PERIOD), loose_integer);

         match period.filter(|period| (1..=MAX_FRAME_DURATION).contains(period)) {
            Some(period) => (period as u8, None),
            None => refuse!("{at}: period must be 1-{MAX_FRAME_DURATION}"),
         }
      }
   };
   let flips = match animation.given("flips") {
      None => None,
      Some(flips) => match numbers_in(flips, 0..=MAX_FLIP).filter(per_frame) {
         Some(flips) => Some(flips),
         None => refuse!("{at}: flips must be one 0-{MAX_FLIP} value per frame"),
      },
   };
   Ok(SpriteAnimation {
      period,
      is_looped: animation.get("loop").is_none_or(Json::is_true),
      durations,
      flips,
      frames,
   })
}

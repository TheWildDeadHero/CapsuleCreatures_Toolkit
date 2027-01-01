//! The image files assets name.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::super::manifest_paths::{is_manifest_path, resolved};
use super::super::manifests::{list, loose_integer, shown};
use super::super::pixel_image::{IndexedImage, PixelImage};
use super::super::png_file;
use super::{AssetSources, PALETTE_ENTRIES};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// Sheets read so far, by file.
pub type Sheets = HashMap<PathBuf, Rc<IndexedImage>>;

/// Puts a place before an error of an image file.
pub fn located<T>(result: Outcome<T>, at: &str) -> Outcome<T> {
   result.map_err(|e| StudioError::new(format!("{at}: {e}")))
}

/// Whether every pixel is an index of a 16-color palette.
pub fn has_16_colors(image: &IndexedImage) -> bool {
   image
      .indices
      .iter()
      .all(|&index| usize::from(index) < PALETTE_ENTRIES)
}

/// Reads an image frame of a size: the one in memory, or the file.
pub fn load_image(
   path: Option<&Json>,
   size: (usize, usize),
   sources: &AssetSources,
   at: &str,
) -> Outcome<Rc<PixelImage>> {
   let Some(path) = path.and_then(Json::as_text).filter(|path| !path.is_empty()) else {
      refuse!("{at}: image must be a file path");
   };

   if !is_manifest_path(path) {
      refuse!(
         "{at}: image paths are relative, with '/' separators: {}",
         repr_text(path)
      );
   }

   let in_memory = sources.images.and_then(|images| images.get(path));
   let image = match (in_memory, sources.folder) {
      (Some(image), _) => image.clone(),
      (None, Some(folder)) => {
         let file = resolved(&folder.join(path));
         Rc::new(located(png_file::read(&file), at)?)
      }
      (None, None) => refuse!("{at}: image frames need the manifest's directory"),
   };

   if (image.w, image.h) != size {
      refuse!(
         "{at}: {path} is {}x{}, the sprite is {}x{}",
         image.w,
         image.h,
         size.0,
         size.1
      );
   }

   Ok(image)
}

/// Reads a frame of a palette image, keeping its indices: the frame of a sheet in reading order.
pub fn load_indexed_frame(
   frame: &Json,
   folder: Option<&Path>,
   size: (usize, usize),
   sheets: &mut Sheets,
   at: &str,
) -> Outcome<IndexedImage> {
   let Some(path) = frame.text("image").filter(|path| is_manifest_path(path)) else {
      refuse!(
         "{at}: image paths are relative, with '/' separators: {}",
         shown(frame.get("image"))
      );
   };
   let Some(folder) = folder else {
      refuse!("{at}: image frames need the manifest's directory");
   };
   let file = resolved(&folder.join(path));
   let sheet = match sheets.get(&file) {
      Some(known) => known.clone(),
      None => {
         let read = Rc::new(located(png_file::read_indices(&file), at)?);
         sheets.insert(file, read.clone());
         read
      }
   };
   let (w, h) = size;

   if sheet.w % w != 0 || sheet.h % h != 0 {
      refuse!(
         "{at}: {path} is {}x{}, not a sheet of {w}x{h} frames",
         sheet.w,
         sheet.h
      );
   }

   let columns = sheet.w / w;
   let count = columns * (sheet.h / h);
   let number = frame.get("frame").map_or(Some(0), Json::as_integer);
   let Some(number) = number
      .and_then(|number| usize::try_from(number).ok())
      .filter(|&number| number < count)
   else {
      refuse!("{at}: frame must be 0-{} of {path}", count as i64 - 1);
   };
   let part = sheet.part(number % columns * w, number / columns * h, w, h);

   if !has_16_colors(&part) {
      refuse!("{at}: {path} uses palette indices past 15 (a 4bpp sprite has 16)");
   }

   Ok(part)
}

/// The shapes a picture is drawn from.
pub fn shapes_of<'a>(picture: &'a Json, at: &str) -> Outcome<&'a [Json]> {
   match picture.get("shapes") {
      Some(Json::Object(nothing)) if nothing.is_empty() => Ok(&[]),
      Some(Json::Text(nothing)) if nothing.is_empty() => Ok(&[]),
      _ => list(picture, "shapes", &format!("{at}: shapes is a list")),
   }
}

/// The sides of a size a manifest gives; nothing unless both are positive multiples of 8 pixels.
pub fn tiled_size(w: Option<&Json>, h: Option<&Json>) -> Option<(usize, usize)> {
   let side = |value: Option<&Json>| {
      let side = usize::try_from(value.and_then(loose_integer)?).ok()?;
      (side > 0 && side % super::super::tile::TILE_SIZE == 0).then_some(side)
   };
   Some((side(w)?, side(h)?))
}

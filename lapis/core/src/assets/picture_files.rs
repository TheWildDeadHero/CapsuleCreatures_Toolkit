//! Pictures of any common format as files, and the files that are numbered like one of them.

use std::path::Path;

use crate::compilers::{PixelImage, png_file};
use crate::error::Outcome;
use crate::refuse;

/// The files a user chooses a picture from.
pub const PICTURE_PATTERNS: [&str; 7] = ["*.png", "*.bmp", "*.gif", "*.jpg", "*.jpeg", "*.ppm", "*"];

/// Reads a picture: PNG, BMP, GIF (its first frame), JPEG or PPM.
pub fn read(path: &Path) -> Outcome<PixelImage> {
   if let Ok(image) = png_file::read(path) {
      return Ok(image);
   }

   let read = image::ImageReader::open(path)
      .and_then(image::ImageReader::with_guessed_format)
      .ok()
      .and_then(|reader| reader.decode().ok());
   let Some(image) = read else {
      refuse!("{}: not an image that can be read", path.display());
   };
   let image = image.into_rgba8();
   Ok(PixelImage {
      w: image.width() as usize,
      h: image.height() as usize,
      rgba: image.into_raw(),
   })
}

/// A part of a file's name: text in small letters, and the number behind it.
type NamePart = (String, Option<u128>);

/// Orders files by name with numbers by their value: "walk2" comes before "walk10".
pub fn natural_order(path: &Path) -> Vec<NamePart> {
   let name = path
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .to_lowercase();
   let mut parts = Vec::new();
   let mut rest = name.as_str();

   while !rest.is_empty() {
      let text = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
      let (text, numbered) = rest.split_at(text);
      let digits = numbered
         .find(|c: char| !c.is_ascii_digit())
         .unwrap_or(numbered.len());
      let (digits, after) = numbered.split_at(digits);
      let number = (!digits.is_empty()).then(|| digits.parse().unwrap_or(u128::MAX));
      parts.push((text.to_string(), number));
      rest = after;
   }

   parts
}

/// A file's name without its ending and the number at its end.
pub fn unnumbered_stem(path: &Path) -> String {
   let stem = path.file_stem().unwrap_or_default().to_string_lossy();
   let bare = stem.trim_end_matches(|c: char| c.is_ascii_digit());

   if bare.len() == stem.len() {
      return stem.into_owned();
   }

   bare
      .trim_end_matches(|c: char| matches!(c, '_' | '-') || c.is_whitespace())
      .to_string()
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn numbers_are_ordered_by_value() {
      let mut names = ["walk10.png", "Walk2.png", "walk1.png"].map(Path::new);
      names.sort_by_key(|name| natural_order(name));
      assert_eq!(names, ["walk1.png", "Walk2.png", "walk10.png"].map(Path::new));
      assert_eq!(unnumbered_stem(Path::new("a/red walk_-07.png")), "red walk");
      assert_eq!(unnumbered_stem(Path::new("walk.png")), "walk");
      assert_eq!(unnumbered_stem(Path::new("12.png")), "");
   }

   #[test]
   fn other_formats_are_read() {
      let folder = std::env::temp_dir().join(format!("capsule_pictures_{}", std::process::id()));
      std::fs::create_dir_all(&folder).expect("a folder");
      let file = folder.join("dot.ppm");
      std::fs::write(&file, b"P6 2 1 255 \xff\x00\x00\x00\x00\xff").expect("a file");
      let image = read(&file).expect("a picture");
      assert_eq!(
         (image.w, image.h, &image.rgba[..4]),
         (2, 1, &[255, 0, 0, 255][..])
      );
      std::fs::write(folder.join("dot2.ppm"), b"nothing").expect("a file");
      assert!(read(&folder.join("dot2.ppm")).is_err());
      std::fs::remove_dir_all(&folder).expect("the folder goes");
   }
}

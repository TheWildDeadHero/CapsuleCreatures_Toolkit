//! What several areas' commands share.

use std::path::Path;

use studio_core::assets::pictures;
use studio_core::compilers::colors::{Rgb, parse_rgb};
use studio_core::compilers::{PixelImage, png_file};
use studio_core::documents::{Document, DocumentRef};
use studio_core::error::system_message;
use studio_core::json::{Json, repr_text};
use studio_core::python_text::plain_line_ends;
use studio_core::worlds::World;
use studio_core::{Outcome, StudioError, refuse};

use crate::parser::Arguments;

/// The id a manifest made by a command has: its file's name.
pub fn stem(path: &Path) -> String {
   path
      .file_stem()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}

/// Opens a manifest, or starts one when the file does not exist yet.
pub fn open_or_new(path: &Path, schema: &str) -> Outcome<DocumentRef> {
   if path.exists() {
      return Document::open(path, schema);
   }

   let mut manifest = studio_core::documents::empty_manifest(schema)
      .ok_or_else(|| StudioError::new(format!("unknown schema {}", repr_text(schema))))?;
   manifest.set("id", stem(path));
   let document = Document::new(manifest, path, schema)?;
   document.mark_unsaved();
   Ok(document)
}

/// "32x16" as a width and a height.
pub fn size(text: &str) -> Outcome<(i64, i64)> {
   let lower = text.to_lowercase();
   let read = || {
      let (w, h) = lower.split_once('x')?;
      Some((crate::parser::whole_number(w)?, crate::parser::whole_number(h)?))
   };
   read().ok_or_else(|| StudioError::new(format!("size must look like 32x32, got {}", repr_text(text))))
}

/// Steps chosen as "0,2-4" or "all", in order.
pub fn steps(text: &str, count: usize) -> Outcome<Vec<usize>> {
   if text == "all" {
      return Ok((0..count).collect());
   }

   let number = |word: &str| {
      crate::parser::whole_number(word).ok_or_else(|| {
         StudioError::new(format!(
            "invalid literal for int() with base 10: {}",
            repr_text(word)
         ))
      })
   };
   let mut chosen = std::collections::BTreeSet::new();

   for part in text.split(',').map(str::trim).filter(|part| !part.is_empty()) {
      match part.split_once('-') {
         Some((first, last)) => chosen.extend(number(first)?..=number(last)?),
         None => {
            chosen.insert(number(part)?);
         }
      }
   }

   let is_missing = |step: &&i64| usize::try_from(**step).map_or(true, |step| step >= count);

   if let Some(missing) = chosen.iter().find(is_missing) {
      refuse!("step {missing} does not exist (there are {count})");
   }

   Ok(chosen
      .into_iter()
      .filter_map(|step| usize::try_from(step).ok())
      .collect())
}

/// A color written as "#ff00ff".
pub fn color(text: &str) -> Outcome<Rgb> {
   parse_rgb(text)
      .ok_or_else(|| StudioError::new(format!("colors look like #ff00ff, got {}", repr_text(text))))
}

/// The text of a file with plain line ends.
pub fn read_file(path: &str) -> Outcome<String> {
   let text = std::fs::read_to_string(path)
      .map_err(|problem| StudioError::new(system_message(&problem, Path::new(path))))?;
   Ok(plain_line_ends(&text))
}

/// The text of a file, or of the standard input for "-".
pub fn read_text(path: &str) -> Outcome<String> {
   let read = if path == "-" {
      std::io::read_to_string(std::io::stdin())
   } else {
      std::fs::read_to_string(path)
   };
   let text = read.map_err(|problem| StudioError::new(system_message(&problem, Path::new(path))))?;
   Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Writes a text file.
pub fn write_text(path: &str, text: &str) -> Outcome<()> {
   std::fs::write(path, text).map_err(|problem| StudioError::new(system_message(&problem, Path::new(path))))
}

/// A text given on the command line, where "\n" ends a line.
pub fn with_line_ends(text: &str) -> String {
   text.replace("\\n", "\n")
}

/// Writes a picture with every pixel some pixels wide and high.
pub fn write_picture(path: &str, image: &PixelImage, scale: i64) -> Outcome<()> {
   let times = usize::try_from(scale).unwrap_or(0).max(1);
   png_file::write(Path::new(path), &pictures::enlarge(image, times))
}

/// Changes a document as one step and saves it.
pub fn edit_and_save<T>(
   document: &DocumentRef,
   label: &str,
   change: impl FnOnce(&mut Json) -> Outcome<T>,
) -> Outcome<T> {
   let changed = document.edit(label, change)?;
   document.save()?;
   Ok(changed)
}

/// The value of an argument where "-" leaves something out.
pub fn unless_left_out(text: &str) -> Option<&str> {
   (text != "-").then_some(text)
}

/// A map to show or change.
pub fn map_of(world: &World, name: &str) -> Outcome<DocumentRef> {
   let names = world.map_names();

   if !names.iter().any(|own| own == name) {
      refuse!("no map {} (maps: {})", repr_text(name), names.join(", "));
   }

   world.map(name)
}

/// Runs a command of an area that tells its refusals itself, on the standard output.
pub fn told_by(
   area: &'static str,
   action: impl Fn(&Arguments) -> Outcome<u8> + 'static,
) -> impl Fn(&Arguments) -> Outcome<u8> + 'static {
   const REFUSED: u8 = 1;
   move |given| {
      // A world that cannot be read is told as by every other command.
      let file = Path::new(given.text("world"));
      std::fs::read(file).map_err(|problem| StudioError::new(system_message(&problem, file)))?;

      match action(given) {
         Ok(status) => Ok(status),
         Err(refused) => {
            println!("capsule-studio {area}: error: {}", refused.message());
            Ok(REFUSED)
         }
      }
   }
}

/// The names of a list written as "a,b"; an empty text and "-" name none.
pub fn names(text: &str) -> Vec<String> {
   if text == "-" {
      return Vec::new();
   }

   let names = text
      .split(',')
      .map(studio_core::python_text::stripped)
      .filter(|name| !name.is_empty());
   names.map(str::to_string).collect()
}

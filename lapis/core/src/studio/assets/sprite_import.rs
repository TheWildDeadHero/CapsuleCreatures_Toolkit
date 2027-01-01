//! Pictures from files as a sprite's frames: which files, and how each becomes a frame.

use std::path::PathBuf;

use crate::assets::picture_files::{self, natural_order, unnumbered_stem};
use crate::assets::pictures::{Fit, Transparency, prepare};
use crate::assets::sprites::{self, DEFAULT_DURATION, NewImage};
use crate::compilers::PixelImage;
use crate::compilers::assets::sprite::MAX_FRAME_DURATION;
use crate::compilers::colors::{Rgb, parse_rgb};
use crate::error::Outcome;
use crate::studio::form::{Element, Kind};
use crate::studio::page::{Answer, Ask};

/// The question how pictures are imported.
pub const IMPORT: &str = "sprite.import";

/// The color that is transparent when one is, until another is chosen.
const KEY_COLOR: Rgb = [255, 0, 255];

/// What is transparent, as the question says it.
const BY_FILE: &str = "alpha";
const BY_CORNER: &str = "corner";
const BY_COLOR: &str = "color";

/// The name of a sprite from files that are only numbers.
const UNNAMED: &str = "NEW SPRITE";

/// What pictures are imported for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Purpose {
   /// A sprite of its own.
   #[default]
   NewSprite,
   /// Frames of the chosen sprite.
   Frames,
   /// Another picture for a frame.
   Replacement,
}

impl Purpose {
   /// The title of the question for a file.
   pub fn title(self) -> &'static str {
      match self {
         Self::NewSprite => "Images for a new sprite",
         Self::Frames => "Import frames",
         Self::Replacement => "Replace frame image",
      }
   }
}

/// The pictures that wait for their options.
#[derive(Clone, Debug, Default)]
pub struct Import {
   /// What they are for.
   pub purpose: Purpose,
   files: Vec<PathBuf>,
}

/// How pictures become frames.
#[derive(Clone, Debug)]
pub struct Options {
   /// The new sprite's key.
   pub key: String,
   /// The new sprite's size.
   pub size: (usize, usize),
   /// Display frames each is shown for.
   pub duration: i64,
   fit: Fit,
   transparency: Transparency,
   files: Vec<PathBuf>,
}

/// How a frame size is written.
pub fn size_text((w, h): (usize, usize)) -> String {
   format!("{w} x {h}")
}

/// The size a text names, when sprites have it.
pub fn size_of(text: &str) -> Option<(usize, usize)> {
   sprites::sizes().into_iter().find(|size| size_text(*size) == text)
}

/// A choice of a sprite's size.
pub fn size_choice(id: &str, label: &str, size: (usize, usize)) -> Element {
   let sizes = sprites::sizes().into_iter().map(size_text);
   Element::choice(id, label, size_text(size), sizes.map(|size| (size.clone(), size)))
}

fn color_text(color: Rgb) -> String {
   let [r, g, b] = color;
   format!("#{r:02x}{g:02x}{b:02x}")
}

/// The color that is transparent, usable when it is asked for.
fn color_button(transparency: &str, color: &str) -> Element {
   Element::new(Kind::Color, "color", "")
      .with_value(color)
      .with_tip("Transparent color")
      .when(transparency == BY_COLOR)
}

/// A duration in milliseconds, for reference.
fn duration_note(frames: i64) -> Element {
   Element::text("ms", format!("= {} ms", sprites::milliseconds(frames)))
}

impl Import {
   /// Takes the chosen files in the order of their numbers; gives the question how they are imported.
   pub fn ask(&mut self, mut files: Vec<PathBuf>) -> Outcome<Ask> {
      files.sort_by_key(|file| natural_order(file));
      let mut pictures = files.iter().map(|file| picture_files::read(file));
      let first = pictures.next().transpose()?.unwrap_or_default();
      pictures.try_for_each(|picture| picture.map(drop))?;
      let path = files.first().cloned().unwrap_or_default();

      if self.purpose == Purpose::Replacement {
         files.truncate(1);
      }

      self.files = files;
      let mut elements = Vec::new();

      if self.purpose == Purpose::NewSprite {
         let stem = unnumbered_stem(&path);
         let name = if stem.is_empty() {
            UNNAMED.to_string()
         } else {
            stem
         };
         let key = format!("sprite:{}", name.replace('_', " ").to_uppercase());
         elements.push(Element::line("key", "Sprite key", key));
         elements.push(size_choice(
            "size",
            "Size",
            sprites::smallest_size(first.w, first.h),
         ));
      }

      let fits = [
         ("center", "Keep pixels 1:1 (centre, crop or pad)"),
         ("nearest", "Scale to fit, sharp (pixel art)"),
         ("smooth", "Scale to fit, smooth (reduce artwork)"),
      ];
      let transparencies = [
         (BY_FILE, "Use the file's transparency"),
         (BY_CORNER, "Top-left pixel's color is transparent"),
         (BY_COLOR, "This color is transparent:"),
      ];
      let duration = Element::number(
         "duration",
         "Each frame shows for",
         DEFAULT_DURATION,
         1,
         MAX_FRAME_DURATION,
      );
      elements.extend([
         Element::choice("fit", "Other sizes", "center", fits),
         Element::group(
            Kind::Row,
            "transparency_row",
            vec![
               Element::choice("transparency", "Transparency", BY_FILE, transparencies).growing(),
               color_button(BY_FILE, &color_text(KEY_COLOR)),
            ],
         ),
         Element::group(
            Kind::Row,
            "duration_row",
            vec![
               duration
                  .in_unit(" frames")
                  .when(self.purpose != Purpose::Replacement),
               duration_note(DEFAULT_DURATION),
            ],
         ),
      ]);

      let title = match self.files.len() {
         1 => "Import 1 image".to_string(),
         count => format!("Import {count} images"),
      };
      Ok(Ask::form(IMPORT, &title, "OK", elements))
   }

   /// What follows the values filled in: the color is only for one kind of transparency, and the duration is told in
   /// milliseconds too.
   pub fn follows(filled: &Answer) -> Vec<Element> {
      let text = |id: &str| filled.value(id).unwrap_or_default();
      vec![
         color_button(text("transparency"), text("color")),
         duration_note(text("duration").parse().unwrap_or(DEFAULT_DURATION)),
      ]
   }

   /// The options the user chose.
   pub fn options(&self, answer: &Answer) -> Option<Options> {
      let text = |id: &str| answer.value(id).unwrap_or_default();
      let color = parse_rgb(text("color")).unwrap_or(KEY_COLOR);
      if self.files.is_empty() || !matches!(answer, Answer::Accept(_)) {
         return None;
      }

      Some(Options {
         key: text("key").trim().to_string(),
         size: size_of(text("size")).unwrap_or_else(|| sprites::sizes()[0]),
         duration: text("duration").parse().unwrap_or(DEFAULT_DURATION),
         fit: Fit::of(text("fit")).unwrap_or_default(),
         transparency: match text("transparency") {
            BY_CORNER => Transparency::Corner,
            BY_COLOR => Transparency::Color(color),
            _ => Transparency::Alpha,
         },
         files: self.files.clone(),
      })
   }
}

impl Options {
   /// Reads the pictures as frames of a size.
   pub fn images(&self, (w, h): (usize, usize)) -> Outcome<Vec<NewImage>> {
      let read = self.files.iter().map(|file| {
         let image: PixelImage = picture_files::read(file)?;
         Ok(NewImage {
            image: prepare(&image, w, h, self.fit, self.transparency),
            name: Some(
               file
                  .file_stem()
                  .unwrap_or_default()
                  .to_string_lossy()
                  .into_owned(),
            ),
         })
      });
      read.collect()
   }
}

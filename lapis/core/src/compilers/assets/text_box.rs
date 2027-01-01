//! Text box styles: a window's settings, its frame, its fonts, the arrow that waits for a button and its menu.

use std::collections::BTreeMap;
use std::path::Path;

use indexmap::IndexMap;

use super::super::manifest_paths::{is_manifest_path, resolved};
use super::super::manifests::{check_keys, reference_key};
use super::super::pixel_image::IndexedImage;
use super::super::png_file;
use super::super::tile::Tile;
use super::images::{has_16_colors, located};
use super::{AssetPalette, PALETTE_ENTRIES, read_palette};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;

/// A setting's name with its lowest and highest value.
type Setting = (&'static str, i64, i64);

/// The window's numbers.
pub const WINDOW_SETTINGS: [Setting; 19] = [
   ("bg", 0, 3),
   ("char_block", 0, 3),
   ("first_tile", 0, 1023),
   ("palette_bank", 0, 15),
   ("x", 0, 63),
   ("y", 0, 63),
   ("width", 1, 32),
   ("height", 1, 32),
   ("left", 0, 255),
   ("top", 0, 255),
   ("lines", 1, 255),
   ("ink", 0, 15),
   ("shadow", 0, 15),
   ("background", 0, 15),
   ("frames_per_char", 0, 255),
   ("scroll_speed", 0, 255),
   ("arrow", 0, 254),
   ("char_delay", 0, 255),
   ("lead_frames", 0, 255),
];

/// How a window types, in the engine's order.
pub const TYPING_WORDS: [&str; 2] = ["interval", "counter"];

/// What a held button does to the typing, in the engine's order.
pub const SPEEDUP_WORDS: [&str; 3] = ["rest", "per_frame", "none"];

/// The frame's numbers.
pub const FRAME_SETTINGS: [Setting; 6] = [
   ("first_tile", 0, 1023),
   ("palette_bank", 0, 15),
   ("pad_left", 0, 31),
   ("pad_top", 0, 31),
   ("pad_right", 0, 31),
   ("pad_bottom", 0, 31),
];

/// The menu's numbers.
pub const MENU_SETTINGS: [Setting; 17] = [
   ("option_x", 0, 255),
   ("cursor_x", 0, 255),
   ("top", 0, 255),
   ("row_height", 0, 255),
   ("cursor_width", 0, 255),
   ("cursor_height", 0, 255),
   ("cursor", 0, 254),
   ("wrap_above", 0, 255),
   ("input_delay", 0, 255),
   ("sound_move", 0, 65535),
   ("sound_choose", 0, 65535),
   ("sound_cancel", 0, 65535),
   ("sound_open", 0, 65535),
   ("arrow_up", 0, 255),
   ("arrow_down", 0, 255),
   ("arrow_amplitude", 0, 255),
   ("arrow_speed", 0, 255),
];

/// The menu's settings that are words, with their words in the engine's order.
pub const MENU_WORDS: [(&str, &[&str]); 4] = [
   ("wrap", &["never", "always", "above"]),
   ("move_keys", &["pressed", "repeated"]),
   ("move_sound", &["when_moved", "always"]),
   ("order", &["one_action", "every_key"]),
];

/// The keys that may cancel a menu, in the order of the hardware's bits.
pub const MENU_KEYS: [&str; 12] = [
   "A", "B", "SELECT", "START", "RIGHT", "LEFT", "UP", "DOWN", "R", "L", "X", "Y",
];

/// Fonts a text can choose from with its font control.
pub const MAX_CONTROL_FONTS: usize = 255;

/// Pixels across an arrow image.
pub const ARROW_WIDTH: usize = 8;

/// Most rows of an arrow image, most steps and longest delay.
pub const MAX_ARROW_ROWS: usize = 255;

/// Pixels per side of a frame image: three by three tiles.
pub const FRAME_IMAGE_PIXELS: usize = 24;

/// The image of the arrow that waits for a button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrowImage {
   /// Its palette indices.
   pub image: IndexedImage,
   /// Rows shown at once.
   pub height: usize,
   /// The first row shown in each step.
   pub steps: Vec<usize>,
   /// Frames between two steps.
   pub delay: usize,
}

/// A compiled text box style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledTextBox {
   /// The asset's key.
   pub key: String,
   /// The key of the window's font.
   pub font: u32,
   /// The keys of the fonts a text can choose, by number.
   pub fonts: BTreeMap<usize, u32>,
   /// The window's settings that are given, "typing" and "speedup" (as numbers) always.
   pub window: IndexMap<&'static str, i64>,
   /// The frame's settings that are given.
   pub frame: IndexMap<&'static str, i64>,
   /// The arrow's image.
   pub arrow: Option<ArrowImage>,
   /// The menu's settings that are given, words as their numbers, assets and keys as theirs.
   pub menu: Option<IndexMap<&'static str, i64>>,
   /// The window's colors.
   pub palette: Option<AssetPalette>,
   /// The frame's colors.
   pub frame_palette: Option<AssetPalette>,
   /// The frame's nine tiles.
   pub frame_tiles: Option<Vec<Tile>>,
}

/// The settings of a group: numbers in their ranges.
fn read_numbers(
   group: &Json,
   settings: &[Setting],
   other_keys: &[&str],
   name: &str,
   at: &str,
) -> Outcome<IndexMap<&'static str, i64>> {
   let Some(entries) = group.as_object() else {
      refuse!("{at}: {name} is an object of settings");
   };
   let allowed: Vec<&str> = settings
      .iter()
      .map(|(own, ..)| *own)
      .chain(other_keys.iter().copied())
      .collect();
   check_keys(Some(group), &allowed, &format!("{at}: {name}"))?;
   let mut numbers = IndexMap::new();

   for (key, value) in entries {
      let Some(&(own, lowest, highest)) = settings.iter().find(|(own, ..)| own == key) else {
         continue;
      };

      match value
         .as_integer()
         .filter(|value| (lowest..=highest).contains(value))
      {
         Some(value) => numbers.insert(own, value),
         None => refuse!("{at}: {name} {key} must be {lowest}-{highest}"),
      };
   }

   Ok(numbers)
}

/// The number of a word among some; the first when the key is missing.
fn word_number(group: &Json, key: &str, words: &[&str], name: &str, at: &str) -> Outcome<i64> {
   let found = match group.get(key) {
      None => Some(0),
      Some(word) => words.iter().position(|own| Some(*own) == word.as_text()),
   };
   found
      .map(|number| number as i64)
      .ok_or_else(|| StudioError::new(format!("{at}: {name} {key} is one of {}", words.join(", "))))
}

fn read_image(
   path: Option<&Json>,
   folder: Option<&Path>,
   what: &str,
   at: &str,
) -> Outcome<(String, IndexedImage)> {
   let Some(path) = path.and_then(Json::as_text).filter(|path| is_manifest_path(path)) else {
      let subject = if what == "frame image" {
         what.to_string()
      } else {
         format!("{what} image")
      };
      refuse!("{at}: {subject} is a relative path with '/' separators");
   };
   let Some(folder) = folder else {
      refuse!("{at}: {what} needs the manifest's directory");
   };
   let image = located(png_file::read_indices(&resolved(&folder.join(path))), at)?;
   Ok((path.to_string(), image))
}

/// Keys of an arrow image.
pub const ARROW_KEYS: [&str; 4] = ["delay", "height", "image", "steps"];

/// The menu's setting for the keys that cancel it.
pub const CANCEL_KEYS: &str = "cancel_keys";

/// The menu's setting for the sprite of a list's arrows.
pub const ARROW_SPRITE: &str = "arrow_sprite";

/// Compiles the image of a window's arrow.
pub fn compile_arrow_image(arrow: &Json, folder: Option<&Path>, at: &str) -> Outcome<ArrowImage> {
   if arrow.as_object().is_none() {
      refuse!("{at}: arrow_image is an object ({})", ARROW_KEYS.join(", "));
   }

   check_keys(Some(arrow), &ARROW_KEYS, &format!("{at}: arrow_image"))?;
   let (path, image) = read_image(arrow.get("image"), folder, "arrow_image", at)?;

   if image.w != ARROW_WIDTH || !(1..=MAX_ARROW_ROWS).contains(&image.h) || !has_16_colors(&image) {
      refuse!(
         "{at}: arrow_image {path} must be {ARROW_WIDTH} pixels wide, 1-{MAX_ARROW_ROWS} rows, indices 0-{}",
         PALETTE_ENTRIES - 1
      );
   }

   let rows = image.h;
   let number = |value: &Json| usize::try_from(value.as_integer()?).ok();
   let height = arrow.get("height").map_or(Some(rows), number);
   let Some(height) = height.filter(|height| (1..=rows).contains(height)) else {
      refuse!("{at}: arrow_image height must be 1-{rows}");
   };
   let steps: Option<Vec<usize>> = match arrow.get("steps") {
      None => Some(vec![0]),
      Some(steps) => steps.as_array().and_then(|steps| {
         let row = |step: &Json| number(step).filter(|&row| row < rows);
         steps.iter().map(row).collect()
      }),
   };
   let Some(steps) = steps.filter(|steps| (1..=MAX_ARROW_ROWS).contains(&steps.len())) else {
      refuse!(
         "{at}: arrow_image steps are 1-{MAX_ARROW_ROWS} rows of the image (0-{})",
         rows - 1
      );
   };
   let delay = arrow.get("delay").map_or(Some(0), number);
   let Some(delay) = delay.filter(|&delay| delay <= MAX_ARROW_ROWS) else {
      refuse!("{at}: arrow_image delay must be 0-{MAX_ARROW_ROWS}");
   };
   Ok(ArrowImage {
      image,
      height,
      steps,
      delay,
   })
}

/// The nine tiles of a frame's image.
fn frame_tiles(path: Option<&Json>, folder: Option<&Path>, at: &str) -> Outcome<Vec<Tile>> {
   let (path, image) = read_image(path, folder, "frame image", at)?;

   if (image.w, image.h) != (FRAME_IMAGE_PIXELS, FRAME_IMAGE_PIXELS) || !has_16_colors(&image) {
      refuse!(
         "{at}: frame image {path} must be {FRAME_IMAGE_PIXELS}x{FRAME_IMAGE_PIXELS} pixels, indices 0-{}",
         PALETTE_ENTRIES - 1
      );
   }

   Ok(image.tiles())
}

fn compile_menu(menu: &Json, at: &str) -> Outcome<IndexMap<&'static str, i64>> {
   if menu.as_object().is_none() {
      refuse!("{at}: menu is an object of settings");
   }

   let allowed: Vec<&str> = MENU_SETTINGS
      .iter()
      .map(|(own, ..)| *own)
      .chain(MENU_WORDS.iter().map(|(own, _)| *own))
      .chain([CANCEL_KEYS, ARROW_SPRITE])
      .collect();
   check_keys(Some(menu), &allowed, &format!("{at}: menu"))?;
   let mut compiled = IndexMap::new();

   for (key, lowest, highest) in MENU_SETTINGS {
      if let Some(value) = menu.get(key) {
         match value
            .as_integer()
            .filter(|value| (lowest..=highest).contains(value))
         {
            Some(value) => compiled.insert(key, value),
            None => refuse!("{at}: menu {key} must be {lowest}-{highest}"),
         };
      }
   }

   for (key, words) in MENU_WORDS {
      if menu.has(key) {
         compiled.insert(key, word_number(menu, key, words, "menu", at)?);
      }
   }

   if let Some(keys) = menu.get(CANCEL_KEYS) {
      let bit = |key: &Json| MENU_KEYS.iter().position(|own| Some(*own) == key.as_text());
      let bits: Option<Vec<usize>> = keys.as_array().and_then(|keys| keys.iter().map(bit).collect());
      let Some(bits) = bits else {
         refuse!("{at}: menu cancel_keys lists keys of {}", MENU_KEYS.join(", "));
      };
      compiled.insert(CANCEL_KEYS, bits.into_iter().fold(0, |mask, bit| mask | 1 << bit));
   }

   if let Some(sprite) = menu.get(ARROW_SPRITE) {
      if sprite.as_text().is_none() {
         refuse!("{at}: menu arrow_sprite names a sprite asset (\"sprite:NAME\")");
      }

      compiled.insert(ARROW_SPRITE, reference_key(Some(sprite), at)?.into());
   }

   Ok(compiled)
}

fn font_key(value: Option<&Json>, what: &str, at: &str) -> Outcome<u32> {
   if value.and_then(Json::as_text).is_none() {
      refuse!("{at}: {what} names a font asset (\"font:NAME\")");
   }

   reference_key(value, &format!("{at} {what}"))
}

/// A group of settings without some of its keys, which are given beside it.
fn take_group(asset: &Json, key: &str, taken_keys: &[&str]) -> (Json, IndexMap<String, Json>) {
   let mut group = asset.get(key).cloned().unwrap_or(Json::object([]));
   let taken = taken_keys
      .iter()
      .filter_map(|key| Some((key.to_string(), group.remove(key)?)))
      .collect();
   (group, taken)
}

/// Compiles a text box style.
pub fn compile_text_box(asset: &Json, folder: Option<&Path>, at: &str) -> Outcome<CompiledTextBox> {
   let (window_group, arrow) = take_group(asset, "window", &["arrow_image"]);
   let mut window = read_numbers(
      &window_group,
      &WINDOW_SETTINGS,
      &["typing", "speedup"],
      "window",
      at,
   )?;
   window.insert(
      "typing",
      word_number(&window_group, "typing", &TYPING_WORDS, "window", at)?,
   );
   window.insert(
      "speedup",
      word_number(&window_group, "speedup", &SPEEDUP_WORDS, "window", at)?,
   );
   let (frame_group, art) = take_group(asset, "frame", &["image", "palette"]);
   let frame = read_numbers(&frame_group, &FRAME_SETTINGS, &[], "frame", at)?;
   let mut fonts = BTreeMap::new();

   match asset.get("fonts") {
      None => {}
      Some(Json::Object(named)) => {
         for (number, font) in named {
            let digits = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
            let place = number.parse::<usize>().ok().filter(|_| digits);
            let Some(place) = place.filter(|&place| place < MAX_CONTROL_FONTS) else {
               refuse!(
                  "{at}: fonts: {} is not a Font control number (0-{})",
                  repr_text(number),
                  MAX_CONTROL_FONTS - 1
               );
            };
            fonts.insert(place, font_key(Some(font), &format!("fonts {number}"), at)?);
         }
      }
      Some(_) => refuse!("{at}: fonts maps a Font control's number (\"0\"-\"254\") to a font asset"),
   }

   let arrow = arrow
      .get("arrow_image")
      .filter(|arrow| !arrow.is_null())
      .map(|arrow| compile_arrow_image(arrow, folder, at));
   let arrow = arrow.transpose()?;
   let menu = asset.get("menu").map(|menu| compile_menu(menu, at)).transpose()?;
   let colors = |value: Option<&Json>, what: &str| {
      let read = value.map(|value| read_palette(Some(value), None, &format!("{at} {what}")));
      read.transpose()
   };
   let palette = colors(asset.get("palette"), "palette")?;
   let frame_palette = colors(art.get("palette"), "frame palette")?;
   let image = art.get("image");
   let frame_tiles = image
      .map(|image| frame_tiles(Some(image), folder, at))
      .transpose()?;
   Ok(CompiledTextBox {
      key: asset.text("key").unwrap_or_default().to_string(),
      font: font_key(asset.get("font"), "font", at)?,
      fonts,
      window,
      frame,
      arrow,
      menu,
      palette,
      frame_palette,
      frame_tiles,
   })
}

/// Refuses styles with fonts that are not in the table.
pub fn check_fonts(styles: &[CompiledTextBox], fonts: &[u32]) -> Outcome<()> {
   let check = |key: &u32, at: String| {
      if fonts.contains(key) {
         return Ok(());
      }

      refuse!("{at}: names a font that is no font asset of this manifest")
   };

   for style in styles {
      for (number, font) in &style.fonts {
         check(font, format!("{} fonts {number}", style.key))?;
      }
   }

   styles
      .iter()
      .try_for_each(|style| check(&style.font, style.key.clone()))
}

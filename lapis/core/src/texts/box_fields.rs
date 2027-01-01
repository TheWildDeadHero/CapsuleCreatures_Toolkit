//! The settings of a text box style: which the engine takes, their ranges, words, defaults and descriptions, and a
//! style's own values.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use super::drawing::{self, BANK_COLORS, Pens, checked_color, default_colors, parse_color};
use super::headers::{self, ENCODE_HEADER, VIDEO_HEADER, WINDOW_HEADER};
use super::window::{Speedup, Storage, Typing, WindowSettings};
use crate::compilers::assets::text_box::{
   ArrowImage, FRAME_SETTINGS, SPEEDUP_WORDS, TYPING_WORDS, WINDOW_SETTINGS, compile_arrow_image,
};
use crate::compilers::colors::{Rgb, hex_text};
use crate::compilers::text_encoder::CODE_END;
use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::refuse;

/// Settings a style may leave out for something other than a number.
const OPTIONAL: [&str; 2] = ["char_block", "arrow"];

/// The character block of a window that names none: its layer's own.
const LAYER_CHAR_BLOCK: i64 = 0xFF;

/// The window's defaults the asset compiler writes for settings a style leaves out.
const WINDOW_DEFAULTS: [(&str, i64); 17] = [
   ("bg", 0),
   ("first_tile", 0),
   ("palette_bank", 0),
   ("x", 0),
   ("y", 0),
   ("width", 0),
   ("height", 0),
   ("left", 0),
   ("top", 0),
   ("lines", 1),
   ("ink", 1),
   ("shadow", 2),
   ("background", 0),
   ("frames_per_char", 1),
   ("scroll_speed", 1),
   ("char_delay", 0),
   ("lead_frames", 0),
];

/// Bits of a map cell.
const MAP_CELL_BITS: i64 = 16;

/// The parts of a frame and the parts in a row of its image, when the engine's header does not say.
const DEFAULT_FRAME_COLUMNS: i64 = 3;
/// See [`DEFAULT_FRAME_COLUMNS`].
const DEFAULT_FRAME_PARTS: i64 = 9;

/// The group a setting is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldGroup {
   /// The text's window.
   Window,
   /// The border around it.
   Frame,
}

impl FieldGroup {
   /// Both, in the order they are listed.
   pub const ALL: [Self; 2] = [Self::Window, Self::Frame];

   /// Its key in a style.
   pub fn key(self) -> &'static str {
      match self {
         Self::Window => "window",
         Self::Frame => "frame",
      }
   }

   /// The group a key names.
   pub fn of(key: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|group| group.key() == key)
   }

   fn ranges(self) -> &'static [(&'static str, i64, i64)] {
      match self {
         Self::Window => &WINDOW_SETTINGS,
         Self::Frame => &FRAME_SETTINGS,
      }
   }

   fn struct_name(self) -> &'static str {
      match self {
         Self::Window => "Config",
         Self::Frame => "Frame",
      }
   }
}

/// A setting of a text box style.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
   /// Its group.
   pub group: FieldGroup,
   /// Its key in the group.
   pub name: &'static str,
   /// What it is when a style leaves it out: a number, a word, or nothing for an optional one.
   pub default: Json,
   /// Its lowest value.
   pub low: i64,
   /// Its highest value.
   pub high: i64,
   /// What the engine says about it.
   pub description: String,
   /// The words it takes instead of a number.
   pub words: &'static [&'static str],
   /// Whether leaving it out means something no number does.
   pub is_optional: bool,
}

/// The words of a window's setting that takes some.
fn words_of(group: FieldGroup, name: &str) -> &'static [&'static str] {
   match (group, name) {
      (FieldGroup::Window, "typing") => &TYPING_WORDS,
      (FieldGroup::Window, "speedup") => &SPEEDUP_WORDS,
      _ => &[],
   }
}

type KnownFields = Option<(Rc<str>, Rc<[Field]>)>;

thread_local! {
   static FIELDS: RefCell<KnownFields> = const { RefCell::new(None) };
}

/// The settings the engine takes, the window's first, in the order its header declares them.
pub fn fields() -> Rc<[Field]> {
   let text = headers::text(WINDOW_HEADER);

   if let Some((known, fields)) = FIELDS.with_borrow(Clone::clone)
      && Rc::ptr_eq(&known, &text)
   {
      return fields;
   }

   let fields: Rc<[Field]> = read_fields(&text).into();
   FIELDS.set(Some((text, fields.clone())));
   fields
}

fn read_fields(text: &str) -> Vec<Field> {
   let constants = headers::constants(&[WINDOW_HEADER, VIDEO_HEADER, ENCODE_HEADER]);
   let mut fields = Vec::new();

   for group in FieldGroup::ALL {
      let members = headers::members(text, group.struct_name());
      let worded: &[&'static str] = if group == FieldGroup::Window {
         &["typing", "speedup"]
      } else {
         &[]
      };
      let mut names: Vec<&'static str> = group
         .ranges()
         .iter()
         .map(|(name, ..)| *name)
         .chain(worded.iter().copied())
         .collect();
      let place = |name: &str| members.iter().position(|member| member.name == name);
      names.sort_by_key(|name| place(name).unwrap_or(members.len()));

      for name in names {
         let member = place(name).map(|place| &members[place]);
         let written = member.map(|member| {
            let default = member.default.as_str();
            headers::number(default)
               .or_else(|| constants.get(default.rsplit("::").next()?).copied())
               .unwrap_or(0)
         });
         let listed = WINDOW_DEFAULTS.iter().find(|(own, _)| *own == name);
         let words = words_of(group, name);
         let is_optional = group == FieldGroup::Window && OPTIONAL.contains(&name);
         let (low, high) = group
            .ranges()
            .iter()
            .find(|(own, ..)| *own == name)
            .map_or((0, words.len() as i64 - 1), |&(_, low, high)| (low, high));
         let default = if !words.is_empty() {
            let place = written.and_then(|place| usize::try_from(place).ok());
            words[place.filter(|&place| place < words.len()).unwrap_or(0)].into()
         } else if is_optional {
            Json::Null
         } else {
            listed.map(|(_, value)| *value).or(written).unwrap_or(0).into()
         };
         fields.push(Field {
            group,
            name,
            default,
            low,
            high,
            description: member.map_or(String::new(), |member| member.description.clone()),
            words,
            is_optional,
         });
      }
   }

   fields
}

/// A setting by its name.
pub fn field(group: FieldGroup, name: &str) -> Option<Field> {
   let fields = fields();
   fields
      .iter()
      .find(|field| field.group == group && field.name == name)
      .cloned()
}

/// What the engine and the hardware allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
   /// Most cells of a window.
   pub max_tiles: i64,
   /// Background layers.
   pub layers: i64,
   /// Pixels per side of a cell.
   pub tile: i64,
   /// Cells across and down the screen.
   pub screen: (i64, i64),
   /// Cells per side of a layer's map.
   pub map_cells: i64,
   /// Palette banks a map cell can name.
   pub banks: i64,
   /// The highest tile a map cell can name.
   pub max_tile: i64,
   /// Parts in a row of a frame's image.
   pub frame_columns: i64,
   /// Parts of a frame.
   pub frame_parts: i64,
}

/// Reads the limits from the engine's headers.
pub fn limits() -> Outcome<Limits> {
   const NEEDED: [&str; 8] = [
      "kMaxTiles",
      "kNumBgs",
      "kTileSize",
      "kScreenWidth",
      "kScreenHeight",
      "kScreenBlockTiles",
      "kMapPaletteShift",
      "kMapTileMask",
   ];
   let constants = headers::constants(&[WINDOW_HEADER, VIDEO_HEADER, ENCODE_HEADER]);
   let missing: Vec<&str> = NEEDED
      .into_iter()
      .filter(|name| !constants.contains_key(*name))
      .collect();

   if !missing.is_empty() {
      refuse!(
         "the engine's headers lack {} (text windows came with a newer engine)",
         missing.join(", ")
      );
   }

   let tile = constants["kTileSize"].max(1);
   let or = |name: &str, missing: i64| constants.get(name).copied().unwrap_or(missing);
   Ok(Limits {
      max_tiles: constants["kMaxTiles"],
      layers: constants["kNumBgs"],
      tile,
      screen: (
         constants["kScreenWidth"] / tile,
         constants["kScreenHeight"] / tile,
      ),
      map_cells: constants["kScreenBlockTiles"],
      banks: 1 << (MAP_CELL_BITS - constants["kMapPaletteShift"]).clamp(0, MAP_CELL_BITS),
      max_tile: constants["kMapTileMask"],
      frame_columns: or("kFrameColumns", DEFAULT_FRAME_COLUMNS),
      frame_parts: or("kFrameParts", DEFAULT_FRAME_PARTS),
   })
}

/// A style's value of a setting, or its default.
pub fn value(style: &Json, group: FieldGroup, name: &str) -> Json {
   let given = style.get(group.key()).and_then(|part| part.get(name));
   let field = field(group, name);
   let is_worded = field.as_ref().is_some_and(|field| !field.words.is_empty());
   let fits = |value: &&Json| match &field {
      Some(field) if is_worded => value.as_text().is_some_and(|word| field.words.contains(&word)),
      _ => value.as_integer().is_some(),
   };
   let default = || field.as_ref().map_or(0.into(), |field| field.default.clone());
   given.filter(fits).cloned().unwrap_or_else(default)
}

/// A style's value of a setting as the engine's number.
pub fn number(style: &Json, group: FieldGroup, name: &str) -> i64 {
   match value(style, group, name) {
      Json::Text(word) => words_of(group, name)
         .iter()
         .position(|own| *own == word)
         .map_or(0, |place| place as i64),
      Json::Null if name == "arrow" => CODE_END.into(),
      Json::Null => LAYER_CHAR_BLOCK,
      value => value.as_integer().unwrap_or(0),
   }
}

/// A number of the window.
pub fn window_number(style: &Json, name: &str) -> i64 {
   number(style, FieldGroup::Window, name)
}

/// A number of the frame.
pub fn frame_number(style: &Json, name: &str) -> i64 {
   number(style, FieldGroup::Frame, name)
}

/// The arrow image a style names.
pub fn arrow_image(style: &Json) -> Option<&Json> {
   style
      .get("window")?
      .get("arrow_image")
      .filter(|arrow| arrow.as_object().is_some())
}

/// The frame image a style names.
pub fn frame_image(style: &Json) -> Option<String> {
   style
      .get("frame")?
      .get("image")
      .filter(|image| image.is_true())
      .map(plain)
}

/// A style's arrow image, when it has one that compiles.
pub fn compiled_arrow(style: &Json, folder: &Path) -> Option<ArrowImage> {
   compile_arrow_image(arrow_image(style)?, Some(folder), "").ok()
}

/// A number as a palette entry.
fn entry(number: i64) -> u8 {
   number.rem_euclid(i64::from(u8::MAX) + 1) as u8
}

/// The window a style opens in the game.
pub fn window_settings(style: &Json, folder: &Path) -> WindowSettings {
   let number = |name: &str| window_number(style, name);
   let word = |name: &str| value(style, FieldGroup::Window, name);
   WindowSettings {
      width: number("width"),
      height: number("height"),
      left: number("left"),
      top: number("top"),
      lines: number("lines"),
      ink: entry(number("ink")),
      shadow: entry(number("shadow")),
      background: entry(number("background")),
      frames_per_char: number("frames_per_char"),
      scroll_speed: number("scroll_speed"),
      typing: match word("typing").as_text() {
         Some("counter") => Typing::Counter,
         _ => Typing::Interval,
      },
      char_delay: number("char_delay"),
      speedup: match word("speedup").as_text() {
         Some("per_frame") => Speedup::PerFrame,
         Some("none") => Speedup::None,
         _ => Speedup::Rest,
      },
      lead_frames: number("lead_frames"),
      arrow: Some(entry(number("arrow"))).filter(|&arrow| arrow != CODE_END),
      arrow_image: compiled_arrow(style, folder),
   }
}

/// The memory a style's window takes.
pub fn storage(style: &Json) -> Storage {
   Storage {
      width: window_number(style, "width"),
      height: window_number(style, "height"),
   }
}

/// What a style's preview in the editors has: its colors, its frame.
pub fn preview_data(style: &Json) -> Option<&Json> {
   style
      .get("editor")?
      .get("preview")
      .filter(|preview| preview.as_object().is_some())
}

/// A list of colors as a manifest holds it.
fn color_list(holder: Option<&Json>, key: &str) -> Option<Vec<String>> {
   Some(holder?.list(key)?.iter().map(plain).collect())
}

/// The window's colors a style stores for the game, from entry 1.
pub fn stored_palette(style: &Json) -> Option<Vec<String>> {
   color_list(Some(style), "palette")
}

/// The frame's colors a style stores for the game, from entry 1.
pub fn frame_palette(style: &Json) -> Option<Vec<String>> {
   color_list(style.get("frame"), "palette")
}

/// The sixteen colors of a preview: the stored ones, else the preview's own.
fn colors(style: &Json, stored: Option<Vec<String>>) -> Vec<Rgb> {
   let mut colors = default_colors();
   let mut given = color_list(preview_data(style), "colors").unwrap_or_default();

   if let Some(stored) = stored {
      given.truncate(1);

      if given.is_empty() {
         given.push(hex_text(colors[0]));
      }

      given.extend(stored);
   }

   for (color, text) in colors.iter_mut().zip(given) {
      if let Ok(read) = parse_color(&text) {
         *color = read;
      }
   }

   colors
}

/// The pens of a style's text.
pub fn pens(style: &Json) -> Pens {
   pens_with(style, stored_palette(style))
}

/// The pens of a style's frame.
pub fn frame_pens(style: &Json) -> Pens {
   pens_with(style, frame_palette(style).or_else(|| stored_palette(style)))
}

fn pens_with(style: &Json, stored: Option<Vec<String>>) -> Pens {
   Pens {
      ink: entry(window_number(style, "ink")),
      shadow: entry(window_number(style, "shadow")),
      background: entry(window_number(style, "background")),
      colors: colors(style, stored),
   }
}

/// Checks a list of colors for a manifest: how many it may have, and how each is written.
pub(super) fn checked_list(
   value: &Json,
   fewest: usize,
   most: usize,
   rule: impl Fn() -> String,
) -> Outcome<Json> {
   let Some(colors) = value
      .as_array()
      .filter(|colors| (fewest..=most).contains(&colors.len()))
   else {
      refuse!("{}", rule());
   };
   let colors: Outcome<Vec<String>> = colors.iter().map(|color| checked_color(&plain(color))).collect();
   Ok(Json::array(colors?))
}

/// Colors of a palette bank besides the backdrop.
pub const MOST_COLORS: usize = BANK_COLORS - 1;

/// The colors a new preview starts with, as a manifest writes them.
pub fn new_preview_colors() -> Json {
   Json::array(drawing::default_colors().into_iter().map(hex_text))
}

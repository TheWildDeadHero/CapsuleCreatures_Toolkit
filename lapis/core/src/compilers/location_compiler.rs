//! The location compiler: the named places maps belong to, the banners that show their names, the previews played on
//! entering them, and the transition of warps that name none.

use std::path::Path;

use indexmap::IndexMap;

use super::colors::Color5;
use super::event_compiler::TRANSITIONS;
use super::field_placeholders::{FieldPlaceholders, encode_asset_text};
use super::manifest_paths::resolved;
use super::manifests::{check_keys, integer_or, shown};
use super::png_file;
use super::sequence::{Sequence, SequenceLimits, compile_sequence};
use super::text_encoder::{CODE_CONTROL, CODE_END, CODE_PLACEHOLDER, CodePage, MAX_GLYPH_CODE};
use super::tile::TILE_SIZE;
use super::world::MapFiles;
use super::world::tree::repeated_name;
use crate::error::{Outcome, StudioError, system_message};
use crate::json::{Json, parse, plain, repr, repr_text};
use crate::python_text::stripped;
use crate::refuse;

/// Most characters of a banner: the screen's columns without the frame.
pub const MAX_NAME: usize = 28;

/// Locations of a world.
pub const MAX_LOCATIONS: usize = 255;

/// Banner styles of a world.
pub const MAX_STYLES: usize = 254;

/// Preview sequences of a location.
pub const MAX_PREVIEWS: usize = 8;

/// Longest a banner stays, in frames.
pub const MAX_BANNER_FRAMES: i64 = 65535;

/// Fastest a banner slides.
pub const MAX_BANNER_SLIDE: i64 = 64;

/// The colors of a banner style in the order of its palette, each with what a style without it has.
pub const STYLE_COLORS: [(&str, &str); 4] = [
   ("ink", "#f8f8f8"),
   ("shadow", "#303030"),
   ("fill", "#284878"),
   ("border", "#f8f8f8"),
];

/// How long a banner stays when its style does not say.
pub const DEFAULT_FRAMES: i64 = 120;

/// How fast a banner slides when its style does not say.
pub const DEFAULT_SLIDE: i64 = 8;

/// When a preview is played: on every entry, or on the first visit.
pub const PREVIEW_RULES: [&str; 2] = ["always", "first"];

/// The transition of a world that names none.
pub const DEFAULT_TRANSITION: &str = "fade";

/// Tiles of a side of a banner's frame: corners, edges and the interior.
const FRAME_TILES: usize = 3;

/// Pixels of a side of a banner's frame.
pub const FRAME_SIZE: usize = FRAME_TILES * TILE_SIZE;

/// Colors of a frame besides the transparent one.
const MAX_COLORS: usize = 15;

/// The colors a frame's picture shares with the text on it.
const TEXT_COLORS: usize = 3;

/// Codes of an escape: its own and the one it carries.
const ESCAPE_CODES: usize = 2;

const STYLE_KEYS: &[&str] = &["frame", "ink", "shadow", "fill", "border", "frames", "slide"];
const LOCATION_KEYS: &[&str] = &["name", "banner", "preview"];
const PREVIEW_KEYS: &[&str] = &["show", "sequences"];
const VARIANT_KEYS: &[&str] = &["when", "sequence"];

/// The indices of a tile's pixels, rows first.
type TilePixels = [[u8; TILE_SIZE]; TILE_SIZE];

/// How a banner looks.
#[derive(Clone, Debug)]
pub struct BannerStyle {
   /// Its name.
   pub name: String,
   /// The frame's tiles, rows first; without a picture, a plain box is drawn.
   pub tiles: Option<Vec<TilePixels>>,
   /// The colors after the transparent one, in the game's form.
   pub palette: [u16; MAX_COLORS],
   /// How long it stays.
   pub frames: i64,
   /// How fast it slides.
   pub slide: i64,
}

/// A named place.
#[derive(Clone, Debug)]
pub struct Location {
   /// Its key.
   pub key: String,
   /// Its shown name, encoded.
   pub codes: Vec<u8>,
   /// Its banner style's number.
   pub banner: Option<usize>,
   /// When its preview is played: a place in [`PREVIEW_RULES`].
   pub rule: usize,
   /// Its first preview.
   pub first: usize,
   /// Its previews.
   pub count: usize,
}

/// A sequence played on entering a location.
#[derive(Clone, Debug)]
pub struct Preview {
   /// The encounter conditions that must hold, as bits.
   pub conditions: u32,
   /// What is played.
   pub sequence: Sequence,
}

/// A world's locations.
#[derive(Clone, Debug, Default)]
pub struct WorldLocations {
   /// The banner styles.
   pub styles: Vec<BannerStyle>,
   /// The locations.
   pub locations: Vec<Location>,
   /// The locations' previews.
   pub previews: Vec<Preview>,
   /// The maps' locations.
   pub of_maps: IndexMap<String, usize>,
   /// The transition of warps that name none, as a place in [`TRANSITIONS`].
   pub transition: usize,
}

/// Most cells an encoded name takes: its characters, and each placeholder at its longest.
pub fn name_cells(codes: &[u8], field: Option<&FieldPlaceholders>) -> usize {
   let Some(field) = field else {
      return codes.len() - 1;
   };
   let width_of = |argument: Option<&u8>| {
      let named = field.codes.iter().find(|(_, own)| Some(*own) == argument);
      named
         .and_then(|(name, _)| field.bindings.get(name))
         .map_or(0, |binding| binding.width)
   };
   let mut cells = 0;
   let mut at = 0;

   while let Some(&code) = codes.get(at).filter(|code| **code != CODE_END) {
      match code {
         CODE_PLACEHOLDER => cells += width_of(codes.get(at + 1)),
         CODE_CONTROL => {}
         _ => cells += usize::from(code <= MAX_GLYPH_CODE),
      }

      let is_escape = matches!(code, CODE_CONTROL | CODE_PLACEHOLDER);
      at += if is_escape { ESCAPE_CODES } else { 1 };
   }

   cells
}

/// What the locations of a world are compiled from.
pub struct LocationSource<'a> {
   /// The world manifest.
   pub world: &'a Json,
   /// Its folder.
   pub folder: &'a Path,
   /// The maps' manifests.
   pub maps: &'a MapFiles,
   /// The encounter conditions, in the order of their bits.
   pub conditions: &'a [String],
   /// The characters of names and previews.
   pub code_page: &'a CodePage,
   /// The game's placeholders, when its scripts declare some: names are field texts then.
   pub field: Option<&'a FieldPlaceholders>,
}

/// Compiles a world's locations with their banners and previews.
pub fn compile(source: &LocationSource) -> Outcome<WorldLocations> {
   let world = source.world;
   let transition = match world.get("transition") {
      None => DEFAULT_TRANSITION,
      Some(named) => named.as_text().unwrap_or_default(),
   };
   let Some(transition) = TRANSITIONS.iter().position(|known| *known == transition) else {
      refuse!("world transition: one of {}", TRANSITIONS.join(", "));
   };
   let mut compiled = WorldLocations {
      transition,
      ..WorldLocations::default()
   };
   let empty = Json::object([]);
   let styles = world.get("banner_styles").unwrap_or(&empty).as_object();
   let Some(styles) = styles.filter(|styles| styles.len() <= MAX_STYLES) else {
      refuse!("world banner_styles: an object of up to {MAX_STYLES} styles");
   };

   for (name, style) in styles {
      compiled.styles.push(compile_style(name, style, source.folder)?);
   }

   let locations = world.get("locations").unwrap_or(&empty).as_object();
   let Some(locations) = locations.filter(|locations| locations.len() <= MAX_LOCATIONS) else {
      refuse!("world locations: an object of up to {MAX_LOCATIONS} locations");
   };

   for (key, location) in locations {
      let location = compile_location(key, location, source, &mut compiled)?;
      compiled.locations.push(location);
   }

   let names = locations.iter().map(|(key, location)| {
      let name = location.text("name").unwrap_or_default();
      (format!("location {}", repr_text(key)), name.to_string())
   });

   if let Some(repeated) = repeated_name(names, world) {
      refuse!("{repeated}");
   }

   for (map, (_, manifest)) in source.maps {
      let Some(named) = manifest.get("location") else {
         continue;
      };
      let Some(place) = named.as_text().and_then(|named| locations.get_index_of(named)) else {
         refuse!("map {}: unknown location {}", repr_text(map), repr(named));
      };
      compiled.of_maps.insert(map.clone(), place);
   }

   Ok(compiled)
}

fn compile_style(name: &str, style: &Json, folder: &Path) -> Outcome<BannerStyle> {
   let at = format!("banner style {}", repr_text(name));
   check_keys(Some(style), STYLE_KEYS, &at)?;
   let mut palette = Vec::new();

   for (key, missing) in STYLE_COLORS {
      let missing = missing.into();
      let given = Some(style.get(key).unwrap_or(&missing));
      let Ok(color) = Color5::parse(given, &at) else {
         refuse!("{at} {key}: expected a #rrggbb color, got {}", shown(given));
      };
      palette.push(color.bgr555());
   }

   let frames = integer_or(
      style,
      "frames",
      DEFAULT_FRAMES,
      (1, MAX_BANNER_FRAMES),
      &format!("{at} frames"),
   )?;
   let slide = integer_or(
      style,
      "slide",
      DEFAULT_SLIDE,
      (1, MAX_BANNER_SLIDE),
      &format!("{at} slide"),
   )?;
   let tiles = match style.get("frame") {
      None => None,
      Some(frame) => {
         palette.truncate(TEXT_COLORS);
         let path = resolved(&folder.join(plain(frame)));
         Some(read_frame(&path, &mut palette, &at)?)
      }
   };
   let mut colors = [0; MAX_COLORS];
   colors[..palette.len()].copy_from_slice(&palette);
   Ok(BannerStyle {
      name: name.to_string(),
      tiles,
      palette: colors,
      frames,
      slide,
   })
}

/// Reads a banner's frame as its tiles. Its new colors are added to the palette.
fn read_frame(path: &Path, palette: &mut Vec<u16>, at: &str) -> Outcome<Vec<TilePixels>> {
   let shown = path.display();
   let image = png_file::read(path)
      .map_err(|e| StudioError::new(format!("{at}: cannot read frame {shown}: {}", e.message())))?;

   if (image.w, image.h) != (FRAME_SIZE, FRAME_SIZE) {
      refuse!(
         "{at}: a banner frame is {FRAME_SIZE}x{FRAME_SIZE} (3x3 tiles), not {}x{}",
         image.w,
         image.h
      );
   }

   let mut tiles = vec![TilePixels::default(); FRAME_TILES * FRAME_TILES];

   for (pixel, color) in image.colors().enumerate() {
      let Some(color) = color.map(Color5::bgr555) else {
         continue;
      };
      // Of two text colors that are the same, the later one's number counts.
      let known = palette.iter().rposition(|known| *known == color);
      let place = match known {
         Some(place) => place,
         None if palette.len() >= MAX_COLORS => {
            refuse!("{at}: frame {shown} has more than {MAX_COLORS} colors (ink, shadow and fill included)")
         }
         None => {
            palette.push(color);
            palette.len() - 1
         }
      };
      let (x, y) = (pixel % FRAME_SIZE, pixel / FRAME_SIZE);
      let tile = &mut tiles[y / TILE_SIZE * FRAME_TILES + x / TILE_SIZE];
      tile[y % TILE_SIZE][x % TILE_SIZE] = place as u8 + 1;
   }

   Ok(tiles)
}

/// Compiles a location; its previews are added to the world's.
fn compile_location(
   key: &str,
   location: &Json,
   source: &LocationSource,
   compiled: &mut WorldLocations,
) -> Outcome<Location> {
   let at = format!("location {}", repr_text(key));
   check_keys(Some(location), LOCATION_KEYS, &at)?;
   let Some(name) = location.text("name").filter(|name| !stripped(name).is_empty()) else {
      refuse!("{at}: needs a name");
   };
   let codes = encode_asset_text(location.get("name"), &at, source.code_page, source.field)?;
   let cells = name_cells(&codes, source.field);

   if cells > MAX_NAME {
      refuse!(
         "{at}: name {} is {cells} characters; a banner fits {MAX_NAME}",
         repr_text(name)
      );
   }

   let banner = match location.get("banner") {
      None => None,
      Some(named) => {
         let is_named = |style: &BannerStyle| Some(style.name.as_str()) == named.as_text();
         let Some(place) = compiled.styles.iter().position(is_named) else {
            refuse!("{at}: unknown banner style {}", repr(named));
         };
         Some(place)
      }
   };
   let first = compiled.previews.len();
   let mut rule = 0;

   if let Some(preview) = location.get("preview") {
      let at = format!("{at} preview");
      check_keys(Some(preview), PREVIEW_KEYS, &at)?;
      let show = match preview.get("show") {
         None => Some(0),
         Some(show) => PREVIEW_RULES
            .iter()
            .position(|rule| Some(*rule) == show.as_text()),
      };
      let Some(show) = show else {
         refuse!("{at}: show is always or first");
      };
      rule = show;
      let variants = preview.entries("sequences");

      if !(1..=MAX_PREVIEWS).contains(&variants.len()) {
         refuse!("{at}: sequences must list 1-{MAX_PREVIEWS} entries");
      }

      for (index, variant) in variants.iter().enumerate() {
         let variant = compile_preview(variant, source, &format!("{at} {}", index + 1))?;
         compiled.previews.push(variant);
      }
   }

   Ok(Location {
      key: key.to_string(),
      codes,
      banner,
      rule,
      first,
      count: compiled.previews.len() - first,
   })
}

fn compile_preview(variant: &Json, source: &LocationSource, at: &str) -> Outcome<Preview> {
   check_keys(Some(variant), VARIANT_KEYS, at)?;
   let when = match variant.get("when") {
      Some(Json::Array(when)) => when.as_slice(),
      Some(when @ Json::Text(_)) => std::slice::from_ref(when),
      _ => &[],
   };
   let mut conditions = 0;

   for name in when {
      let mut known = source.conditions.iter();
      let Some(place) = known.position(|known| Some(known.as_str()) == name.as_text()) else {
         refuse!(
            "{at}: unknown condition {} (world encounter_conditions)",
            repr(name)
         );
      };
      conditions |= 1 << place;
   }

   let file = variant.get("sequence").map(plain).unwrap_or_default();
   let path = resolved(&source.folder.join(file));
   let text = std::fs::read_to_string(&path).map_err(|e| {
      let (file, why) = (path.display(), system_message(&e, &path));
      StudioError::new(format!("{at}: cannot read {file}: {why}"))
   })?;
   let name = path.file_name().unwrap_or_default().display();
   let sequence = parse(&text)
      .map_err(|e| StudioError::new(e.to_string()))
      .and_then(|manifest| compile_sequence(&manifest, SequenceLimits::default(), source.code_page))
      .map_err(|e| StudioError::new(format!("{at}: {name} does not compile: {}", e.message())))?;
   Ok(Preview { conditions, sequence })
}

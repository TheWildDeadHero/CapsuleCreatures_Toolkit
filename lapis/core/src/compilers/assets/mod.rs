//! Compiles asset manifests: backgrounds, sprites, texts, lists, fonts, doors, text boxes and the graphics of
//! full-screen scenes, with the manifests it includes and its text tables.

pub mod background;
pub mod door;
pub mod images;
pub mod includes;
pub mod screen;
pub mod sprite;
pub mod sprite_grid;
pub mod table_text;
pub mod text_box;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use indexmap::IndexMap;

pub use background::{BackgroundMap, CompiledBackground};
pub use door::{
   CompiledDoor, DIRECTIONS, DOOR_CLOSED, DoorShow, DoorStep, MAP_TILES, MAX_DOOR_CELLS, MAX_MAP_LAYERS,
   compile_door, sheet_tiles,
};
pub use includes::{TableText, Wrap, expand, load_text_table, read_text_table, select_language};
pub use screen::{
   BitsPerPixel, CompiledPalette, CompiledTilemap, CompiledTiles, MAX_SCREEN_COLORS, compile_tiles,
};
pub use sprite::{CompiledSprite, OBJECT_SIZES, SpriteAnimation};
pub use sprite_grid::{DIRECTION_GRID, GridFacts, expand_grid};
pub use table_text::{
   DEFAULT_BOX_LINES, FitLine, FitReport, compile_table_texts, glyphs_of, measure_lines, wrap_codes,
};
pub use text_box::{
   ArrowImage, CompiledTextBox, FRAME_IMAGE_PIXELS, FRAME_SETTINGS, MENU_KEYS, MENU_SETTINGS, MENU_WORDS,
   SPEEDUP_WORDS, TYPING_WORDS, WINDOW_SETTINGS, check_fonts, compile_arrow_image, compile_text_box,
};

use super::colors::Color5;
use super::field_placeholders::{FieldPlaceholders, encode_asset_text};
use super::font_compiler::{CompiledFont, compile_font_file};
use super::manifests::{check_keys, list_without_extensions, reference_key, shown};
use super::pixel_image::PixelImage;
use super::quantizer::MAX_COLORS;
use super::text_encoder::CodePage;
use crate::documents::ASSETS_SCHEMA;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// Entries of a palette, the see-through one included.
pub const PALETTE_ENTRIES: usize = MAX_COLORS + 1;

/// Most assets of a list.
const MAX_LIST_ITEMS: usize = 0xFFFF;

/// A palette of 16 colors; the first is see-through.
pub type AssetPalette = [Color5; PALETTE_ENTRIES];

/// Images in memory by their manifest paths (an editor's unsaved ones).
pub type ImagesInMemory = IndexMap<String, Rc<PixelImage>>;

/// The kinds of assets, in the engine's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssetKind {
   /// An image for a background layer.
   Background,
   /// Frames and animations of an object.
   Sprite,
   /// A text.
   Text,
   /// An ordered list of assets.
   List,
   /// A proportional font.
   Font,
   /// A door's animation.
   Door,
   /// A text box style.
   TextBox,
   /// Tiles of a full-screen scene.
   Tiles,
   /// A map of a full-screen scene.
   Tilemap,
   /// Colors of a full-screen scene.
   Palette,
}

impl AssetKind {
   /// Every kind, in the order messages list them.
   pub const LISTED: [Self; 10] = [
      Self::Background,
      Self::Sprite,
      Self::Text,
      Self::List,
      Self::Font,
      Self::Door,
      Self::TextBox,
      Self::Tiles,
      Self::Tilemap,
      Self::Palette,
   ];

   /// The kind's name in a manifest.
   pub fn name(self) -> &'static str {
      match self {
         Self::Background => "background",
         Self::Sprite => "sprite",
         Self::Text => "text",
         Self::List => "list",
         Self::Font => "font",
         Self::Door => "door",
         Self::TextBox => "text_box",
         Self::Tiles => "tiles",
         Self::Tilemap => "tilemap",
         Self::Palette => "palette",
      }
   }

   /// The kind a manifest names.
   pub fn of(asset: &Json) -> Option<Self> {
      let name = asset.text("kind")?;
      Self::LISTED.into_iter().find(|kind| kind.name() == name)
   }

   /// The keys such an asset may have.
   pub fn keys(self) -> &'static [&'static str] {
      match self {
         Self::Background => &[
            "key", "kind", "palette", "affine", "size", "fill", "priority", "shapes",
         ],
         Self::Sprite => &[
            "key",
            "kind",
            "palette",
            "width",
            "height",
            "frames",
            "animations",
            "stream",
            "steps",
            "layout",
            "grid",
            "rows",
            "columns",
         ],
         Self::Text => &["key", "kind", "text"],
         Self::List => &["key", "kind", "items"],
         Self::Font => &["key", "kind", "font"],
         Self::Door => &[
            "key",
            "kind",
            "cells",
            "show",
            "layers",
            "sheet",
            "frame_tiles",
            "load_at",
            "entries",
            "frames",
            "open",
            "close",
            "sounds",
            "exit",
         ],
         Self::TextBox => &[
            "key", "kind", "font", "fonts", "window", "frame", "menu", "palette",
         ],
         Self::Tiles => &[
            "key", "kind", "data", "bpp", "shapes", "width", "height", "fill", "block", "columns",
         ],
         Self::Tilemap => &["key", "kind", "data", "cells", "affine", "columns"],
         Self::Palette => &["key", "kind", "colors"],
      }
   }
}

/// An entry of the asset table.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetEntry {
   /// The asset's 32-bit key; the table is sorted by it.
   pub key: u32,
   /// What it is.
   pub kind: AssetKind,
   /// Its place among the assets of its kind.
   pub index: usize,
   /// Its key as text.
   pub name: String,
}

/// A list of assets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledList {
   /// The assets' keys.
   pub keys: Vec<u32>,
   /// The keys as text.
   pub items: Vec<String>,
}

/// A compiled manifest: the asset table and the assets by kind.
#[derive(Clone, Debug, Default)]
pub struct CompiledAssets {
   /// The table.
   pub entries: Vec<AssetEntry>,
   /// Backgrounds.
   pub backgrounds: Vec<CompiledBackground>,
   /// Sprites.
   pub sprites: Vec<CompiledSprite>,
   /// Texts, as codes that end with the end code.
   pub texts: Vec<Vec<u8>>,
   /// Lists.
   pub lists: Vec<CompiledList>,
   /// Fonts.
   pub fonts: Vec<CompiledFont>,
   /// Doors.
   pub doors: Vec<CompiledDoor>,
   /// Text box styles.
   pub text_boxes: Vec<CompiledTextBox>,
   /// Tiles of full-screen scenes.
   pub tiles: Vec<CompiledTiles>,
   /// Maps of full-screen scenes.
   pub tilemaps: Vec<CompiledTilemap>,
   /// Colors of full-screen scenes.
   pub palettes: Vec<CompiledPalette>,
   /// How the text tables' texts fit their boxes.
   pub fit: FitReport,
}

/// What assets are compiled with.
#[derive(Clone, Copy)]
pub struct AssetSources<'a> {
   /// The manifest's folder; image files cannot be read without it.
   pub folder: Option<&'a Path>,
   /// Images used instead of the files.
   pub images: Option<&'a ImagesInMemory>,
   /// The game's code page.
   pub page: &'a CodePage,
   /// The game's own placeholders; without them braces are plain characters.
   pub field: Option<&'a FieldPlaceholders>,
   /// The language whose text tables are taken; the manifest's own choice when not given.
   pub language: Option<&'a str>,
}

impl<'a> AssetSources<'a> {
   /// The files of a folder, with a code page.
   pub fn new(folder: Option<&'a Path>, page: &'a CodePage) -> Self {
      Self {
         folder,
         images: None,
         page,
         field: None,
         language: None,
      }
   }
}

/// Resolves an asset's palette: a list of up to 15 colors, or the name of one of the manifest's palettes.
fn read_palette(value: Option<&Json>, named: Option<&Json>, at: &str) -> Outcome<AssetPalette> {
   let listed = match value {
      Some(Json::Text(name)) => match named.and_then(|named| named.get(name)) {
         Some(palette) => Some(palette),
         None => refuse!("{at}: unknown palette {}", repr_text(name)),
      },
      other => other,
   };
   let Some(colors) = listed
      .and_then(Json::as_array)
      .filter(|colors| (1..=MAX_COLORS).contains(&colors.len()))
   else {
      refuse!("{at}: palette needs 1-{MAX_COLORS} colors (entries 1-{MAX_COLORS})");
   };
   let mut palette = AssetPalette::default();

   for (entry, color) in palette[1..].iter_mut().zip(colors) {
      *entry = Color5::parse(Some(color), at)?;
   }

   Ok(palette)
}

/// Refuses a key that is in the table already.
fn note_key(seen: &mut IndexMap<u32, String>, key: u32, name: &str, at: &str) -> Outcome<()> {
   if let Some(known) = seen.get(&key) {
      refuse!("{at}: key collides with {}", repr_text(known));
   }

   seen.insert(key, name.to_string());
   Ok(())
}

/// Compiles every asset of a manifest.
pub fn compile_manifest(manifest: &Json, sources: &AssetSources) -> Outcome<CompiledAssets> {
   if manifest.text("schema") != Some(ASSETS_SCHEMA) {
      refuse!("schema must be '{ASSETS_SCHEMA}'");
   }

   let (mut merged, texts) = expand(manifest, sources.folder.unwrap_or(Path::new(".")))?;
   list_without_extensions(&mut merged, "assets");
   let texts = select_language(texts, &merged, sources.language)?;
   let mut compiled = CompiledAssets::default();
   let mut seen = IndexMap::new();

   for (name, codes) in compile_table_texts(&texts, sources.page, sources.field, &mut compiled.fit)? {
      let key = reference_key(Some(&name.as_str().into()), &name)?;
      note_key(&mut seen, key, &name, &name)?;
      compiled.entries.push(AssetEntry {
         key,
         kind: AssetKind::Text,
         index: compiled.texts.len(),
         name,
      });
      compiled.texts.push(codes);
   }

   for (number, asset) in merged.entries("assets").iter().enumerate() {
      let at = format!("asset {number} ({})", shown(asset.get("key")));
      let Some(kind) = AssetKind::of(asset) else {
         let known: Vec<&str> = AssetKind::LISTED.iter().map(|kind| kind.name()).collect();
         refuse!("{at}: kind must be one of {}", known.join(", "));
      };
      check_keys(Some(asset), kind.keys(), &at)?;
      let key = reference_key(asset.get("key"), &at)?;
      let name = asset.text("key").unwrap_or_default().to_string();
      note_key(&mut seen, key, &name, &at)?;
      let index = compiled.add(kind, asset, merged.get("palettes"), sources, &at)?;
      compiled.entries.push(AssetEntry {
         key,
         kind,
         index,
         name,
      });
   }

   compiled.entries.sort();
   let fonts: Vec<u32> = compiled
      .entries
      .iter()
      .filter(|entry| entry.kind == AssetKind::Font)
      .map(|entry| entry.key)
      .collect();
   check_fonts(&compiled.text_boxes, &fonts)?;
   Ok(compiled)
}

/// Adds a value and gives its place.
fn pushed<T>(all: &mut Vec<T>, value: T) -> usize {
   all.push(value);
   all.len() - 1
}

impl CompiledAssets {
   /// Compiles one asset, and gives its place among the ones of its kind.
   fn add(
      &mut self,
      kind: AssetKind,
      asset: &Json,
      named: Option<&Json>,
      sources: &AssetSources,
      at: &str,
   ) -> Outcome<usize> {
      let folder = sources.folder;
      Ok(match kind {
         AssetKind::Background => {
            let first = self.backgrounds.len();
            self
               .backgrounds
               .extend(background::compile(asset, named, first, at)?);
            first
         }
         AssetKind::Sprite => {
            let grid_keys = ["grid", "rows", "columns"];
            let layout = asset.given("layout");

            if layout.is_some_and(|layout| layout.as_text() != Some(DIRECTION_GRID)) {
               refuse!("{at}: layout is '{DIRECTION_GRID}' (or left out)");
            }

            if let Some(key) = grid_keys.iter().find(|key| layout.is_none() && asset.has(key)) {
               refuse!("{at}: {key} belongs to a direction grid (\"layout\": \"{DIRECTION_GRID}\")");
            }

            let sprite = if layout.is_some() {
               sprite_grid::compile(asset, named, sources, at)?
            } else {
               sprite::compile(asset, named, sources, at)?
            };
            pushed(&mut self.sprites, sprite)
         }
         AssetKind::Text => {
            let codes = encode_asset_text(asset.get("text"), at, sources.page, sources.field)?;
            pushed(&mut self.texts, codes)
         }
         AssetKind::List => pushed(&mut self.lists, compile_list(asset, at)?),
         AssetKind::Font => {
            let Some(path) = asset.text("font") else {
               refuse!("{at}: a font asset names its capsule.font/2 file");
            };
            let file = folder
               .unwrap_or(Path::new("."))
               .join(path)
               .components()
               .collect::<PathBuf>();
            let font =
               compile_font_file(&file, sources.page).map_err(|e| StudioError::new(format!("{at}: {e}")))?;
            pushed(&mut self.fonts, font)
         }
         AssetKind::Door => pushed(&mut self.doors, compile_door(asset, folder, at)?),
         AssetKind::TextBox => pushed(&mut self.text_boxes, compile_text_box(asset, folder, at)?),
         AssetKind::Tiles => pushed(&mut self.tiles, compile_tiles(asset, folder, at)?),
         AssetKind::Tilemap => pushed(&mut self.tilemaps, screen::compile_tilemap(asset, folder, at)?),
         AssetKind::Palette => pushed(&mut self.palettes, screen::compile_palette(asset, at)?),
      })
   }
}

fn compile_list(asset: &Json, at: &str) -> Outcome<CompiledList> {
   let Some(items) = asset
      .list("items")
      .filter(|items| (1..=MAX_LIST_ITEMS).contains(&items.len()))
   else {
      refuse!("{at}: a list needs 1-{MAX_LIST_ITEMS} asset keys");
   };
   let keys: Outcome<Vec<u32>> = items
      .iter()
      .enumerate()
      .map(|(i, item)| reference_key(Some(item), &format!("{at} item {i}")))
      .collect();
   Ok(CompiledList {
      keys: keys?,
      items: items.iter().map(plain).collect(),
   })
}

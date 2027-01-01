//! Compiles a tileset manifest (capsule.tileset/2): draws its sheets, resolves its metatiles and tile animations, and
//! refuses what the engine's map compiler refuses.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::colors::{Color5, parse_rgb};
use super::manifests::{check_keys, flag, integer, integer_or, is_absolute, list, shown, strip};
use super::pixel_image::{IndexedImage, PixelImage};
use super::quantizer::{MAX_COLORS, index_image, make_palette};
use super::tile::{FLIP_H, FLIP_V, TILE_SIZE};
use super::tileset::{
   AnimationTarget, FixedPlace, Metatile, Palette, Sheet, TileAnimation, TileRef, Tileset,
};
use super::{png_file, shape_canvas};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr_text};
use crate::refuse;
use crate::worlds::format::{MAX_PALETTES, MAX_TILES, METATILE_TILES, TILESET_SCHEMA};

mod animations;

/// Largest side of a shape sheet, pixels.
const MAX_SHEET_SIZE: i64 = 1024;

/// Most tiles per animation frame.
pub const MAX_ANIMATION_TILES: i64 = 32;

/// Fewest frames of an animation.
const MIN_ANIMATION_FRAMES: usize = 2;

/// Most frames of an animation.
pub const MAX_ANIMATION_FRAMES: usize = 255;

/// Screen frames per animation frame when none are given.
pub const DEFAULT_ANIMATION_PERIOD: i64 = 16;

/// Most screen frames per animation frame.
pub const MAX_ANIMATION_PERIOD: i64 = 255;

/// Targets of an animation besides its first one, and of a whole map.
pub const MAX_ANIMATION_TARGETS: usize = 64;

/// Colors of a palette bank, the transparent one included.
pub const BANK_COLORS: usize = MAX_COLORS + 1;

/// Highest palette index of a 4bpp pixel.
pub const MAX_PIXEL_4BPP: u8 = MAX_COLORS as u8;

/// Highest map entry.
pub const MAX_ENTRY: i64 = 0xFFFF;

/// Animation flag: no frame is loaded at map entry.
const FROM_SHEET: i64 = 1;

/// Animation flag: a map shift loads the map's own tiles again.
const RELOAD_ON_SHIFT: i64 = 2;

/// Animation flag: a map shift starts it over.
const RESTART_ON_SHIFT: i64 = 4;

/// What a map shift does to an animation, as flag bits.
pub const ON_SHIFT: [(&str, i64); 3] = [
   ("keep", 0),
   ("reload", RELOAD_ON_SHIFT),
   ("restart", RELOAD_ON_SHIFT | RESTART_ON_SHIFT),
];

/// The palette of an image sheet chosen from its colors.
pub const AUTO_PALETTE: &str = "auto";

/// Before the name of the sheet whose palette is shared.
const SHARED_PALETTE_MARK: char = '@';

const TILESET_KEYS: &[&str] = &[
   "schema",
   "id",
   "sheets",
   "metatiles",
   "animations",
   "place",
   "palettes",
];
/// Keys of a fixed tileset's place, in the order the commands list them.
pub const PLACE_KEYS: &[&str] = &["sheet", "tile", "tiles", "palette", "palettes"];
const SHEET_KEYS: &[&str] = &[
   "name",
   "palette",
   "image",
   "size",
   "shapes",
   "transparent",
   "indexed",
];
const FIXED_SHEET_KEYS: &[&str] = &["name", "image", "indexed"];
const METATILE_KEYS: &[&str] = &["name", "tiles"];
const FIXED_METATILE_KEYS: &[&str] = &["name", "entries"];
/// Keys of an animation.
pub const ANIMATION_KEYS: &[&str] = &[
   "name",
   "tiles",
   "count",
   "frames",
   "period",
   "phase",
   "from_sheet",
   "on_shift",
   "targets",
];
/// Keys of a fixed tileset's animation.
pub const FIXED_ANIMATION_KEYS: &[&str] = &[
   "name",
   "at",
   "count",
   "frames",
   "period",
   "phase",
   "from_sheet",
   "on_shift",
   "targets",
];
/// Keys of an animation's target.
pub const TARGET_KEYS: &[&str] = &["tiles", "offset", "phase"];
/// Keys of a fixed tileset's animation target.
pub const FIXED_TARGET_KEYS: &[&str] = &["at", "offset", "phase"];

/// Images a tileset names that are not in files yet, by their paths in the manifest.
pub type ImportedImages = HashMap<String, PixelImage>;

/// Compiles a tileset by its name in the world and its manifest file (image paths are relative to it).
pub fn compile(name: &str, path: &Path, source: &Json) -> Outcome<Tileset> {
   compile_with(name, path, source, &ImportedImages::new())
}

/// Compiles a tileset whose imported images may not be written yet.
pub fn compile_with(name: &str, path: &Path, source: &Json, imported: &ImportedImages) -> Outcome<Tileset> {
   let at = format!("tileset {}", repr_text(name));
   let manifest = strip(source);
   check_keys(Some(&manifest), TILESET_KEYS, &at)?;

   if manifest.text("schema") != Some(TILESET_SCHEMA) {
      refuse!("{at}: schema must be '{TILESET_SCHEMA}'");
   }

   let folder = path.parent().unwrap_or(Path::new("")).to_path_buf();
   let tileset = Tileset {
      name: name.to_string(),
      ..Tileset::default()
   };
   let mut compiler = TilesetCompiler {
      tileset,
      manifest: &manifest,
      folder,
      imported,
      at: &at,
   };

   if manifest.has("place") {
      compiler.compile_place()?;
      compiler.compile_fixed_metatiles()?;
   } else if manifest.has("palettes") {
      refuse!("{at}: palettes belong to a fixed tileset (one with \"place\")");
   } else {
      compiler.compile_sheets()?;
      compiler.compile_metatiles()?;
   }

   compiler.compile_animations()?;
   Ok(compiler.tileset)
}

struct TilesetCompiler<'a> {
   tileset: Tileset,
   manifest: &'a Json,
   folder: PathBuf,
   imported: &'a ImportedImages,
   at: &'a str,
}

/// A palette bank filled up with black.
fn padded(colors: &[Color5]) -> Palette {
   std::array::from_fn(|i| colors.get(i).copied().unwrap_or_default())
}

/// Whether a sheet uses another one's palette.
fn shares_palette(spec: &Json) -> bool {
   spec
      .text("palette")
      .is_some_and(|palette| palette.starts_with(SHARED_PALETTE_MARK))
}

fn check_size(path: &str, w: usize, h: usize, at: &str) -> Outcome<()> {
   if !w.is_multiple_of(TILE_SIZE) || !h.is_multiple_of(TILE_SIZE) || w == 0 || h == 0 {
      refuse!("{at}: {path} is {w}x{h}; sizes are multiples of {TILE_SIZE}");
   }

   Ok(())
}

impl TilesetCompiler<'_> {
   // -- sheets -------------------------------------------------------------------------------------------------------

   fn list(&self, key: &str) -> Outcome<&'_ [Json]> {
      list(self.manifest, key, &format!("{}: {key} must be a list", self.at))
   }

   fn compile_sheets(&mut self) -> Outcome<()> {
      let mut specs: IndexMap<String, &Json> = IndexMap::new();
      let manifest = self.manifest;

      for (i, spec) in list(manifest, "sheets", &format!("{}: sheets must be a list", self.at))?
         .iter()
         .enumerate()
      {
         let at = format!("{} sheet {i}", self.at);
         check_keys(Some(spec), SHEET_KEYS, &at)?;
         let Some(name) = spec
            .text("name")
            .filter(|name| !name.is_empty() && !name.contains([':', '/']))
         else {
            refuse!("{at}: needs a name without ':' or '/'");
         };

         if specs.insert(name.to_string(), spec).is_some() {
            refuse!("{at}: duplicate sheet {}", repr_text(name));
         }
      }

      let mut owners: IndexMap<&str, String> = IndexMap::new();

      for name in specs.keys() {
         owners.insert(name, self.palette_owner(&specs, name)?);
      }

      let mut loaded: HashMap<&str, PixelImage> = HashMap::new();

      for (name, spec) in &specs {
         if let Some(image) = self.load_sheet(spec, &self.sheet_at(name))? {
            loaded.insert(name, image);
         }
      }

      let mut color_count: HashMap<String, usize> = HashMap::new();

      for owner in owners.values() {
         if color_count.contains_key(owner) {
            continue;
         }

         let members = owners
            .iter()
            .filter(|(_, other)| *other == owner)
            .map(|(name, _)| *name)
            .collect::<Vec<_>>();
         let colors = sheet_palette(specs[owner], &members, &loaded, &self.sheet_at(owner))?;
         color_count.insert(owner.clone(), colors.len());
         self
            .tileset
            .palettes
            .insert(self.group_of(owner), padded(&colors));
      }

      for (name, spec) in &specs {
         let owner = &owners[name.as_str()];
         let group = self.group_of(owner);
         let count = color_count[owner];
         let image = match loaded.get(name.as_str()) {
            Some(image) => index_image(image, &self.tileset.palettes[&group][..count]),
            None => draw_shapes(spec, specs[owner], count, &self.sheet_at(name))?,
         };
         self.tileset.sheets.insert(
            name.clone(),
            Sheet {
               name: name.clone(),
               group,
               image,
            },
         );
      }

      if let Some((name, _)) = specs.iter().find(|(_, spec)| spec.has("indexed")) {
         refuse!(
            "{}: indexed sheets belong to a fixed tileset (\"place\")",
            self.sheet_at(name)
         );
      }

      Ok(())
   }

   fn sheet_at(&self, name: &str) -> String {
      format!("{} sheet {}", self.at, repr_text(name))
   }

   fn group_of(&self, sheet: &str) -> String {
      format!("{}/{sheet}", self.tileset.name)
   }

   /// The sheet whose palette a sheet uses: its own, or the one "@other" names.
   fn palette_owner(&self, specs: &IndexMap<String, &Json>, name: &str) -> Outcome<String> {
      let palette = specs[name].text("palette").unwrap_or_default();
      let Some(target) = palette.strip_prefix(SHARED_PALETTE_MARK) else {
         return Ok(name.to_string());
      };

      if specs.get(target).is_none_or(|other| shares_palette(other)) {
         refuse!(
            "{}: '@{target}' must name a sheet with its own palette",
            self.sheet_at(name)
         );
      }

      Ok(target.to_string())
   }

   /// The image of an image sheet; nothing for a shape sheet.
   fn load_sheet(&mut self, spec: &Json, at: &str) -> Outcome<Option<PixelImage>> {
      let transparent = spec.given("transparent");

      if !spec.has("image") {
         if transparent.is_some() {
            refuse!("{at}: only image sheets take a transparent color (shape sheets use entry 0)");
         }

         return Ok(None);
      }

      if spec.has("shapes") || spec.has("size") {
         refuse!("{at}: an image sheet has no size or shapes");
      }

      let Some(path) = spec.text("image").filter(|path| !is_absolute(path)) else {
         refuse!("{at}: image paths are relative to the tileset");
      };

      let mut image = match self.imported.get(path) {
         Some(image) => image.clone(),
         None => self.read(path, at, png_file::read)?,
      };
      check_size(path, image.w, image.h, at)?;

      if transparent.is_some() {
         let Some(key) = transparent.and_then(Json::as_text).and_then(parse_rgb) else {
            refuse!(
               "{at}: transparent is a color like \"#ff00ff\", got {}",
               shown(transparent)
            );
         };
         image.key_out(key);
      }

      Ok(Some(image))
   }

   fn read<T>(&mut self, path: &str, at: &str, reader: fn(&Path) -> Outcome<T>) -> Outcome<T> {
      let full = self.folder.join(path);
      let result = reader(&full).map_err(|e| StudioError::new(format!("{at}: {e}")));
      self.tileset.files.push(full);
      result
   }

   // -- metatiles ----------------------------------------------------------------------------------------------------

   fn compile_metatiles(&mut self) -> Outcome<()> {
      let mut metatiles = IndexMap::new();

      for (i, given) in self.list("metatiles")?.iter().enumerate() {
         let at = format!("{} metatile {i}", self.at);
         check_keys(Some(given), METATILE_KEYS, &at)?;
         let Some(name) = given
            .text("name")
            .filter(|name| !name.is_empty() && !name.contains('/'))
         else {
            refuse!("{at}: needs a name without '/'");
         };

         if metatiles.contains_key(name) {
            refuse!("{at}: duplicate metatile {}", repr_text(name));
         }

         let mut tiles: [Option<TileRef>; METATILE_TILES] = Default::default();

         if let Some(listed) = given.get("tiles") {
            let Some(refs) = listed.as_array().filter(|refs| refs.len() == METATILE_TILES) else {
               refuse!(
                  "{at}: tiles needs 4 tile references (top-left, top-right, bottom-left, bottom-right)"
               );
            };

            for (target, value) in tiles.iter_mut().zip(refs) {
               *target = self.parse_ref(Some(value), &format!("{at} tiles"))?;
            }
         }

         metatiles.insert(name.to_string(), Metatile::Packed(tiles));
      }

      self.tileset.metatiles = metatiles;
      Ok(())
   }

   /// A "sheet:index" reference, with an optional h, v or hv ending (nothing: transparent).
   fn parse_ref(&self, value: Option<&Json>, at: &str) -> Outcome<Option<TileRef>> {
      let Some(value) = value.filter(|value| !value.is_null()) else {
         return Ok(None);
      };
      let Some((name, tile)) = value.as_text().and_then(|text| text.split_once(':')) else {
         refuse!(
            "{at}: tile references look like 'sheet:12' or 'sheet:12hv', got {}",
            shown(Some(value))
         );
      };
      let text = repr_text(&format!("{name}:{tile}"));
      let number = tile.trim_end_matches(['h', 'v']);
      let marks = &tile[number.len()..];
      let Some(sheet) = self.tileset.sheets.get(name) else {
         refuse!("{at}: unknown sheet {} in {text}", repr_text(name));
      };
      let index = Some(number)
         .filter(|n| n.bytes().all(|b| b.is_ascii_digit()))
         .and_then(|n| n.parse().ok());
      let Some(index) = index else {
         refuse!("{at}: bad tile number in {text}");
      };

      sheet.tile(index, at)?;
      let flips = if marks.contains('h') { FLIP_H } else { 0 } | if marks.contains('v') { FLIP_V } else { 0 };
      Ok(Some(TileRef {
         sheet: name.to_string(),
         index,
         flips,
      }))
   }

   // -- fixed tilesets -----------------------------------------------------------------------------------------------

   fn compile_place(&mut self) -> Outcome<()> {
      let at = format!("{} place", self.at);
      let manifest = self.manifest;
      let empty = Json::Null;
      let place = manifest.get("place").unwrap_or(&empty);
      check_keys(Some(place), PLACE_KEYS, &at)?;
      let (most_tiles, most_banks) = (MAX_TILES as i64, MAX_PALETTES as i64);
      let tile = integer(place.get("tile"), 0, most_tiles - 1, &format!("{at} tile"))?;
      let tiles = integer(place.get("tiles"), 1, most_tiles - tile, &format!("{at} tiles"))?;
      let bank = integer(place.get("palette"), 0, most_banks - 1, &format!("{at} palette"))?;
      let banks = integer(
         place.get("palettes"),
         0,
         most_banks - bank,
         &format!("{at} palettes"),
      )?;
      self.compile_fixed_sheets()?;

      let Some(sheet) = place.text("sheet").and_then(|name| self.tileset.sheets.get(name)) else {
         refuse!("{at}: sheet must name one of the tileset's sheets");
      };

      if sheet.tile_count() as i64 > tiles {
         refuse!(
            "{at}: sheet {} holds {} tiles; the place owns {tiles}",
            repr_text(&sheet.name),
            sheet.tile_count()
         );
      }

      self.tileset.place = Some(FixedPlace {
         sheet: sheet.name.clone(),
         tile: tile as usize,
         tiles: tiles as usize,
         palette: bank as usize,
         palettes: banks as usize,
      });

      let message = format!("{}: palettes lists up to {banks} banks (the place's)", self.at);
      let colors = list(manifest, "palettes", &message)?;

      if colors.len() as i64 > banks {
         refuse!("{message}");
      }

      for (i, row) in colors.iter().enumerate() {
         let at = format!("{} palettes {i}", self.at);
         let Some(row) = row.as_array().filter(|row| row.len() == BANK_COLORS) else {
            refuse!("{at}: needs {BANK_COLORS} colors (entry 0 included)");
         };

         // Entry 0 is transparent: it is checked, not kept.
         let parsed = row
            .iter()
            .map(|color| Color5::parse(Some(color), &at))
            .collect::<Outcome<Vec<_>>>()?;
         self.tileset.bank_colors.push(padded(&parsed[1..]));
      }

      Ok(())
   }

   fn compile_fixed_sheets(&mut self) -> Outcome<()> {
      let manifest = self.manifest;

      for (i, spec) in list(manifest, "sheets", &format!("{}: sheets must be a list", self.at))?
         .iter()
         .enumerate()
      {
         let at = format!("{} sheet {i}", self.at);
         check_keys(Some(spec), FIXED_SHEET_KEYS, &at)?;
         let is_free = |name: &&str| {
            !name.is_empty() && !name.contains([':', '/']) && !self.tileset.sheets.contains_key(*name)
         };
         let Some(name) = spec.text("name").filter(is_free) else {
            refuse!("{at}: needs a unique name without ':' or '/'");
         };
         let is_indexed = spec.get("indexed").and_then(Json::as_bool) == Some(true);
         let Some(path) = spec.text("image").filter(|path| is_indexed && !is_absolute(path)) else {
            refuse!(
               "{at}: a fixed tileset's sheets are indexed images (\"indexed\": true, \"image\": a path relative to \
                the tileset)"
            );
         };

         let image = self.read(path, &at, png_file::read_indices)?;
         check_size(path, image.w, image.h, &at)?;
         let highest = image.indices.iter().copied().max().unwrap_or(0);

         if highest > MAX_PIXEL_4BPP {
            refuse!("{at}: {path} uses palette index {highest}; 4bpp tiles use 0-{MAX_PIXEL_4BPP}");
         }

         let sheet = Sheet {
            name: name.to_string(),
            group: self.group_of("fixed"),
            image,
         };
         self.tileset.sheets.insert(name.to_string(), sheet);
      }

      Ok(())
   }

   fn compile_fixed_metatiles(&mut self) -> Outcome<()> {
      let mut metatiles = IndexMap::new();

      for (i, given) in self.list("metatiles")?.iter().enumerate() {
         let at = format!("{} metatile {i}", self.at);
         check_keys(Some(given), FIXED_METATILE_KEYS, &at)?;
         let is_free =
            |name: &&str| !name.is_empty() && !name.contains('/') && !metatiles.contains_key(*name);
         let Some(name) = given.text("name").filter(is_free) else {
            refuse!("{at}: needs a unique name without '/'");
         };
         let listed = given.entries("entries");

         if listed.len() != METATILE_TILES {
            refuse!("{at}: entries needs 4 tilemap entries (top-left, top-right, bottom-left, bottom-right)");
         }

         let mut entries = [0; METATILE_TILES];

         for (target, value) in entries.iter_mut().zip(listed) {
            *target = integer(Some(value), 0, MAX_ENTRY, &format!("{at} entries"))? as u16;
         }

         metatiles.insert(name.to_string(), Metatile::Fixed(entries));
      }

      self.tileset.metatiles = metatiles;
      Ok(())
   }

   // -- animations ---------------------------------------------------------------------------------------------------
}

fn sheet_palette(
   spec: &Json,
   members: &[&str],
   loaded: &HashMap<&str, PixelImage>,
   at: &str,
) -> Outcome<Vec<Color5>> {
   let palette = spec.get("palette");

   if palette.and_then(Json::as_text) == Some(AUTO_PALETTE) {
      let images: Option<Vec<&PixelImage>> = members.iter().map(|member| loaded.get(member)).collect();
      return images.map(make_palette).ok_or_else(|| {
         StudioError::new(format!(
            "{at}: palette 'auto' needs every sheet sharing it to be an image"
         ))
      });
   }

   if palette.is_some_and(|palette| palette.as_text().is_some()) {
      refuse!("{at}: unknown palette {}", shown(palette));
   }

   match palette
      .and_then(Json::as_array)
      .filter(|colors| (1..=MAX_COLORS).contains(&colors.len()))
   {
      Some(colors) => colors
         .iter()
         .map(|color| Color5::parse(Some(color), at))
         .collect(),
      None => refuse!("{at}: palette needs 1-{MAX_COLORS} colors (entries 1-{MAX_COLORS})"),
   }
}

fn draw_shapes(spec: &Json, palette_owner: &Json, color_count: usize, at: &str) -> Outcome<IndexedImage> {
   let [w, h] = spec.entries("size") else {
      refuse!("{at}: a shape sheet needs \"size\": [w, h] in pixels");
   };
   let w = integer(Some(w), TILE_SIZE as i64, MAX_SHEET_SIZE, at)? as usize;
   let h = integer(Some(h), TILE_SIZE as i64, MAX_SHEET_SIZE, at)? as usize;

   if !w.is_multiple_of(TILE_SIZE) || !h.is_multiple_of(TILE_SIZE) {
      refuse!("{at}: size must be multiples of {TILE_SIZE}");
   }

   if palette_owner.text("palette") == Some(AUTO_PALETTE) {
      refuse!("{at}: shape sheets use palette indices, so they need an explicit palette");
   }

   let mut image = IndexedImage::new(w, h);

   for (i, shape) in list(spec, "shapes", &format!("{at}: shapes must be a list"))?
      .iter()
      .enumerate()
   {
      shape_canvas::draw(&mut image, shape, color_count, &format!("{at} shape {i}"))?;
   }

   Ok(image)
}

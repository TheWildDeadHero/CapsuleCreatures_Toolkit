//! Direction grids: sprites whose frames are a column per direction and a named row per pose. Each change is checked
//! by compiling the grid before it takes effect.

use super::asset_tables::posix;
use super::manifest::{self, AssetFiles, AssetReport};
use super::palette_png;
use super::pictures;
use super::python_index;
use crate::compilers::IndexedImage;
use crate::compilers::assets::sprite::{self, CompiledSprite, SpriteAnimation};
use crate::compilers::assets::sprite_grid::{DIRECTION_GRID, MIRRORED_COLUMNS, expand_grid};
use crate::compilers::assets::{AssetSources, DIRECTIONS};
use crate::compilers::manifest_paths::resolved;
use crate::compilers::text_encoder::CodePage;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, plain, repr, repr_text};
use crate::refuse;

/// The column a missing right one mirrors.
pub const MIRRORED_FROM: usize = 2;
/// Display frames per row of a new animation.
pub const NEW_PERIOD: i64 = 8;
/// The size of a new grid's frames.
pub const NEW_SIZE: (i64, i64) = (16, 32);
/// The rows of a new grid.
pub const NEW_ROWS: [&str; 3] = ["stand", "step_a", "step_b"];
/// The colors of a new grid.
const NEW_PALETTE: [&str; 4] = ["#f0c8a0", "#3060c0", "#203070", "#202020"];
/// The number of the first pose's flips, mirrored across.
const FLIP_ACROSS: u8 = 1;

/// A manifest being changed, its files, and the code page it is compiled with.
pub struct GridEdit<'a> {
   /// The manifest.
   pub data: &'a mut Json,
   /// Its files.
   pub files: AssetFiles<'a>,
   /// The game's code page.
   pub page: &'a CodePage,
}

/// Whether an asset is a direction grid.
pub fn is_grid(asset: &Json) -> bool {
   asset.text("layout") == Some(DIRECTION_GRID)
}

/// Whether a grid's frames come from one sheet.
pub fn is_sheet(asset: &Json) -> bool {
   asset.get("grid").is_some_and(|grid| grid.as_object().is_some())
}

/// The columns a grid stores.
pub fn columns(asset: &Json) -> usize {
   if is_sheet(asset) {
      let given = asset
         .integer("columns")
         .and_then(|columns| usize::try_from(columns).ok());
      return given.unwrap_or(MIRRORED_COLUMNS);
   }

   let first = asset.entries("grid").first().and_then(Json::as_array);
   first.map_or(MIRRORED_COLUMNS, Vec::len)
}

/// Whether the right column is the left one mirrored.
pub fn right_mirrors_left(asset: &Json) -> bool {
   columns(asset) == MIRRORED_COLUMNS
}

/// The names of a grid's rows.
pub fn rows(asset: &Json) -> Vec<String> {
   asset.entries("rows").iter().map(plain).collect()
}

fn animation_rows(animation: &Json) -> Vec<String> {
   animation.entries("rows").iter().map(plain).collect()
}

fn check(data: &Json, asset: &Json, files: &AssetFiles, page: &CodePage) -> Outcome<()> {
   match manifest::compile(data, asset, files, page).error {
      Some(problem) => refuse!("{problem}"),
      None => Ok(()),
   }
}

impl GridEdit<'_> {
   /// Changes a copy of a grid, and keeps it when it compiles.
   fn change(
      &mut self,
      key: &str,
      change: impl FnOnce(&Json, &AssetFiles, &mut Json) -> Outcome<()>,
   ) -> Outcome<()> {
      let asset = manifest::get(self.data, key)?;

      if !is_grid(asset) {
         refuse!("{key} is not a direction grid");
      }

      let mut changed = asset.clone();
      change(self.data, &self.files, &mut changed)?;
      check(self.data, &changed, &self.files, self.page)?;
      *manifest::get_mut(self.data, key)? = changed;
      Ok(())
   }

   /// Adds a grid of empty frames.
   pub fn add_grid(
      &mut self,
      key: &str,
      size: (i64, i64),
      row_names: &[String],
      is_mirrored: bool,
      place: Option<usize>,
   ) -> Outcome<()> {
      let columns = if is_mirrored {
         MIRRORED_COLUMNS
      } else {
         DIRECTIONS.len()
      };
      let empty_frame = Json::object([("shapes", Json::Array(Vec::new()))]);
      let row = Json::Array(vec![empty_frame; columns]);
      let (first, others) = row_names.split_at(row_names.len().min(1));
      let mut animations = vec![Json::object([
         ("rows", Json::array(first.to_vec())),
         ("period", 1.into()),
      ])];

      if !others.is_empty() {
         animations.push(Json::object([
            ("rows", Json::array(others.iter().chain(first).cloned())),
            ("period", NEW_PERIOD.into()),
         ]));
      }

      let grid = Json::object([
         ("key", key.into()),
         ("kind", "sprite".into()),
         ("width", size.0.into()),
         ("height", size.1.into()),
         ("palette", Json::array(NEW_PALETTE)),
         ("layout", DIRECTION_GRID.into()),
         ("rows", Json::array(row_names.to_vec())),
         ("grid", Json::Array(vec![row; row_names.len()])),
         ("animations", Json::Array(animations)),
      ]);
      check(self.data, &grid, &self.files, self.page)?;
      manifest::add(self.data, grid, place)
   }

   /// Stores a right column, or makes it the left one mirrored. Gives how many right frames were lost.
   pub fn set_right_mirrors_left(&mut self, key: &str, is_mirrored: bool) -> Outcome<usize> {
      let mut lost = 0;
      self.change(key, |data, files, grid| {
         if right_mirrors_left(grid) == is_mirrored {
            return Ok(());
         }

         if is_sheet(grid) {
            let mut sheet = Blocks::read(files, grid)?;

            if is_mirrored {
               let is_other =
                  |row: &&Vec<IndexedImage>| row.last() != row.get(MIRRORED_FROM).map(mirrored).as_ref();
               lost = sheet.rows.iter().filter(is_other).count();
               sheet
                  .rows
                  .iter_mut()
                  .for_each(|row| row.truncate(MIRRORED_COLUMNS));
               grid.remove("columns");
            } else {
               for row in &mut sheet.rows {
                  let right = mirrored(&row[MIRRORED_FROM]);
                  row.push(right);
               }

               grid.set("columns", DIRECTIONS.len());
            }

            return sheet.write(data, files, grid);
         }

         let width = grid.integer("width").unwrap_or_default();

         if is_mirrored {
            lost = grid.entries("grid").len();
         }

         for row in grid.list_mut("grid").into_iter().flatten() {
            let Some(cells) = row.as_array_mut() else {
               continue;
            };

            if is_mirrored {
               cells.truncate(MIRRORED_COLUMNS);
            } else if let Some(left) = cells.get(MIRRORED_FROM) {
               let right = mirrored_frame(data, files, left, width);
               cells.push(right);
            }
         }

         Ok(())
      })?;
      Ok(lost)
   }

   /// Gives a row another name.
   pub fn rename_row(&mut self, key: &str, old: &str, new: &str) -> Outcome<()> {
      self.change(key, |_, _, grid| {
         let names = rows(grid);

         if !names.iter().any(|name| name == old) {
            refuse!("no row {} (rows: {})", repr_text(old), names.join(", "));
         }

         if new != old && names.iter().any(|name| name == new) {
            refuse!("the grid has a row {} already", repr_text(new));
         }

         let renamed = |names: Vec<String>| {
            Json::array(
               names
                  .into_iter()
                  .map(|name| if name == old { new.to_string() } else { name }),
            )
         };
         grid.set("rows", renamed(names));

         for animation in grid.list_mut("animations").into_iter().flatten() {
            let rows = renamed(animation_rows(animation));
            animation.set("rows", rows);
         }

         Ok(())
      })
   }

   /// Adds a row, a copy of another one or of the last.
   pub fn add_row(&mut self, key: &str, name: &str, copied: Option<&str>) -> Outcome<()> {
      self.change(key, |data, files, grid| {
         let mut names = rows(grid);

         if names.iter().any(|known| known == name) {
            refuse!("the grid has a row {} already", repr_text(name));
         }

         let source = match copied {
            Some(copied) => row_place(&names, copied)?,
            None => names.len().saturating_sub(1),
         };

         if is_sheet(grid) {
            let mut sheet = Blocks::read(files, grid)?;
            sheet.rows.push(sheet.rows[source].clone());
            sheet.write(data, files, grid)?;
         } else {
            let frames = grid.list_or_new("grid");
            let copy = frames.get(source).cloned().unwrap_or_default();
            frames.push(copy);
         }

         names.push(name.to_string());
         grid.set("rows", Json::array(names));
         Ok(())
      })
   }

   /// Removes a row, from the animations too.
   pub fn remove_row(&mut self, key: &str, name: &str) -> Outcome<()> {
      self.change(key, |data, files, grid| {
         let mut names = rows(grid);
         let Some(place) = names.iter().position(|known| known == name) else {
            refuse!("no row {}", repr_text(name));
         };

         for (number, animation) in grid.list_mut("animations").into_iter().flatten().enumerate() {
            let shown = animation_rows(animation);
            let kept: Vec<String> = shown.iter().filter(|row| *row != name).cloned().collect();

            if kept.is_empty() {
               refuse!(
                  "animation {number} shows only row {}; change it first",
                  repr_text(name)
               );
            }

            if let Some(durations) = animation.list("durations") {
               let kept = shown.iter().zip(durations).filter(|(row, _)| *row != name);
               let kept = Json::array(kept.map(|(_, duration)| duration.clone()));
               animation.set("durations", kept);
            }

            animation.set("rows", Json::array(kept));
         }

         if is_sheet(grid) {
            let mut sheet = Blocks::read(files, grid)?;
            sheet.rows.remove(place);
            sheet.write(data, files, grid)?;
         } else if place < grid.entries("grid").len() {
            grid.list_or_new("grid").remove(place);
         }

         names.remove(place);
         grid.set("rows", Json::array(names));
         Ok(())
      })
   }

   /// Moves a row up or down; at the edge it stays.
   pub fn move_row(&mut self, key: &str, name: &str, distance: i64) -> Outcome<()> {
      self.change(key, |data, files, grid| {
         let mut names = rows(grid);
         let place = row_place(&names, name)?;
         let target = usize::try_from(place as i64 + distance).ok();
         let Some(target) = target.filter(|&target| target < names.len()) else {
            return Ok(());
         };

         if is_sheet(grid) {
            let mut sheet = Blocks::read(files, grid)?;
            sheet.rows.swap(place, target);
            sheet.write(data, files, grid)?;
         } else {
            grid.list_or_new("grid").swap(place, target);
         }

         names.swap(place, target);
         grid.set("rows", Json::array(names));
         Ok(())
      })
   }

   /// Adds an animation. Gives its number.
   pub fn add_animation(&mut self, key: &str, animation: Json) -> Outcome<usize> {
      let mut number = 0;
      self.change(key, |_, _, grid| {
         let animations = grid.list_or_new("animations");
         number = animations.len();
         animations.push(animation);
         Ok(())
      })?;
      Ok(number)
   }

   /// Changes settings of an animation; one without a value is removed. A period takes the place of durations, and
   /// durations that of a period.
   pub fn set_animation(
      &mut self,
      key: &str,
      number: i64,
      settings: Vec<(&str, Option<Json>)>,
   ) -> Outcome<()> {
      self.change(key, |_, _, grid| {
         let animations = grid.list_or_new("animations");
         let place = python_index(number, animations.len()).ok_or_else(no_animation)?;
         let animation = &mut animations[place];

         for (name, value) in &settings {
            match value {
               Some(value) => animation.set(name, value.clone()),
               None => {
                  animation.remove(name);
               }
            }
         }

         let is_given = |wanted: &str| {
            settings
               .iter()
               .any(|(name, value)| *name == wanted && value.is_some())
         };

         if is_given("durations") {
            animation.remove("period");
         }

         if is_given("period") {
            animation.remove("durations");
         }

         Ok(())
      })
   }

   /// Removes an animation.
   pub fn remove_animation(&mut self, key: &str, number: i64) -> Outcome<()> {
      self.change(key, |_, _, grid| {
         let animations = grid.list_or_new("animations");

         if animations.len() <= 1 {
            refuse!("a sprite keeps one animation");
         }

         let place = python_index(number, animations.len()).ok_or_else(no_animation)?;
         animations.remove(place);
         Ok(())
      })
   }
}

fn no_animation() -> StudioError {
   StudioError::new("list index out of range")
}

fn row_place(names: &[String], name: &str) -> Outcome<usize> {
   match names.iter().position(|known| known == name) {
      Some(place) => Ok(place),
      None => refuse!("{} is not in list", repr_text(name)),
   }
}

fn mirrored(block: &IndexedImage) -> IndexedImage {
   let rows = block.indices.chunks_exact(block.w.max(1));
   IndexedImage {
      indices: rows.flat_map(|row| row.iter().rev()).copied().collect(),
      ..*block
   }
}

/// A shape on the other side of the frame.
fn mirrored_shape(shape: &Json, width: i64) -> Json {
   const BOXES: [&str; 6] = ["rect", "frame", "vgradient", "stripes", "checker", "dots"];
   const ROUND: [&str; 3] = ["circle", "ring", "ellipse"];
   let mut mirrored = shape.clone();
   let number = |key| shape.integer(key);

   match shape.text("shape").unwrap_or_default() {
      kind if BOXES.contains(&kind) => {
         if let (Some(x), Some(w)) = (number("x"), number("w")) {
            mirrored.set("x", width - x - w);
         }
      }
      kind if ROUND.contains(&kind) => {
         if let Some(center) = number("cx") {
            mirrored.set("cx", width - 1 - center);
         }
      }
      "hgradient" => {
         if let Some(colors) = shape.list("colors") {
            let (x, w) = (number("x").unwrap_or_default(), number("w").unwrap_or(width));
            mirrored.set("x", width - x - w);
            mirrored.set("colors", Json::array(colors.iter().rev().cloned()));
         }
      }
      _ => {}
   }

   mirrored
}

/// A frame mirrored: its shapes, or a mirrored copy of its image.
fn mirrored_frame(data: &Json, files: &AssetFiles, frame: &Json, width: i64) -> Json {
   const FOLDER: &str = "frames";
   let mut mirrored = frame.clone();

   if let Some(shapes) = frame.list("shapes") {
      let shapes = shapes.iter().map(|shape| mirrored_shape(shape, width));
      mirrored.set("shapes", Json::array(shapes));
      return mirrored;
   }

   let is_indexed = frame.get("indexed").is_some_and(Json::is_true);
   let path = frame.text("image").filter(|_| !is_indexed);

   if let Some(path) = path
      && let Some(image) = files.images.get(files.folder, path)
   {
      let name = std::path::Path::new(path).file_stem().unwrap_or_default();
      let stem = format!("{}_right", name.to_string_lossy());
      let new = files.unique_path(data, FOLDER, &stem);
      files.images.add(&new, pictures::mirror(&image));
      mirrored.set("image", new);
   }

   mirrored
}

/// The frames of a grid's sheet, row by row.
struct Blocks {
   path: std::path::PathBuf,
   rows: Vec<Vec<IndexedImage>>,
}

impl Blocks {
   fn read(files: &AssetFiles, grid: &Json) -> Outcome<Self> {
      let image = grid
         .get("grid")
         .and_then(|sheet| sheet.text("image"))
         .unwrap_or_default();
      let path = resolved(&files.folder.join(image));
      let sheet = palette_png::read(&path)?;
      let side = |key| {
         grid
            .integer(key)
            .and_then(|side| usize::try_from(side).ok())
            .unwrap_or_default()
      };
      let (w, h) = (side("width"), side("height"));
      let (columns, rows) = (columns(grid), rows(grid).len());

      if sheet.w < w * columns || sheet.h < h * rows {
         refuse!(
            "the grid sheet is {}x{}, smaller than {columns} x {rows} frames of {w}x{h}",
            sheet.w,
            sheet.h
         );
      }

      let row = |row: usize| {
         (0..columns)
            .map(|column| sheet.part(column * w, row * h, w, h))
            .collect()
      };
      Ok(Self {
         rows: (0..rows).map(row).collect(),
         path,
      })
   }

   /// Writes the frames as a new sheet beside the old one, and gives it to the grid.
   fn write(&self, data: &Json, files: &AssetFiles, grid: &mut Json) -> Outcome<()> {
      let mut sheet = IndexedImage::new(0, 0);
      let columns = self.rows.first().map_or(0, Vec::len);

      for row in &self.rows {
         let (w, h) = row.first().map_or((0, 0), |block| (block.w, block.h));
         sheet.w = w * columns;
         sheet.h += h;
         let lines =
            (0..h).flat_map(|line| row.iter().flat_map(move |block| &block.indices[line * w..][..w]));
         sheet.indices.extend(lines);
      }

      let palette = palette_png::read_palette(&self.path)?;
      let old = grid
         .get("grid")
         .and_then(|sheet| sheet.text("image"))
         .unwrap_or_default();
      let folder = old.rsplit_once('/').map_or(".", |(folder, _)| folder);
      let stem = self.path.file_stem().unwrap_or_default().to_string_lossy();
      let new = files.unique_path(data, &posix(folder), &format!("{stem}_grid"));
      palette_png::write_file(&files.folder.join(&new), &palette_png::encode(&sheet, &palette)?)?;
      grid.object_or_new("grid").set("image", new);
      Ok(())
   }
}

/// The animations and directions a compiled grid has, in its order.
pub fn expansion(asset: &Json) -> Vec<(usize, String)> {
   let every = || DIRECTIONS.iter().map(ToString::to_string).collect();
   let of = |animation: &Json| -> Vec<String> {
      match animation.get("direction") {
         Some(direction) => vec![plain(direction)],
         None => every(),
      }
   };
   let animations = asset.entries("animations");

   if animations.is_empty() {
      return every().into_iter().map(|direction| (0, direction)).collect();
   }

   let numbered = animations.iter().enumerate();
   numbered
      .flat_map(|(number, animation)| {
         of(animation)
            .into_iter()
            .map(move |direction| (number, direction))
      })
      .collect()
}

/// The compiled animation of a grid's animation in a direction.
pub fn compiled_index(asset: &Json, number: i64, direction: &str) -> Option<usize> {
   expansion(asset)
      .iter()
      .position(|(own, shown)| *own as i64 == number && shown == direction)
}

/// What a compiled animation shows on each display frame of a number of passes: the frame, and whether it is
/// mirrored.
pub fn timeline(sprite: &CompiledSprite, index: usize, passes: usize) -> Vec<(usize, bool)> {
   let Some(animation) = sprite.animations.get(index) else {
      return Vec::new();
   };
   let SpriteAnimation {
      frames,
      period,
      is_looped,
      durations,
      flips,
   } = animation;
   let entries = frames.iter().enumerate().flat_map(|(at, &frame)| {
      let flip = flips
         .as_ref()
         .and_then(|flips| flips.get(at))
         .copied()
         .unwrap_or_default();
      let duration = durations
         .as_ref()
         .and_then(|durations| durations.get(at))
         .unwrap_or(period);
      std::iter::repeat_n((frame, flip & FLIP_ACROSS != 0), usize::from(*duration))
   });
   let pass: Vec<(usize, bool)> = entries.collect();
   pass.repeat(if *is_looped { passes } else { 1 })
}

/// A grid compiled with every cell as a frame of its own, for showing the grid itself.
pub fn cell_frames(data: &Json, key: &str, files: &AssetFiles, page: &CodePage) -> Outcome<CompiledSprite> {
   let (plain_sprite, ..) = expand_grid(manifest::get(data, key)?, key)?;
   let pending = files.images.pending();
   let sources = AssetSources {
      images: Some(&pending),
      ..AssetSources::new(Some(files.folder), page)
   };
   sprite::compile(&plain_sprite, data.get("palettes"), &sources, key)
}

/// The bytes a compiled grid saves by mirroring and sharing frames.
pub fn saved_bytes(report: &AssetReport) -> Option<usize> {
   let sprite = report.sprite().filter(|_| report.is_ok())?;
   sprite.grid.as_ref().map(|grid| grid.saved_bytes)
}

/// A grid described in lines of text.
pub fn lines(data: &Json, key: &str, files: &AssetFiles, page: &CodePage) -> Outcome<Vec<String>> {
   let asset = manifest::get(data, key)?;

   if !is_grid(asset) {
      return Ok(vec![format!("{key}: not a direction grid")]);
   }

   let shown = |key: &str| plain(asset.get(key).unwrap_or(&Json::Null));
   let mut names: Vec<String> = DIRECTIONS
      .iter()
      .take(columns(asset))
      .map(ToString::to_string)
      .collect();

   if right_mirrors_left(asset) {
      names.push(format!(
         "{} (= {} mirrored)",
         DIRECTIONS[DIRECTIONS.len() - 1],
         DIRECTIONS[MIRRORED_FROM]
      ));
   }

   let source = match asset.get("grid").filter(|_| is_sheet(asset)) {
      Some(sheet) => format!("sheet {}", sheet.text("image").unwrap_or_default()),
      None => "frame objects".to_string(),
   };
   let mut lines = vec![
      format!(
         "{key}: {}x{} direction grid, {source}",
         shown("width"),
         shown("height")
      ),
      format!("  columns: {}", names.join(", ")),
      format!("  rows: {}", rows(asset).join(", ")),
   ];

   for (number, animation) in asset.entries("animations").iter().enumerate() {
      let timing = match animation.get("durations") {
         Some(durations) => format!("durations {}", repr(durations)),
         None => format!(
            "period {}",
            animation.get("period").map_or("1".to_string(), plain)
         ),
      };
      let place = animation
         .get("direction")
         .map_or("all directions".to_string(), plain);
      let once = if animation.get("loop").and_then(Json::as_bool) == Some(false) {
         ", once"
      } else {
         ""
      };
      lines.push(format!(
         "  animation {number}: rows {}, {timing}, {place}{once}",
         animation_rows(animation).join(" ")
      ));
   }

   let report = manifest::compile(data, asset, files, page);
   lines.push(match (&report.error, report.sprite()) {
      (None, Some(sprite)) => format!(
         "  compiled: {} frames stored, {} animations; ROM saved {} bytes",
         sprite.frame_count,
         sprite.animations.len(),
         saved_bytes(&report).unwrap_or_default()
      ),
      (problem, _) => format!("  error: {}", problem.as_deref().unwrap_or("invalid")),
   });
   Ok(lines)
}

//! Sprites whose frames are a grid: a column per direction and a row per named frame. Each animation becomes one per
//! direction, and equal frames are stored once.

use std::collections::HashMap;

use super::super::manifests::check_keys;
use super::super::tile::Tile;
use super::sprite::{self, CompiledSprite};
use super::{AssetSources, DIRECTIONS};
use crate::error::Outcome;
use crate::json::{Json, JsonObject};
use crate::refuse;

/// The layout of such a sprite.
pub const DIRECTION_GRID: &str = "direction_grid";

/// Columns of a grid whose right is its left, mirrored.
pub const MIRRORED_COLUMNS: usize = 3;

/// The direction a missing right column mirrors.
const MIRRORED_FROM: usize = 2;

/// Bytes of a tile of 16 colors.
const TILE_BYTES: usize = 32;

/// Keys only a direction grid has.
const GRID_KEYS: [&str; 4] = ["layout", "grid", "rows", "columns"];

/// What a compiled direction grid was made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridFacts {
   /// Bytes that mirroring and shared frames save.
   pub saved_bytes: usize,
   /// Names of the rows.
   pub rows: Vec<String>,
   /// Columns.
   pub columns: usize,
}

/// The names of a grid's rows; nothing unless they are texts, each once.
fn row_names(asset: &Json) -> Option<Vec<String>> {
   let rows = asset.list("rows").filter(|rows| !rows.is_empty())?;
   let names: Option<Vec<String>> = rows
      .iter()
      .map(|row| row.as_text().filter(|name| !name.is_empty()).map(str::to_string))
      .collect();
   names.filter(|names| {
      let is_new = |(i, name): (usize, &String)| !names[..i].contains(name);
      names.iter().enumerate().all(is_new)
   })
}

/// Makes a direction grid a plain sprite. Gives it with the number of columns and the names of the rows.
pub fn expand_grid(asset: &Json, at: &str) -> Outcome<(Json, usize, Vec<String>)> {
   if asset.has("frames") {
      refuse!("{at}: a direction grid's frames are its grid");
   }

   let Some(rows) = row_names(asset) else {
      refuse!("{at}: rows names the grid's rows, each once");
   };
   let (frames, columns) = read_cells(asset, rows.len(), at)?;
   let mut animations = Vec::new();
   let first_row = Json::object([("rows", Json::array([rows[0].as_str()])), ("period", 1.into())]);
   let listed = match asset.get("animations") {
      None => std::slice::from_ref(&first_row),
      Some(Json::Array(listed)) => listed.as_slice(),
      Some(_) => refuse!("{at}: animations is a list"),
   };

   for (i, animation) in listed.iter().enumerate() {
      let at = format!("{at} animation {i}");
      expand_animation(animation, &rows, columns, &mut animations, &at)?;
   }

   let mut plain: JsonObject = asset.as_object().cloned().unwrap_or_default();
   plain.retain(|key, _| !GRID_KEYS.contains(&key.as_str()));
   plain.insert("frames".to_string(), Json::Array(frames));
   plain.insert("animations".to_string(), Json::Array(animations));
   Ok((Json::Object(plain), columns, rows))
}

/// The frames of a grid row by row, and its columns.
fn read_cells(asset: &Json, row_count: usize, at: &str) -> Outcome<(Vec<Json>, usize)> {
   let fits = |columns: &usize| (MIRRORED_COLUMNS..=DIRECTIONS.len()).contains(columns);
   let given = |missing: usize| {
      asset
         .get("columns")
         .map_or(Some(missing), |value| usize::try_from(value.as_integer()?).ok())
   };

   match asset.get("grid") {
      Some(sheet @ Json::Object(_)) => {
         let Some(columns) = given(MIRRORED_COLUMNS).filter(fits) else {
            refuse!("{at}: columns is 3 (right mirrors left) or 4");
         };
         let grid_at = format!("{at} grid");
         check_keys(Some(sheet), &["image", "indexed"], &grid_at)?;

         if sheet.get("indexed").and_then(Json::as_bool) != Some(true) {
            refuse!("{grid_at}: a grid sheet is an indexed image (\"indexed\": true)");
         }

         let image = sheet.get("image").cloned().unwrap_or_default();
         let frame = |number: usize| {
            Json::object([
               ("image", image.clone()),
               ("frame", number.into()),
               ("indexed", true.into()),
            ])
         };
         Ok(((0..row_count * columns).map(frame).collect(), columns))
      }
      Some(Json::Array(grid)) if grid.len() == row_count => {
         let columns = grid[0].as_array().map_or(0, Vec::len);
         let is_even = grid
            .iter()
            .all(|row| row.as_array().is_some_and(|row| row.len() == columns));

         if !fits(&columns) || given(columns) != Some(columns) || !is_even {
            refuse!("{at}: every grid row has 3 frames (down, up, left) or 4 (and right)");
         }

         Ok((
            grid
               .iter()
               .filter_map(Json::as_array)
               .flatten()
               .cloned()
               .collect(),
            columns,
         ))
      }
      _ => refuse!("{at}: grid is an indexed sheet or one row of frames per row name"),
   }
}

/// Adds the plain animations of one of the grid's: one per direction, or the one it names.
fn expand_animation(
   animation: &Json,
   rows: &[String],
   columns: usize,
   animations: &mut Vec<Json>,
   at: &str,
) -> Outcome<()> {
   check_keys(
      Some(animation),
      &["rows", "direction", "period", "durations", "loop"],
      at,
   )?;
   let row_of = |name: &Json| rows.iter().position(|row| Some(row.as_str()) == name.as_text());
   let used: Option<Vec<usize>> = animation.entries("rows").iter().map(row_of).collect();
   let Some(used) = used.filter(|used| !used.is_empty()) else {
      refuse!("{at}: rows lists row names of the grid ({})", rows.join(", "));
   };
   let directions = match animation.get("direction") {
      None => 0..DIRECTIONS.len(),
      Some(name) => match DIRECTIONS.iter().position(|own| Some(*own) == name.as_text()) {
         Some(direction) => direction..direction + 1,
         None => refuse!("{at}: direction is one of {}", DIRECTIONS.join(", ")),
      },
   };

   for direction in directions {
      let is_mirrored = direction >= columns;
      let column = if is_mirrored { MIRRORED_FROM } else { direction };
      let mut plain: JsonObject = animation.as_object().cloned().unwrap_or_default();
      plain.retain(|key, _| matches!(key.as_str(), "period" | "durations" | "loop"));
      let frames = used.iter().map(|row| row * columns + column);
      plain.insert("frames".to_string(), Json::array(frames));

      if is_mirrored {
         plain.insert("flips".to_string(), Json::array(used.iter().map(|_| 1)));
      }

      animations.push(Json::Object(plain));
   }

   Ok(())
}

/// Compiles a direction grid.
pub(super) fn compile(
   asset: &Json,
   named: Option<&Json>,
   sources: &AssetSources,
   at: &str,
) -> Outcome<CompiledSprite> {
   let (plain, columns, rows) = expand_grid(asset, at)?;
   let mut compiled = sprite::compile(&plain, named, sources, at)?;
   let frame_bytes = compiled.tiles_per_frame() * TILE_BYTES;
   let dropped = share_frames(&mut compiled);

   // The frames of a mirrored direction are never stored.
   let mirrored = if columns == MIRRORED_COLUMNS {
      rows.len()
   } else {
      0
   };
   compiled.grid = Some(GridFacts {
      saved_bytes: (dropped + mirrored) * frame_bytes,
      rows,
      columns,
   });
   Ok(compiled)
}

/// Stores equal frames once. Gives how many were dropped.
fn share_frames(compiled: &mut CompiledSprite) -> usize {
   let mut known: HashMap<&[Tile], usize> = HashMap::new();
   let mut tiles = Vec::new();
   let mut places = Vec::with_capacity(compiled.frame_count);

   for frame in compiled.tiles.chunks(compiled.tiles_per_frame()) {
      let next = known.len();
      let place = *known.entry(frame).or_insert_with(|| {
         tiles.extend_from_slice(frame);
         next
      });
      places.push(place);
   }

   let dropped = compiled.frame_count - known.len();
   compiled.frame_count = known.len();
   compiled.tiles = tiles;

   for frame in compiled.animations.iter_mut().flat_map(|one| &mut one.frames) {
      *frame = places[*frame];
   }

   if !compiled.is_streamed {
      compiled.tiles_total = compiled.tiles.len();
   }

   dropped
}

//! Backgrounds: an image drawn from shapes, cut into tiles that are stored once.

use std::collections::HashMap;

use super::super::manifests::{loose_integer, shown};
use super::super::pixel_image::IndexedImage;
use super::super::quantizer::MAX_COLORS;
use super::super::shape_canvas;
use super::super::tile::{TILE_SIZE, Tile};
use super::images::shapes_of;
use super::{AssetPalette, read_palette};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// Pixels per side of a regular background.
const REGULAR_SIZE: i64 = 256;

/// Pixels per side an affine background may have; the first when it names none.
const AFFINE_SIZES: [i64; 2] = [128, 256];

/// Most tiles of an affine background: its map has a byte per cell.
const MAX_AFFINE_TILES: usize = 256;

/// The priority of the layer behind the others.
const BACK_PRIORITY: i64 = 3;

/// A background's map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackgroundMap {
   /// Tiles with flip bits.
   Regular(Vec<u16>),
   /// Tiles alone, for a layer that can turn.
   Affine(Vec<u8>),
}

/// A compiled background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledBackground {
   /// Its tiles; the first is blank.
   pub tiles: Vec<Tile>,
   /// Which tile each cell shows.
   pub map: BackgroundMap,
   /// Colors.
   pub palette: AssetPalette,
   /// Cells per side.
   pub cells: usize,
   /// Priority of its layer.
   pub priority: i64,
   /// The place of the asset's other form, when it has both.
   pub other: Option<usize>,
}

/// The forms an asset asks for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
   Regular,
   Affine,
   Both,
}

fn read_form(value: Option<&Json>, at: &str) -> Outcome<Form> {
   match value {
      None | Some(Json::Bool(false) | Json::Integer(0 | 1)) => Ok(Form::Regular),
      Some(Json::Bool(true)) => Ok(Form::Affine),
      Some(Json::Text(text)) if text == "both" => Ok(Form::Both),
      _ => refuse!("{at}: affine must be false, true or \"both\""),
   }
}

/// Compiles a background to its one or two forms. The place of the first is given, so the two can name each other.
pub(super) fn compile(
   asset: &Json,
   named: Option<&Json>,
   first: usize,
   at: &str,
) -> Outcome<Vec<CompiledBackground>> {
   let palette = read_palette(asset.get("palette"), named, at)?;

   match read_form(asset.get("affine"), at)? {
      Form::Regular => Ok(vec![compile_form(asset, palette, false, asset.get("size"), at)?]),
      Form::Affine => Ok(vec![compile_form(asset, palette, true, asset.get("size"), at)?]),
      Form::Both => {
         let mut regular = compile_form(asset, palette, false, None, at)?;
         let mut affine = compile_form(asset, palette, true, asset.get("size"), at)?;
         regular.other = Some(first + 1);
         affine.other = Some(first);
         Ok(vec![regular, affine])
      }
   }
}

fn compile_form(
   asset: &Json,
   palette: AssetPalette,
   is_affine: bool,
   size: Option<&Json>,
   at: &str,
) -> Outcome<CompiledBackground> {
   let priority = asset.get("priority").map_or(Some(0), loose_integer);
   let Some(priority) = priority.filter(|priority| (0..=BACK_PRIORITY).contains(priority)) else {
      refuse!("{at}: priority must be 0 (front) to {BACK_PRIORITY} (back)");
   };
   let missing = if is_affine { AFFINE_SIZES[0] } else { REGULAR_SIZE };
   let size = size.map_or(Some(missing), Json::as_integer);
   let size = match size {
      Some(size) if is_affine && AFFINE_SIZES.contains(&size) => size,
      Some(REGULAR_SIZE) if !is_affine => REGULAR_SIZE,
      _ if is_affine => refuse!("{at}: affine size must be 128 or 256"),
      _ => refuse!("{at}: regular backgrounds are 256x256 (omit 'size')"),
   };
   let side = size as usize;
   let fill = asset.get("fill").map_or(Some(0), Json::as_integer);
   let Some(fill) = fill.filter(|fill| (0..=MAX_COLORS as i64).contains(fill)) else {
      refuse!(
         "{at}: color must be 0 (transparent) or 1-{MAX_COLORS}, got {}",
         shown(asset.get("fill"))
      );
   };
   let mut image = IndexedImage::new(side, side);
   image.indices.fill(fill as u8);
   let color_count = asset.list("palette").map_or(MAX_COLORS, Vec::len);

   for (i, shape) in shapes_of(asset, at)?.iter().enumerate() {
      shape_canvas::draw(&mut image, shape, color_count, &format!("{at} shape {i}"))?;
   }

   let (tiles, map) = if is_affine {
      affine_map(&image, at)?
   } else {
      regular_map(&image)
   };
   Ok(CompiledBackground {
      tiles,
      map,
      palette,
      cells: side / TILE_SIZE,
      priority,
      other: None,
   })
}

/// A tile that matches an earlier one, flipped or not, reuses it.
fn regular_map(image: &IndexedImage) -> (Vec<Tile>, BackgroundMap) {
   let mut tiles = vec![Tile::BLANK];
   let mut known: HashMap<Tile, u16> = HashMap::from([(Tile::BLANK, 0)]);
   let mut map = Vec::new();

   for tile in image.tiles() {
      if !known.contains_key(&tile) {
         for (flips, turned) in tile.orientations() {
            known.entry(turned).or_insert(tiles.len() as u16 | flips);
         }

         tiles.push(tile);
      }

      map.push(known[&tile]);
   }

   (tiles, BackgroundMap::Regular(map))
}

/// Cells of a layer that turns have no flips, so only equal tiles are shared.
fn affine_map(image: &IndexedImage, at: &str) -> Outcome<(Vec<Tile>, BackgroundMap)> {
   let mut tiles = vec![Tile::BLANK];
   let mut known: HashMap<Tile, usize> = HashMap::from([(Tile::BLANK, 0)]);
   let mut map = Vec::new();

   for tile in image.tiles() {
      let index = *known.entry(tile).or_insert_with(|| {
         tiles.push(tile);
         tiles.len() - 1
      });
      map.push(index as u8);
   }

   if tiles.len() > MAX_AFFINE_TILES {
      refuse!(
         "{at}: {} unique tiles; an affine layer holds at most {MAX_AFFINE_TILES}",
         tiles.len()
      );
   }

   Ok((tiles, BackgroundMap::Affine(map)))
}

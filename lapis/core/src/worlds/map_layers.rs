//! A map's tile layers. A layer is addressed by its position in the manifest's "layers", which is also the position
//! of its grid in every chunk. Functions that change a map belong inside its document's edit().

use std::cmp::Reverse;

use super::format::{DEFAULT_PURPOSE, LAYER_CONTENT, MAX_BG, MAX_PRIORITY, PURPOSES};
use super::map_border::MapBorder;
use super::{map_cells, map_dictionary};
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// A map's tile layers.
pub fn of(map: &Json) -> &[Json] {
   map.entries("layers")
}

/// How many tile layers a map has.
pub fn count(map: &Json) -> usize {
   of(map).len()
}

/// The background a layer is drawn on.
pub fn bg(layer: &Json) -> i64 {
   layer.integer("bg").unwrap_or(0)
}

/// A layer's draw priority (0 is the front); without one it is the background's number.
pub fn priority(layer: &Json) -> i64 {
   layer.integer("priority").unwrap_or(bg(layer))
}

/// A layer's purpose.
pub fn purpose(layer: &Json) -> &str {
   layer.text("purpose").unwrap_or(DEFAULT_PURPOSE)
}

/// Layer indices back to front, the way the GBA stacks them: higher priority numbers behind, and on a tie the higher
/// background behind.
pub fn draw_order(map: &Json) -> Vec<usize> {
   let layers = of(map);
   let mut order: Vec<usize> = (0..layers.len()).collect();
   order.sort_by_key(|&i| Reverse((priority(&layers[i]), bg(&layers[i]))));
   order
}

/// Backgrounds no tile layer uses yet.
pub fn free_bgs(map: &Json) -> Vec<i64> {
   (0..=MAX_BG)
      .filter(|&free| of(map).iter().all(|layer| bg(layer) != free))
      .collect()
}

/// A short name for a layer, like "BG2 terrain (priority 2)".
pub fn label(layer: &Json) -> String {
   format!(
      "BG{} {} (priority {})",
      bg(layer),
      purpose(layer),
      priority(layer)
   )
}

/// Adds an empty tile layer and tells its index.
pub fn add(map: &mut Json, new_bg: i64) -> Outcome<usize> {
   check_free(map, new_bg)?;
   let mut border = MapBorder::of(map);
   let layers = map.list_or_new("layers");
   layers.push(Json::object([
      ("bg", new_bg.into()),
      ("priority", new_bg.into()),
      ("content", LAYER_CONTENT.into()),
      ("purpose", DEFAULT_PURPOSE.into()),
   ]));
   let layer_count = layers.len();

   for chunk in map.list_mut("chunks").into_iter().flatten() {
      map_cells::grid_mut(chunk, layer_count - 1, layer_count);
   }

   border.patterns.push(vec![None; (border.w * border.h) as usize]);
   border.store(map);
   Ok(layer_count - 1)
}

/// Removes a tile layer and everything painted on it.
pub fn remove(map: &mut Json, layer: usize) -> Outcome<()> {
   check_layer(map, layer)?;
   let mut border = MapBorder::of(map);
   map.list_or_new("layers").remove(layer);

   for chunk in map.list_mut("chunks").into_iter().flatten() {
      if let Some(grids) = chunk.list_mut("layers").filter(|grids| layer < grids.len()) {
         grids.remove(layer);
      }
   }

   border.patterns.remove(layer);
   border.store(map);
   map_dictionary::compact(map)
}

/// Changes a tile layer's background, priority and purpose.
pub fn set(map: &mut Json, layer: usize, new_bg: i64, new_priority: i64, new_purpose: &str) -> Outcome<()> {
   change(map, layer, Some(new_bg), Some(new_priority), Some(new_purpose))
}

/// Changes some of a tile layer's settings; the ones not given stay.
pub fn change(
   map: &mut Json,
   layer: usize,
   new_bg: Option<i64>,
   new_priority: Option<i64>,
   new_purpose: Option<&str>,
) -> Outcome<()> {
   check_layer(map, layer)?;
   let mut layers = map.list_or_new("layers").clone();

   if let Some(free) = new_bg.filter(|&free| free != bg(&layers[layer])) {
      check_free(map, free)?;
      layers[layer].set("bg", free);
   }

   if let Some(priority) = new_priority {
      check_priority(priority)?;
      layers[layer].set("priority", priority);
   }

   if let Some(purpose) = new_purpose {
      check_purpose(purpose)?;
      layers[layer].set("purpose", purpose);
   }

   map.set("layers", layers);
   Ok(())
}

fn check_priority(priority: i64) -> Outcome<()> {
   if !(0..=MAX_PRIORITY).contains(&priority) {
      refuse!("priority is 0-{MAX_PRIORITY}");
   }

   Ok(())
}

fn check_purpose(purpose: &str) -> Outcome<()> {
   if !PURPOSES.contains(&purpose) {
      refuse!("purpose is one of {}", PURPOSES.join(", "));
   }

   Ok(())
}

/// Whether something is painted on a layer.
pub fn is_used(map: &Json, layer: usize) -> bool {
   let grids = map_cells::chunks(map)
      .iter()
      .filter_map(|chunk| chunk.entries("layers").get(layer)?.as_array());
   grids
      .flatten()
      .filter_map(Json::as_array)
      .flatten()
      .any(|tile| !tile.is_null())
}

/// Refuses a layer index the map does not have.
pub(super) fn check_layer(map: &Json, layer: usize) -> Outcome<()> {
   if layer >= count(map) {
      refuse!("the map has no layer {layer}");
   }

   Ok(())
}

fn check_free(map: &Json, new_bg: i64) -> Outcome<()> {
   if !(0..=MAX_BG).contains(&new_bg) {
      refuse!("backgrounds are BG0-BG{MAX_BG}");
   }

   if !free_bgs(map).contains(&new_bg) {
      refuse!("BG{new_bg} already holds a layer");
   }

   Ok(())
}

//! A compiled map as JSON, with the names the engine's map compiler uses, to compare the two.

use studio_core::compilers::compiled_map::{
   CompiledChunk, CompiledMap, MapAnimation, OverrideCell, OverrideLook, OverrideSet,
};
use studio_core::compilers::{Color5, Tile};
use studio_core::json::Json;
use studio_core::worlds::CellArea;

/// Dumps a map.
pub fn of(map: &CompiledMap) -> Json {
   Json::object([
      ("key", map.key.into()),
      (
         "layers",
         Json::array(
            map.layers
               .iter()
               .map(|layer| Json::array([layer.bg, layer.priority])),
         ),
      ),
      ("dictionary", Json::array(map.dictionary.iter().cloned())),
      (
         "metatiles",
         Json::array(map.metatiles.iter().map(|entries| Json::array(*entries))),
      ),
      ("tiles", Json::array(map.tiles.iter().map(tile))),
      (
         "palettes",
         Json::array(
            map.palettes
               .iter()
               .map(|bank| Json::array(bank.map(Color5::bgr555))),
         ),
      ),
      ("anims", Json::array(map.animations.iter().map(animation))),
      ("chunks", Json::array(map.chunks.iter().map(chunk))),
      ("grid", area(map.grid)),
      ("border_area", area(map.border_area)),
      (
         "border",
         Json::array(map.border.iter().map(|layer| Json::array(layer.iter().copied()))),
      ),
      ("backdrop", map.backdrop.bgr555().into()),
      ("flags", map.flags.into()),
      ("darkness", map.darkness.into()),
      ("tags", map.tags.into()),
      ("kind", map.kind.into()),
      ("object_view", Json::array(map.object_view.iter().copied())),
      (
         "override_sets",
         Json::array(map.override_sets.iter().map(override_set)),
      ),
   ])
}

fn area(area: CellArea) -> Json {
   Json::array([area.x, area.y, area.w, area.h])
}

fn tile(tile: &Tile) -> String {
   tile.0.iter().map(|index| format!("{index:x}")).collect()
}

fn animation(animation: &MapAnimation) -> Json {
   let source = &animation.source;
   let targets = source
      .targets
      .iter()
      .zip(&animation.first)
      .map(|(target, &first)| Json::Array(vec![first.into(), target.offset.into(), target.phase.into()]));
   Json::Array(vec![
      animation.name.clone().into(),
      source.count.into(),
      source.period.into(),
      source.flags.into(),
      Json::array(
         source
            .frames
            .iter()
            .map(|frame| Json::array(frame.iter().map(tile))),
      ),
      Json::array(targets),
   ])
}

fn chunk(chunk: &CompiledChunk) -> Json {
   Json::Array(vec![
      chunk.at.x.into(),
      chunk.at.y.into(),
      Json::array(chunk.cells.iter().copied()),
      Json::array(
         chunk
            .layers
            .iter()
            .map(|layer| Json::array(layer.iter().copied())),
      ),
   ])
}

fn override_cell(cell: &OverrideCell) -> Json {
   let (entries, metatile) = match &cell.look {
      OverrideLook::Entries(entries) => (Json::array(entries.iter().copied()), 0),
      OverrideLook::Metatile(metatile) => (Json::Null, *metatile),
   };
   Json::Array(vec![
      cell.cell.x.into(),
      cell.cell.y.into(),
      cell.layer.into(),
      entries,
      metatile.into(),
   ])
}

fn override_set(set: &OverrideSet) -> Json {
   Json::Array(vec![
      set.name.clone().into(),
      set.persist.into(),
      set.persist_name.clone().into(),
      set.value.into(),
      Json::array(set.cells.iter().map(override_cell)),
   ])
}

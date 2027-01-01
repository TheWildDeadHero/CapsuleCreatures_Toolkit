//! Compiled assets as JSON, with the names the engine's asset compiler uses, to compare the two.

use studio_core::compilers::assets::{
   ArrowImage, AssetPalette, BackgroundMap, BitsPerPixel, CompiledAssets, CompiledBackground, CompiledDoor,
   CompiledSprite, CompiledTextBox, DoorStep, FitReport,
};
use studio_core::compilers::{Color5, Tile};
use studio_core::json::Json;

use crate::compiler_calls::font;

/// Dumps a compiled manifest.
pub fn of(compiled: &CompiledAssets) -> Json {
   let entries = compiled.entries.iter().map(|entry| {
      Json::Array(vec![
         entry.key.into(),
         entry.kind.name().into(),
         entry.index.into(),
         entry.name.clone().into(),
      ])
   });
   let lists = compiled.lists.iter().map(|list| {
      Json::Array(vec![
         Json::array(list.keys.clone()),
         Json::array(list.items.clone()),
      ])
   });
   let texts = compiled
      .texts
      .iter()
      .map(|codes| Json::array(codes.iter().map(|&code| usize::from(code))));
   let tiles = compiled.tiles.iter().map(|tiles| {
      Json::object([
         ("key", tiles.key.clone().into()),
         ("tiles", packed(&tiles.tiles, tiles.depth)),
         ("count", tiles.tiles.len().into()),
         ("bpp", tiles.depth.bits().into()),
         ("columns", tiles.columns.into()),
      ])
   });
   let maps = compiled.tilemaps.iter().map(|map| {
      Json::object([
         ("key", map.key.clone().into()),
         ("cells", Json::array(map.cells.clone())),
         ("affine", map.is_affine.into()),
         ("columns", map.columns.into()),
      ])
   });
   let palettes = compiled.palettes.iter().map(|palette| {
      Json::object([
         ("key", palette.key.clone().into()),
         ("colors", colors(&palette.colors)),
      ])
   });
   Json::object([
      ("entries", Json::array(entries)),
      (
         "backgrounds",
         Json::array(compiled.backgrounds.iter().map(background)),
      ),
      ("sprites", Json::array(compiled.sprites.iter().map(sprite))),
      ("texts", Json::array(texts)),
      ("lists", Json::array(lists)),
      ("fonts", Json::array(compiled.fonts.iter().map(font))),
      ("doors", Json::array(compiled.doors.iter().map(door))),
      (
         "text_boxes",
         Json::array(compiled.text_boxes.iter().map(text_box)),
      ),
      ("tiles", Json::array(tiles)),
      ("tilemaps", Json::array(maps)),
      ("palettes", Json::array(palettes)),
      ("fit", fit(&compiled.fit)),
   ])
}

/// A report of how texts fit their boxes.
pub fn fit(report: &FitReport) -> Json {
   let lines = report.lines.iter().map(|line| {
      Json::object([
         ("key", line.key.clone().into()),
         ("line", line.line.into()),
         ("width", line.width.into()),
         ("box", line.box_width.into()),
         ("with_placeholders", line.has_placeholders.into()),
      ])
   });
   Json::object([
      ("checked", report.checked.into()),
      ("over", report.over.into()),
      ("with_placeholders", report.with_placeholders.into()),
      ("lines", Json::array(lines)),
   ])
}

/// Tiles as the digits of their bytes in video memory.
fn packed(tiles: &[Tile], depth: BitsPerPixel) -> Json {
   let bytes = tiles.iter().flat_map(|tile| depth.pack(tile));
   bytes.map(|byte| format!("{byte:02x}")).collect::<String>().into()
}

fn colors(colors: &[Color5]) -> Json {
   Json::array(colors.iter().map(|color| color.bgr555()))
}

fn palette(palette: &Option<AssetPalette>) -> Json {
   palette.as_ref().map(|palette| colors(palette)).into()
}

fn background(form: &CompiledBackground) -> Json {
   let (map, affine_map, depth) = match &form.map {
      BackgroundMap::Regular(map) => (Json::array(map.clone()), Json::Null, BitsPerPixel::Four),
      BackgroundMap::Affine(map) => {
         let map = map.iter().map(|&cell| usize::from(cell));
         (Json::Null, Json::array(map), BitsPerPixel::Eight)
      }
   };
   Json::object([
      ("tiles", packed(&form.tiles, depth)),
      ("map", map),
      ("affine_map", affine_map),
      ("palette", colors(&form.palette)),
      ("width", form.cells.into()),
      ("priority", form.priority.into()),
      ("other", form.other.into()),
   ])
}

fn numbers(values: Option<&Vec<u8>>) -> Json {
   values
      .map(|values| Json::array(values.iter().map(|&value| usize::from(value))))
      .into()
}

fn sprite(sprite: &CompiledSprite) -> Json {
   let animations = sprite.animations.iter().map(|animation| {
      Json::Array(vec![
         Json::array(animation.frames.clone()),
         usize::from(animation.period).into(),
         i64::from(animation.is_looped).into(),
         numbers(animation.durations.as_ref()),
         numbers(animation.flips.as_ref()),
      ])
   });
   Json::object([
      ("tiles", packed(&sprite.tiles, BitsPerPixel::Four)),
      ("palette", colors(&sprite.palette)),
      ("shape", usize::from(sprite.shape).into()),
      ("size", usize::from(sprite.size).into()),
      ("frames", sprite.frame_count.into()),
      ("tiles_total", sprite.tiles_total.into()),
      ("animations", Json::array(animations)),
      ("stream", sprite.is_streamed.into()),
      ("steps", numbers(sprite.steps.as_ref())),
      (
         "grid_saved",
         sprite.grid.as_ref().map(|grid| grid.saved_bytes).into(),
      ),
      (
         "rows",
         sprite
            .grid
            .as_ref()
            .map(|grid| Json::array(grid.rows.clone()))
            .into(),
      ),
      ("columns", sprite.grid.as_ref().map(|grid| grid.columns).into()),
   ])
}

fn steps(steps: &[DoorStep]) -> Json {
   Json::array(
      steps
         .iter()
         .map(|step| Json::array([usize::from(step.frame), usize::from(step.ticks)])),
   )
}

fn door(door: &CompiledDoor) -> Json {
   let sounds = door.sounds.iter().map(|sound| match sound {
      Some((key, name)) => Json::Array(vec![(*key).into(), name.clone().into()]),
      None => Json::Array(vec![0.into(), Json::Null]),
   });
   Json::object([
      ("tiles", packed(&door.tiles, BitsPerPixel::Four)),
      ("entries", Json::array(door.entries.clone())),
      ("open", steps(&door.open)),
      ("close", steps(&door.close)),
      ("sounds", Json::array(sounds)),
      ("load_at", door.load_at.into()),
      ("frames", door.frame_count.into()),
      ("frame_tiles", door.frame_tiles.into()),
      ("width", door.width.into()),
      ("height", door.height.into()),
      ("layers", door.layers.into()),
      ("entry_frames", door.entry_frames.into()),
      ("show", (door.show as i64).into()),
      ("exit", door.exit.into()),
      ("key", door.key.clone().into()),
   ])
}

fn arrow(arrow: &ArrowImage) -> Json {
   let rows = arrow.image.indices.iter().map(|&index| usize::from(index));
   Json::object([
      ("rows", Json::array(rows)),
      ("height", arrow.height.into()),
      ("steps", Json::array(arrow.steps.clone())),
      ("delay", arrow.delay.into()),
   ])
}

/// Settings by name.
macro_rules! group {
   ($numbers:expr) => {
      Json::Object(
         $numbers
            .iter()
            .map(|(key, value)| (key.to_string(), (*value).into()))
            .collect(),
      )
   };
}

fn text_box(style: &CompiledTextBox) -> Json {
   let fonts = style
      .fonts
      .iter()
      .map(|(number, key)| (number.to_string(), (*key).into()));
   Json::object([
      ("key", style.key.clone().into()),
      ("font", style.font.into()),
      ("fonts", Json::Object(fonts.collect())),
      ("window", group!(style.window)),
      ("frame", group!(style.frame)),
      ("arrow", style.arrow.as_ref().map(arrow).into()),
      ("menu", style.menu.as_ref().map(|menu| group!(menu)).into()),
      ("palette", palette(&style.palette)),
      ("frame_palette", palette(&style.frame_palette)),
      (
         "frame_tiles",
         style
            .frame_tiles
            .as_ref()
            .map(|tiles| packed(tiles, BitsPerPixel::Four))
            .into(),
      ),
   ])
}

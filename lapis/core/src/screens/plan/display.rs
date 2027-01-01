//! The picture of a plan's screen, as the GBA shows it.

use std::collections::HashMap;

use super::engine_words::object_size;
use super::fades::FadeMoment;
use super::fields::{Item, Section, items};
use super::memory::{
   BACKGROUND_BYTES, Layer, PlanAssets, active_layers, layers_of_mode, object_banks, place_sheets,
};
use super::{OBJECT_TILES, PRIORITIES, mode_of};
use crate::compilers::assets::screen::BitsPerPixel;
use crate::compilers::colors::{Color5, Rgb};
use crate::compilers::compiled_map::{ENTRY_BANK_SHIFT, ENTRY_TILE_MASK};
use crate::compilers::pixel_image::PixelImage;
use crate::compilers::tile::{FLIP_H, FLIP_V, TILE_SIZE, Tile};
use crate::documents::Document;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;
use crate::screens::graphics::{BANK_SIZE, MAX_TILE, PALETTE_ENTRIES, make_entry};

/// The screen's width, pixels.
pub const SCREEN_WIDTH: usize = 240;

/// The screen's height, pixels.
pub const SCREEN_HEIGHT: usize = 160;

/// Pixels per side of a tile.
const SIDE: i64 = TILE_SIZE as i64;

/// Bytes of an entry of a text layer's map.
const ENTRY_BYTES: i64 = 2;

/// Rows after which a sprite's vertical position begins again.
const SPRITE_ROWS: i64 = 256;

/// Bits of a sprite's place among those of its priority.
const SUBPRIORITY_BITS: u32 = 8;

/// The color of the outlines of windows and sprites.
const GUIDE_COLOR: Rgb = [255, 224, 0];

/// How a plan's screen is drawn.
#[derive(Clone, Debug, Default)]
pub struct ViewOptions {
   /// Whether the layers applied later are shown.
   pub with_later: bool,
   /// The fade over it.
   pub fade: Option<FadeMoment>,
   /// Whether windows and sprites are outlined.
   pub has_guides: bool,
}

/// The palette place each pixel of the screen shows; nothing where it is see-through.
type ShownPixels = Vec<Option<u8>>;

fn no_pixels() -> ShownPixels {
   vec![None; SCREEN_WIDTH * SCREEN_HEIGHT]
}

/// The place of a pixel of the screen; nothing outside it.
fn pixel_at(x: i64, y: i64) -> Option<usize> {
   let x = usize::try_from(x).ok().filter(|&x| x < SCREEN_WIDTH)?;
   let y = usize::try_from(y).ok().filter(|&y| y < SCREEN_HEIGHT)?;
   Some(y * SCREEN_WIDTH + x)
}

/// The colors of the layers and of the sprites as a plan loads them.
fn loaded_palettes(plan: &Json, assets: &PlanAssets) -> [Vec<Color5>; 2] {
   let mut background = vec![Color5::default(); PALETTE_ENTRIES];
   let mut objects = background.clone();
   let banks = object_banks(plan);

   for item in items(plan, Section::Palettes) {
      let Some(Ok(palette)) = assets.palette(item) else {
         continue;
      };
      let (memory, first, count) = if item.text("target") == "obj" {
         match banks.get(&item.number("tag")) {
            Some(&bank) => (&mut objects, bank, 1),
            None => continue,
         }
      } else {
         (&mut background, item.number("bank"), item.number("banks"))
      };
      let size = |banks: i64| usize::try_from(banks).unwrap_or(0) * BANK_SIZE;
      let colors = palette.colors.iter().skip(size(item.number("from_bank")));

      for (entry, color) in memory.iter_mut().skip(size(first)).zip(colors.take(size(count))) {
         *entry = *color;
      }
   }

   [background, objects]
}

/// The backgrounds' video memory.
struct Memory(Vec<u8>);

impl Memory {
   fn write(&mut self, start: i64, bytes: &[u8]) {
      let part = usize::try_from(start)
         .ok()
         .and_then(|start| self.0.get_mut(start..));

      for (byte, new) in part.into_iter().flatten().zip(bytes) {
         *byte = *new;
      }
   }

   /// Some bytes; zeros when they are not all in the memory.
   fn read(&self, start: i64, count: usize) -> Vec<u8> {
      let part = usize::try_from(start)
         .ok()
         .and_then(|start| self.0.get(start..start + count));
      part.map_or_else(|| vec![0; count], <[u8]>::to_vec)
   }
}

/// Fills the memory as a plan does: tiles first, then maps; within each a window over what its layer loads.
fn load_backgrounds(plan: &Json, assets: &PlanAssets, with_later: bool) -> Outcome<Memory> {
   let mut memory = Memory(vec![0; BACKGROUND_BYTES as usize]);
   let layers = active_layers(plan, with_later);
   let windows_of = |layer: &Layer| {
      let background = layer.background;
      items(plan, Section::Windows).filter(move |window| window.number("bg") == background)
   };

   for layer in layers.values() {
      if let Some(Ok(tiles)) = assets.tiles(layer.item) {
         let bytes: Vec<u8> = tiles
            .tiles
            .iter()
            .flat_map(|tile| tiles.depth.pack(tile))
            .collect();
         memory.write(layer.load_start(), &bytes);
      }

      for window in windows_of(layer) {
         let Ok(color) = u8::try_from(window.number("fill")) else {
            refuse!("bytes must be in range(0, 256)");
         };
         let tile = layer.depth().pack(&Tile([color; TILE_SIZE * TILE_SIZE]));
         let start = layer.tiles_start() + window.number("first_tile") * layer.tile_bytes();
         let count = usize::try_from(window.number("w") * window.number("h")).unwrap_or(0);
         memory.write(start, &tile.repeat(count));
      }
   }

   for layer in layers.values() {
      if let Some(Ok(map)) = assets.tilemap(layer.item) {
         let offset = layer.item.number("tilemap_offset");
         let entry_bytes = if layer.is_affine { 1 } else { ENTRY_BYTES };
         let room = usize::try_from(layer.map_bytes() / entry_bytes - offset).unwrap_or(0);
         let cells = map.cells.iter().take(room).map(|cell| cell.to_le_bytes());
         let bytes: Vec<u8> = cells
            .flat_map(|bytes| bytes.into_iter().take(entry_bytes as usize))
            .collect();
         memory.write(layer.map_start() + offset * entry_bytes, &bytes);
      }

      for window in windows_of(layer) {
         write_window_cells(&mut memory, layer, window)?;
      }
   }

   Ok(memory)
}

/// Writes the map entries that show a window's tiles.
fn write_window_cells(memory: &mut Memory, layer: &Layer, window: Item) -> Outcome<()> {
   let mut tile = window.number("first_tile");
   let (left, top) = (window.number("x"), window.number("y"));

   for y in top..top + window.number("h") {
      for x in left..left + window.number("w") {
         let place = layer.cell_index(x, y);

         if layer.is_affine {
            memory.write(layer.map_start() + place, &[tile as u8]);
         } else {
            let entry = make_entry(tile & MAX_TILE, window.number("palette"), 0)?;
            memory.write(layer.map_start() + place * ENTRY_BYTES, &entry.to_le_bytes());
         }

         tile += 1;
      }
   }

   Ok(())
}

/// Puts a tile's pixels on the screen; its palette places start at a color.
fn put_tile(shown: &mut ShownPixels, (left, top): (i64, i64), tile: &Tile, flips: u16, first: i64) {
   for y in 0..TILE_SIZE {
      for x in 0..TILE_SIZE {
         let color = tile.pixel(x, y, flips);

         if color != 0
            && let Some(at) = pixel_at(left + x as i64, top + y as i64)
         {
            shown[at] = Some((first + i64::from(color)) as u8);
         }
      }
   }
}

/// What a layer shows.
fn layer_pixels(memory: &Memory, layer: &Layer) -> ShownPixels {
   let mut shown = no_pixels();
   let depth = layer.depth();
   let (w, h) = layer.cells();
   let (scroll_x, scroll_y) = if layer.is_affine {
      (0, 0)
   } else {
      (layer.item.number("scroll_x"), layer.item.number("scroll_y"))
   };
   let mut known: HashMap<u16, Tile> = HashMap::new();

   for row in 0..=(SCREEN_HEIGHT / TILE_SIZE) as i64 {
      for column in 0..=(SCREEN_WIDTH / TILE_SIZE) as i64 {
         let (x, y) = (
            scroll_x.div_euclid(SIDE) + column,
            scroll_y.div_euclid(SIDE) + row,
         );

         if layer.is_affine && !((0..w).contains(&x) && (0..h).contains(&y)) {
            continue;
         }

         let place = layer.cell_index(x, y);
         let entry = if layer.is_affine {
            u16::from(memory.read(layer.map_start() + place, 1)[0])
         } else {
            let bytes = memory.read(layer.map_start() + place * ENTRY_BYTES, ENTRY_BYTES as usize);
            u16::from_le_bytes([bytes[0], bytes[1]])
         };
         let number = entry & ENTRY_TILE_MASK;
         let tile = known.entry(number).or_insert_with(|| {
            let start = layer.tiles_start() + i64::from(number) * layer.tile_bytes();
            depth.unpack(&memory.read(start, depth.tile_bytes()))
         });
         let first = match depth {
            BitsPerPixel::Eight => 0,
            BitsPerPixel::Four => i64::from(entry >> ENTRY_BANK_SHIFT) * BANK_SIZE as i64,
         };
         let corner = (
            column * SIDE - scroll_x.rem_euclid(SIDE),
            row * SIDE - scroll_y.rem_euclid(SIDE),
         );
         put_tile(&mut shown, corner, tile, entry, first);
      }
   }

   shown
}

/// How many times its size the box of a sprite is.
fn box_scale(sprite: Item) -> i64 {
   if sprite.text("affine") == "double" { 2 } else { 1 }
}

/// What the sprites of each priority show.
fn sprite_pixels(plan: &Json, assets: &PlanAssets) -> Outcome<Vec<ShownPixels>> {
   let mut shown = vec![no_pixels(); PRIORITIES as usize];
   let mut memory = vec![Tile::BLANK; OBJECT_TILES as usize];
   let mut starts: HashMap<i64, i64> = HashMap::new();

   for place in place_sheets(plan, assets) {
      let Some(start) = place.start else {
         continue;
      };
      starts.entry(place.tag).or_insert(start);

      if let Some(tiles) = place.tiles.filter(|tiles| tiles.depth == BitsPerPixel::Four) {
         for (own, tile) in memory.iter_mut().skip(start as usize).zip(tiles.tiles) {
            *own = tile;
         }
      }
   }

   let banks = object_banks(plan);
   let mut order = Vec::new();

   for (i, sprite) in items(plan, Section::Sprites).enumerate() {
      let size = object_size(&sprite.text("shape"), sprite.number("size"))?;
      let top = (sprite.number("y") - size.1 * box_scale(sprite) / 2).rem_euclid(SPRITE_ROWS);
      let top = if top >= SCREEN_HEIGHT as i64 {
         top - SPRITE_ROWS
      } else {
         top
      };
      let place = sprite.number("priority") << SUBPRIORITY_BITS | sprite.number("subpriority");
      order.push(((place, -top, i), sprite, size));
   }

   order.sort_by_key(|&(place, ..)| place);

   for (_, sprite, (w, h)) in order.into_iter().rev() {
      let start = starts.get(&sprite.number("sheet"));
      let Some(start) = start.filter(|_| sprite.text("mode") != "window") else {
         continue;
      };
      let layer = usize::try_from(sprite.number("priority")).ok();
      let Some(layer) = layer.and_then(|priority| shown.get_mut(priority)) else {
         refuse!("list index out of range");
      };
      let bank = banks.get(&sprite.number("palette_tag")).copied().unwrap_or(0);
      let is_plain = sprite.text("affine") == "off";
      let flip = |key: &str, bit: u16| if is_plain && sprite.is_on(key) { bit } else { 0 };
      let flips = flip("hflip", FLIP_H) | flip("vflip", FLIP_V);
      let (columns, rows) = (w / SIDE, h / SIDE);

      for i in 0..columns * rows {
         let tile = usize::try_from(start + sprite.number("frame") + i).ok();
         let Some(tile) = tile.and_then(|tile| memory.get(tile)) else {
            continue;
         };
         let (column, row) = (i % columns, i / columns);
         let column = if flips & FLIP_H != 0 {
            columns - 1 - column
         } else {
            column
         };
         let row = if flips & FLIP_V != 0 { rows - 1 - row } else { row };
         let corner = (
            sprite.number("x") - w / 2 + column * SIDE,
            sprite.number("y") - h / 2 + row * SIDE,
         );
         put_tile(layer, corner, tile, flips, bank * BANK_SIZE as i64);
      }
   }

   Ok(shown)
}

/// The picture of a plan's screen.
pub fn render(plan: &Json, manifest: &Document, options: &ViewOptions) -> Outcome<PixelImage> {
   let mode = mode_of(plan)?;
   let assets = PlanAssets::new(manifest);
   let memory = load_backgrounds(plan, &assets, options.with_later)?;
   let [background, objects] = loaded_palettes(plan, &assets);
   let faded = |colors: Vec<Color5>, is_object: bool| -> Vec<Rgb> {
      let shown = colors
         .into_iter()
         .enumerate()
         .map(|(i, color)| match &options.fade {
            Some(fade) => fade.apply(color, i / BANK_SIZE, is_object),
            None => color,
         });
      shown.map(Color5::expanded).collect()
   };
   let (background, objects) = (faded(background, false), faded(objects, true));
   let active = active_layers(plan, options.with_later);
   let mut layers: Vec<(i64, ShownPixels)> = active
      .values()
      .filter(|layer| layers_of_mode(mode).contains(&layer.background) && layer.item.is_on("shown"))
      .map(|layer| (layer.item.number("priority"), layer_pixels(&memory, layer)))
      .collect();
   // The layers are in the order of their backgrounds, which decides among equal priorities.
   layers.sort_by_key(|&(priority, _)| priority);
   let sprites = sprite_pixels(plan, &assets)?;
   let mut image = PixelImage::new(SCREEN_WIDTH, SCREEN_HEIGHT);

   for at in 0..SCREEN_WIDTH * SCREEN_HEIGHT {
      let front = sprites.iter().zip(0..).find_map(|(sprites, priority)| {
         if let Some(color) = sprites[at] {
            return Some(objects[usize::from(color)]);
         }

         let of_priority = layers.iter().filter(|(own, _)| *own == priority);
         let color = of_priority.filter_map(|(_, pixels)| pixels[at]).next()?;
         Some(background[usize::from(color)])
      });
      image.set(
         at % SCREEN_WIDTH,
         at / SCREEN_WIDTH,
         front.unwrap_or(background[0]),
      );
   }

   if options.has_guides {
      draw_guides(&mut image, plan, options.with_later)?;
   }

   Ok(image)
}

/// A rectangle on the screen: left, top, width and height.
pub type ScreenArea = (i64, i64, i64, i64);

/// The place of a window on the screen.
pub fn window_area(window: Item, layers: &std::collections::BTreeMap<i64, Layer>) -> ScreenArea {
   let layer = layers.get(&window.number("bg"));
   let scroll = |key: &str| layer.map_or(0, |layer| layer.item.number(key));
   (
      window.number("x") * SIDE - scroll("scroll_x"),
      window.number("y") * SIDE - scroll("scroll_y"),
      window.number("w") * SIDE,
      window.number("h") * SIDE,
   )
}

/// The box of a sprite on the screen.
pub fn sprite_area(sprite: Item) -> Outcome<ScreenArea> {
   let (w, h) = object_size(&sprite.text("shape"), sprite.number("size"))?;
   let (w, h) = (w * box_scale(sprite), h * box_scale(sprite));
   Ok((sprite.number("x") - w / 2, sprite.number("y") - h / 2, w, h))
}

fn draw_guides(image: &mut PixelImage, plan: &Json, with_later: bool) -> Outcome<()> {
   let layers = active_layers(plan, with_later);

   for window in items(plan, Section::Windows) {
      outline(image, window_area(window, &layers));
   }

   for sprite in items(plan, Section::Sprites) {
      outline(image, sprite_area(sprite)?);
   }

   Ok(())
}

fn outline(image: &mut PixelImage, (left, top, w, h): ScreenArea) {
   let mut dot = |x: i64, y: i64| {
      if pixel_at(x, y).is_some() {
         image.set(x as usize, y as usize, GUIDE_COLOR);
      }
   };

   for x in left..left + w {
      dot(x, top);
      dot(x, top + h - 1);
   }

   for y in top..top + h {
      dot(left, y);
      dot(left + w - 1, y);
   }
}

//! What the Tileset tab shows of its tileset, drawn once per change.

use std::rc::Rc;

use crate::compilers::colors::Color5;
use crate::compilers::quantizer::MAX_COLORS;
use crate::compilers::tile::{FLIP_H, FLIP_V, TILE_SIZE};
use crate::compilers::tileset::{Palette, Tileset};
use crate::compilers::{CompiledMap, PixelImage};
use crate::drawing::{AtlasEntry, METATILE, MetatileAtlas, metatile_picture, sheet_colors, sheet_picture};
use crate::json::Json;
use crate::worlds::format::METATILE_TILES;
use crate::worlds::tilesets::{self, METATILE_SIDE, TileName};
use crate::worlds::{World, tileset_place};

/// The compiled tileset and the pictures of its parts.
#[derive(Default)]
pub struct Pictures {
   /// What they were drawn from.
   key: String,
   /// The tileset; none while it does not compile.
   pub tileset: Option<Rc<Tileset>>,
   /// Why it, or its metatiles together, do not compile.
   pub problem: Option<String>,
   /// The tilesets its metatiles are drawn with.
   pub companions: Vec<String>,
   /// Its metatiles.
   pub atlas: MetatileAtlas,
   /// All metatiles as a map without cells.
   preview: Option<Rc<CompiledMap>>,
   /// The bank a fixed tileset's sheets are shown in.
   bank: usize,
   /// The sheet shown.
   pub sheet: PixelImage,
   /// The metatile chosen.
   pub metatile: PixelImage,
   /// Grows with every picture of the sheet or the metatile drawn again.
   pub revision: u64,
   /// Grows when the metatiles are drawn again.
   pub atlas_revision: u64,
}

impl Pictures {
   /// Compiles a tileset and draws its metatiles when something they depend on changed.
   pub fn read(&mut self, world: &World, name: Option<&str>) {
      let Some(name) = name else {
         *self = Self {
            revision: self.revision + 1,
            atlas_revision: self.atlas_revision + 1,
            ..Self::default()
         };
         return;
      };
      let revision = world.tileset(name).map_or(0, |document| document.revision());
      let key = format!(
         "{}|{revision}|{}",
         world.file().revision(),
         world.tileset_key(name)
      );

      if key == self.key {
         return;
      }

      let compiled = world.compiled_tileset(name);
      self.companions = world.companions(name);
      let preview = compiled
         .as_ref()
         .map_err(Clone::clone)
         .and_then(|_| world.compiled_preview(name, &self.companions));
      self.problem = preview
         .as_ref()
         .err()
         .map(|problem| problem.message().to_string());
      self.tileset = compiled.ok();
      self.preview = preview.ok();
      let entries = self.preview.iter().flat_map(|source| {
         let names = source.dictionary.iter().enumerate();
         names.map(|(id, name)| AtlasEntry {
            name: name.clone(),
            source: Rc::clone(source),
            id,
         })
      });
      self.atlas = MetatileAtlas::new(entries.collect());
      self.key = key;
      self.atlas_revision += 1;
   }

   /// Draws the sheet and the metatile chosen. A fixed tileset's sheets are shown in a bank.
   pub fn show(&mut self, tileset: &Json, sheet: Option<&str>, metatile: Option<&str>, bank: usize) {
      self.bank = bank;
      self.revision += 1;
      let shown = self.tileset.as_ref().zip(sheet);
      self.sheet = shown
         .and_then(|(compiled, name)| {
            let sheet = compiled.sheets.get(name)?;
            Some(sheet_picture(compiled, sheet, Some(bank)))
         })
         .unwrap_or_default();
      self.metatile = metatile
         .and_then(|name| self.draw_metatile(tileset, name))
         .unwrap_or_else(|| PixelImage::new(METATILE, METATILE));
   }

   /// A sheet's width in tiles; none when the tileset does not compile or has no such sheet.
   pub fn sheet_columns(&self, sheet: &str) -> Option<usize> {
      let sheet = self.tileset.as_ref()?.sheets.get(sheet)?;
      Some(sheet.image.w / TILE_SIZE)
   }

   /// The colors a sheet is shown in.
   pub fn colors_of(&self, sheet: &str, bank: usize) -> Palette {
      let compiled = self.tileset.as_ref();
      let found = compiled.and_then(|tileset| Some((tileset, tileset.sheets.get(sheet)?)));
      found.map_or([Color5::default(); MAX_COLORS], |(tileset, sheet)| {
         sheet_colors(tileset, sheet, Some(bank))
      })
   }

   /// A metatile by its tile references, which draw even while all metatiles together do not compile, or by its raw
   /// entries.
   fn draw_metatile(&self, tileset: &Json, name: &str) -> Option<PixelImage> {
      let metatile = tilesets::metatile(tileset, name).ok()?;

      if metatile.has("entries") {
         let preview = self.preview.as_ref()?;
         let ending = format!("/{name}");
         let id = preview
            .dictionary
            .iter()
            .position(|known| known.ends_with(&ending))?;
         return Some(metatile_picture(preview, &preview.metatiles[id]));
      }

      let mut image = PixelImage::new(METATILE, METATILE);
      let tiles = metatile.entries("tiles").iter().take(METATILE_TILES);

      for (slot, tile) in tiles.enumerate() {
         if let Some(tile) = tile.as_text().and_then(TileName::parse) {
            let (x, y) = (slot % METATILE_SIDE * TILE_SIZE, slot / METATILE_SIDE * TILE_SIZE);
            self.draw_tile(&mut image, &tile, x, y);
         }
      }

      Some(image)
   }

   fn draw_tile(&self, image: &mut PixelImage, name: &TileName, left: usize, top: usize) {
      let found = self.tileset.as_ref().and_then(|tileset| {
         tileset
            .sheets
            .get(&name.sheet)?
            .tile(name.index, &name.sheet)
            .ok()
      });
      let Some(tile) = found else {
         return;
      };
      let colors = self.colors_of(&name.sheet, self.bank);
      let mut flips = 0;

      if name.is_mirrored {
         flips |= FLIP_H;
      }

      if name.is_upturned {
         flips |= FLIP_V;
      }

      for (x, y) in (0..TILE_SIZE).flat_map(|y| (0..TILE_SIZE).map(move |x| (x, y))) {
         let pixel = usize::from(tile.pixel(x, y, flips));

         if pixel != 0 {
            image.set(left + x, top + y, colors[pixel - 1].expanded());
         }
      }
   }

   /// Tiles beside and below each other, as large as the pointer carries them.
   pub fn block_picture(&self, rows: &[Vec<TileName>], factor: usize) -> PixelImage {
      let columns = rows.first().map_or(0, Vec::len);
      let mut image = PixelImage::new(columns * TILE_SIZE, rows.len() * TILE_SIZE);

      for (y, row) in rows.iter().enumerate() {
         for (x, tile) in row.iter().enumerate() {
            self.draw_tile(&mut image, tile, x * TILE_SIZE, y * TILE_SIZE);
         }
      }

      image.enlarged(factor)
   }
}

/// The bank a fixed tileset is shown in: the wanted one within the banks it owns.
pub fn shown_bank(tileset: &Json, wanted: usize) -> usize {
   let Some(place) = tileset_place::of(tileset) else {
      return wanted;
   };
   let number =
      |key: &str, missing: i64| usize::try_from(place.integer(key).unwrap_or(missing)).unwrap_or_default();
   let first = number("palette", 0);
   let last = first + number("palettes", 1).saturating_sub(1);
   wanted.max(first).min(last)
}

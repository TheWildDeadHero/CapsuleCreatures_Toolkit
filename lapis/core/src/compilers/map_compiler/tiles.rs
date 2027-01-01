//! The tiles and palettes a map puts into memory.

use super::*;

impl<'a> MapCompiler<'a> {
   /// Gives every tile the map's metatiles draw a place in VRAM, equal tiles (also flipped ones) only once, and every
   /// palette a bank in order of first use. Gives the metatiles' map entries.
   pub(super) fn pack_tiles(&mut self) -> Outcome<Vec<[u16; METATILE_TILES]>> {
      let mut lookup: HashMap<Tile, (usize, u16)> = HashMap::new();
      let mut animated: HashMap<(&str, &str, usize), usize> = HashMap::new();

      // Tile 0 is transparent.
      self.add_tile(&mut lookup, Tile::BLANK);
      let mut seen = HashSet::new();
      let tilesets: Vec<&Tileset> = self
         .metatiles
         .iter()
         .map(|(tileset, _)| *tileset)
         .filter(|t| seen.insert(t.name.as_str()))
         .collect();

      for tileset in tilesets {
         for animation in &tileset.animations {
            let mut first = Vec::new();

            // Each target's tiles get places of their own: the animation overwrites them.
            for target in &animation.targets {
               let sheet = &tileset.sheets[target.sheet.as_deref().unwrap_or_default()];
               first.push(self.tiles.len());

               for index in target.first..target.first + animation.count {
                  animated.insert((&tileset.name, &sheet.name, index), self.tiles.len());
                  self.tiles.push(sheet.tile(index, self.at)?);
               }

               self.bank_of(sheet)?;
            }

            let name = format!("{}/{}", tileset.name, animation.name);
            self.animations.push(MapAnimation {
               name,
               source: animation.clone(),
               first,
            });
         }
      }

      self.check_animations()?;
      let metatiles = self.metatiles.clone();
      let mut packed = Vec::with_capacity(metatiles.len());

      for (tileset, metatile) in metatiles {
         let mut entries = [0; METATILE_TILES];

         if let Metatile::Packed(tiles) = metatile {
            for (entry, wanted) in entries.iter_mut().zip(tiles) {
               if let Some(wanted) = wanted {
                  *entry = self.entry(tileset, wanted, &mut lookup, &animated)?;
               }
            }
         }

         packed.push(entries);
      }

      Ok(packed)
   }

   fn add_tile(&mut self, lookup: &mut HashMap<Tile, (usize, u16)>, tile: Tile) {
      for (flips, turned) in tile.orientations() {
         lookup.entry(turned).or_insert((self.tiles.len(), flips));
      }

      self.tiles.push(tile);
   }

   pub(super) fn entry(
      &mut self,
      tileset: &Tileset,
      wanted: &TileRef,
      lookup: &mut HashMap<Tile, (usize, u16)>,
      animated: &HashMap<(&str, &str, usize), usize>,
   ) -> Outcome<u16> {
      let sheet = &tileset.sheets[&wanted.sheet];
      let bank = (self.bank_of(sheet)? << ENTRY_BANK_SHIFT) as u16;

      if let Some(&moving) = animated.get(&(tileset.name.as_str(), sheet.name.as_str(), wanted.index)) {
         return Ok(moving as u16 | wanted.flips | bank);
      }

      let tile = sheet.tile(wanted.index, self.at)?;

      if !lookup.contains_key(&tile) {
         self.add_tile(lookup, tile);
      }

      // The stored tile may be a flipped copy: combining both flips gives the one to draw.
      let (index, flips) = lookup[&tile];
      Ok(index as u16 | (flips ^ wanted.flips) | bank)
   }

   fn bank_of(&mut self, sheet: &Sheet) -> Outcome<usize> {
      let (bank, _) = self.banks.insert_full(sheet.group.clone());

      if bank >= MAX_PALETTES {
         refuse!(
            "{}: uses {} palettes; a map has {MAX_PALETTES} (fixed palettes for now; per-chunk palette streaming \
             comes later)",
            self.at,
            self.banks.len()
         );
      }

      Ok(bank)
   }

   pub(super) fn check_animations(&self) -> Outcome<()> {
      if self.animations.len() > MAX_ANIMATIONS {
         refuse!(
            "{}: {} tile animations; at most {MAX_ANIMATIONS}",
            self.at,
            self.animations.len()
         );
      }

      let more: usize = self
         .animations
         .iter()
         .map(|animation| animation.first.len() - 1)
         .sum();

      if more > MAX_ANIMATION_TARGETS {
         refuse!(
            "{}: its animations have {more} more targets; at most {MAX_ANIMATION_TARGETS}",
            self.at
         );
      }

      Ok(())
   }

   /// Loads each fixed tileset at its place: no renumbering and no removal of equal tiles. Gives the palette banks.
   pub(super) fn load_fixed(&mut self, uses: Option<&[String]>) -> Outcome<Vec<Palette>> {
      let placed: Option<Vec<_>> = uses.and_then(|uses| {
         uses
            .iter()
            .map(|t| Some((&self.tilesets[t], self.tilesets[t].place.as_ref()?)))
            .collect()
      });
      let Some(placed) = placed else {
         refuse!(
            "{}: a map drawing from fixed tilesets lists its tilesets, all of them fixed",
            self.at
         );
      };

      let tile_count = placed
         .iter()
         .map(|(_, place)| place.tile + place.tiles)
         .max()
         .unwrap_or(0);
      let bank_count = placed
         .iter()
         .map(|(_, place)| place.palette + place.palettes)
         .max()
         .unwrap_or(0);
      let mut tile_owner = vec![None; tile_count];
      let mut bank_owner = vec![None; bank_count];
      let mut palettes = vec![[Color5::default(); MAX_COLORS]; bank_count];
      self.tiles = vec![Tile::BLANK; tile_count];

      for (tileset, place) in placed {
         let name = tileset.name.as_str();
         self.claim(&mut tile_owner, place.tile, place.tiles, name, "VRAM tile")?;
         self.claim(
            &mut bank_owner,
            place.palette,
            place.palettes,
            name,
            "palette bank",
         )?;
         let sheet = &tileset.sheets[&place.sheet];

         for i in 0..sheet.tile_count() {
            self.tiles[place.tile + i] = sheet.tile(i, self.at)?;
         }

         for (i, colors) in tileset.bank_colors.iter().enumerate() {
            palettes[place.palette + i] = *colors;
         }

         for animation in &tileset.animations {
            self.animations.push(MapAnimation {
               name: format!("{name}/{}", animation.name),
               source: animation.clone(),
               first: animation
                  .targets
                  .iter()
                  .map(|target| place.tile + target.first)
                  .collect(),
            });
         }
      }

      Ok(palettes)
   }

   fn claim<'n>(
      &self,
      owner: &mut [Option<&'n str>],
      first: usize,
      count: usize,
      tileset: &'n str,
      what: &str,
   ) -> Outcome<()> {
      for (i, slot) in owner.iter_mut().enumerate().skip(first).take(count) {
         if let Some(other) = slot.replace(tileset) {
            let (at, other, tileset) = (self.at, repr_text(other), repr_text(tileset));
            refuse!("{at}: tilesets {other} and {tileset} both place {what} {i}");
         }
      }

      Ok(())
   }
}

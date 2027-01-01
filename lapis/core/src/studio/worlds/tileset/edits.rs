//! What the Tileset tab does to its tileset.

use std::path::Path;
use std::rc::Rc;

use super::maker_view::Stroke;
use super::{TilesetPanel, bank_view::Swatch};
use crate::assets::picture_files;
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;
use crate::python_text::stripped;
use crate::refuse;
use crate::studio::form::{Element, Kind};
use crate::studio::page::{Answer, Ask, AskKind};
use crate::worlds::format::METATILE_TILES;
use crate::worlds::tileset_place::{self, EntryParts};
use crate::worlds::tilesets::{self, Axis, METATILE_SIDE, TileName};

/// The questions.
const NEW_TILESET: &str = "new_tileset";
const IMPORT_SHEET: &str = "import_sheet";
const IMPORT_INDEXED: &str = "import_indexed";
const RENAME_METATILE: &str = "rename_metatile";
const KEY_COLOR: &str = "key_color";
const BANK_COLOR: &str = "bank_color";

/// The names sheet images may have.
const SHEET_PATTERNS: [&str; 6] = ["*.png", "*.bmp", "*.gif", "*.jpg", "*.jpeg", "*.ppm"];

/// The names indexed sheets have.
const INDEXED_PATTERNS: [&str; 1] = ["*.png"];

/// The transparent color a question starts with.
const USUAL_KEY: &str = "#ff00ff";

/// The color a bank that is not listed yet starts with.
const BLACK: &str = "#000000";

/// The name of a new metatile, before a number.
const METATILE_NAME: &str = "metatile";

/// Tiles to put into a metatile: rows of them, or none to clear a slot.
type Tiles = Vec<Vec<Option<TileName>>>;

/// A file's name without its ending.
fn stem(path: &Path) -> String {
   path
      .file_stem()
      .unwrap_or_default()
      .to_string_lossy()
      .into_owned()
}

fn add_blank_metatile(tileset: &mut Json) -> Outcome<String> {
   if tileset_place::is_fixed(tileset) {
      tileset_place::add_metatile(tileset, METATILE_NAME, None)
   } else {
      let empty = [const { None }; METATILE_TILES];
      Ok(tilesets::add_metatile(tileset, METATILE_NAME, empty))
   }
}

/// Puts tiles of a fixed tileset's sheet into a metatile as raw entries; a slot without a tile gets entry 0.
fn place_entries(tileset: &mut Json, name: &str, slot: usize, rows: &Tiles, bank: usize) -> Outcome<()> {
   let place = tileset_place::of(tileset).cloned().unwrap_or_default();
   let sheet = place.text("sheet").unwrap_or("None");
   let first = place.integer("tile").unwrap_or_default();

   for (y, row) in (slot / METATILE_SIDE..METATILE_SIDE).zip(rows) {
      for (x, tile) in (slot % METATILE_SIDE..METATILE_SIDE).zip(row) {
         let entry = match tile {
            Some(tile) if tile.sheet != sheet => refuse!(
               "raw entries name VRAM tiles: pick tiles of the placement's sheet ({sheet}), not {}",
               tile.sheet
            ),
            Some(tile) => EntryParts {
               tile: first + tile.index as i64,
               is_mirrored: tile.is_mirrored,
               is_upturned: tile.is_upturned,
               bank: bank as i64,
            }
            .entry()?,
            None => 0,
         };
         tileset_place::set_entry(tileset, name, (y * METATILE_SIDE + x) as i64, entry)?;
      }
   }

   Ok(())
}

impl TilesetPanel {
   /// Changes the tileset as one step, with the maps that number all its metatiles.
   pub(super) fn change<T>(
      &mut self,
      label: &str,
      change: impl FnOnce(&mut Json) -> Outcome<T>,
   ) -> Option<T> {
      self.change_file(label, |file| file.edit(label, change))
   }

   /// A [`TilesetPanel::change`] of the tileset with its images.
   fn change_file<T>(&mut self, label: &str, change: impl FnOnce(&DocumentRef) -> Outcome<T>) -> Option<T> {
      let world = Rc::clone(&self.desk.world);
      let (name, file) = (self.tileset.clone()?, self.tileset_file()?);
      let (result, renumbered) = self
         .desk
         .step(label, &file, || world.edit_tileset(&name, label, change))?;

      if !renumbered.is_empty() {
         self.desk.say(format!(
            "Renumbered {} map(s) with an \"all\" dictionary",
            renumbered.len()
         ));
      }

      Some(result)
   }

   /// Whether there is a tileset; says that none is chosen otherwise.
   pub(super) fn has_tileset(&mut self, action: &str) -> bool {
      if self.tileset.is_none() {
         self.desk.explain(action, "tileset");
      }

      self.tileset.is_some()
   }

   /// Runs a button.
   pub(super) fn action(&mut self, id: &str) {
      match id {
         "new_tileset" => self.desk.ask_name(NEW_TILESET, "New tileset", "Name:", ""),
         "import_sheet" => {
            if self.has_tileset("Import sheet image") {
               self.ask_image(IMPORT_SHEET, "Import sheet", &SHEET_PATTERNS);
            }
         }
         "import_indexed" => {
            if self.has_tileset("Import indexed sheet") {
               self.ask_image(IMPORT_INDEXED, "Import indexed sheet", &INDEXED_PATTERNS);
            }
         }
         "from_blocks" => self.make_from_blocks(),
         "key_choose" => self.ask_key_color(),
         "key_clear" => self.set_key_color(None),
         "new_metatile" => {
            if self.has_tileset("New metatile")
               && let Some(name) = self.change("New metatile", add_blank_metatile)
            {
               self.metatile = Some(name);
            }
         }
         "rename_metatile" => match self.metatile.clone() {
            Some(name) => {
               self
                  .desk
                  .ask_name(RENAME_METATILE, "Rename metatile", "Name:", &name);
            }
            None => self.desk.explain("Rename metatile", "metatile"),
         },
         "delete_metatile" => match self.metatile.clone() {
            Some(name) => {
               self.change("Delete metatile", |tileset| {
                  tilesets::remove_metatile(tileset, &name)
               });
            }
            None => self.desk.explain("Delete metatile", "metatile"),
         },
         _ => {}
      }
   }

   fn ask_image(&mut self, id: &str, title: &str, patterns: &[&str]) {
      self.desk.ask(Ask::path(id, AskKind::OpenFile, title, patterns));
   }

   fn ask_color(&mut self, id: &str, title: &str, color: &str) {
      let element = Element::new(Kind::Color, "color", "Color").with_value(color);
      self.desk.ask(Ask::form(id, title, "OK", vec![element]));
   }

   fn ask_key_color(&mut self) {
      let color = self.read(|tileset| {
         let sheet = tilesets::sheet(tileset, self.sheet.as_deref()?).ok()?;
         sheet.text("transparent").map(str::to_string)
      });
      self.ask_color(
         KEY_COLOR,
         "Transparent color",
         color.as_deref().unwrap_or(USUAL_KEY),
      );
   }

   /// Asks for the color of a bank's entry.
   pub(super) fn ask_bank_color(&mut self, swatch: Swatch) {
      let color = self.bank_view.color(swatch).unwrap_or(BLACK).to_string();
      let title = format!("Bank {} entry {}", swatch.0, swatch.1);
      self.swatch = Some(swatch);
      self.ask_color(BANK_COLOR, &title, &color);
   }

   /// Takes the answer to a question of the tab.
   pub(super) fn take_answer(&mut self, id: &str, answer: &Answer) {
      match id {
         NEW_TILESET => {
            if let Some(name) = answer.value("name").map(stripped).filter(|name| !name.is_empty()) {
               self.add_tileset(name);
            }
         }
         RENAME_METATILE => {
            if let Some(name) = answer.value("name").map(stripped).filter(|name| !name.is_empty()) {
               self.rename_metatile(name);
            }
         }
         IMPORT_SHEET | IMPORT_INDEXED => {
            if let Some(path) = answer.value("path").filter(|path| !path.is_empty()) {
               self.import_sheet(Path::new(path), id == IMPORT_INDEXED);
            }
         }
         KEY_COLOR => {
            if let Some(color) = answer.value("color") {
               self.set_key_color(Some(color));
            }
         }
         BANK_COLOR => {
            if let (Some(color), Some((bank, entry))) = (answer.value("color"), self.swatch.take()) {
               self.change("Bank color", |tileset| {
                  tileset_place::set_bank_color(tileset, bank as i64, entry as i64, color)
               });
            }
         }
         _ => {}
      }
   }

   fn add_tileset(&mut self, name: &str) {
      match self.desk.world.add_tileset(name) {
         Ok(_) => self.choose_tileset(Some(name.to_string())),
         Err(refused) => self.desk.warn("New tileset", refused.message()),
      }
   }

   fn import_sheet(&mut self, path: &Path, is_indexed: bool) {
      let name = stem(path);
      let added = if is_indexed {
         self.change_file("Import indexed sheet", |file| {
            tilesets::add_indexed_sheet(file, &name, path)
         })
      } else {
         match picture_files::read(path) {
            Ok(image) => self.change_file("Import sheet", |file| {
               tilesets::add_image_sheet(file, &name, image)
            }),
            Err(problem) => {
               self.desk.warn("Import sheet", problem.message());
               None
            }
         }
      };

      if added.is_some() {
         self.choose_sheet(added);
      }
   }

   fn make_from_blocks(&mut self) {
      let action = "Metatiles from sheet blocks";
      let compiled = self.pictures.tileset.clone();
      let sheet = compiled
         .as_ref()
         .zip(self.sheet.as_ref())
         .and_then(|(compiled, name)| compiled.sheets.get(name));
      let Some(sheet) = sheet else {
         let missing = if self.tileset.is_some() {
            "sheet"
         } else {
            "tileset"
         };
         self.desk.explain(action, missing);
         return;
      };

      if self.is_fixed() {
         self
            .desk
            .say("A fixed tileset's metatiles are raw entries: make them in the maker");
         return;
      }

      let added = self.change("Metatiles from sheet", |tileset| {
         tilesets::metatiles_from_sheet(tileset, sheet)
      });

      if let Some(added) = added {
         self.desk.say(format!("{} metatiles added", added.len()));
      }
   }

   fn rename_metatile(&mut self, new: &str) {
      let (Some(tileset), Some(old)) = (self.tileset.clone(), self.metatile.clone()) else {
         return;
      };

      if new == old {
         return;
      }

      match self.desk.world.rename_metatile(&tileset, &old, new) {
         Ok(changed) => {
            let maps = if changed.is_empty() {
               "none".to_string()
            } else {
               changed.join(", ")
            };
            self.metatile = Some(new.to_string());
            self.desk.say(format!("Renamed; maps updated: {maps}"));
         }
         Err(refused) => self.desk.warn("Rename metatile", refused.message()),
      }
   }

   // -- transparent color --------------------------------------------------------------------------------------------

   /// Takes the color of a pixel of the sheet's own image as its transparent one.
   pub(super) fn pick_color(&mut self, x: i32, y: i32) {
      self.sheet_view.picks_color = false;
      let file = self.tileset_file();
      let color = file
         .zip(self.sheet.as_ref())
         .and_then(|(file, sheet)| tilesets::source_color(&file, sheet, x, y));

      match color {
         Some(color) => self.set_key_color(Some(&color)),
         None => self.desk.say("Could not read that pixel of the source image"),
      }
   }

   fn set_key_color(&mut self, color: Option<&str>) {
      let Some(sheet) = self.sheet.clone() else {
         let missing = if self.tileset.is_some() {
            "sheet"
         } else {
            "tileset"
         };
         self.desk.explain("Transparent color", missing);
         return;
      };
      let changed = self.change("Transparent color", |tileset| {
         tilesets::set_transparent(tileset, &sheet, color)
      });

      if changed.is_some() {
         let shown = color.unwrap_or("none");
         self.desk.say(format!("Transparent color of {sheet}: {shown}"));
      }
   }

   // -- the maker ----------------------------------------------------------------------------------------------------

   /// Puts tiles into the metatile chosen, or into a new one when there is none.
   fn place(&mut self, label: &str, slots: &[usize], rows: &Tiles) {
      let (chosen, bank) = (self.metatile.clone(), self.bank);
      let label = if chosen.is_some() { label } else { "New metatile" };
      let name = self.change(label, |tileset| {
         let name = match chosen {
            Some(name) => name,
            None => add_blank_metatile(tileset)?,
         };

         for &slot in slots {
            if tileset_place::is_fixed(tileset) {
               place_entries(tileset, &name, slot, rows, bank)?;
            } else {
               tilesets::place_tiles(tileset, &name, slot, rows)?;
            }
         }

         Ok(name)
      });
      self.metatile = name.or(self.metatile.take());
   }

   /// The picked tiles, mirrored as the boxes say.
   fn stamp(&self) -> Option<Tiles> {
      let rows = self.picked_block(self.is_mirrored, self.is_upturned)?;
      let row = |row: Vec<TileName>| row.into_iter().map(Some).collect();
      Some(rows.into_iter().map(row).collect())
   }

   /// Stamps the picked tiles on the slots drawn over, or clears them.
   pub(super) fn paint(&mut self, stroke: &Stroke) {
      if !stroke.is_stamp {
         if self.metatile.is_some() {
            self.place("Clear tile", &stroke.slots, &vec![vec![None]]);
         }

         return;
      }

      match self.stamp() {
         Some(rows) => self.place("Set tile", &stroke.slots, &rows),
         None => {
            self.picked = None;
            self.desk.say("Pick a tile on the sheet first.");
         }
      }
   }

   /// Puts the tiles carried from the sheet into the metatile.
   pub(super) fn drop_tiles(&mut self, slot: usize) {
      if let Some(rows) = self.stamp() {
         self.place("Drop tiles", &[slot], &rows);
      }
   }

   /// Makes a new metatile of the tiles carried from the sheet.
   pub(super) fn drop_as_metatile(&mut self) {
      let kept = self.metatile.take();
      self.drop_tiles(0);
      self.metatile = self.metatile.take().or(kept);
   }

   /// Mirrors a tile of the metatile.
   pub(super) fn flip(&mut self, slot: usize, axis: Axis) {
      let Some(name) = self.metatile.clone() else {
         return;
      };
      let key = if self.is_fixed() { "entries" } else { "tiles" };
      let tile = self.read(|tileset| {
         let metatile = tilesets::metatile(tileset, &name).ok()?;
         metatile.entries(key).get(slot).cloned()
      });

      match tile {
         Some(Json::Integer(entry)) if key == "entries" => {
            let mut parts = EntryParts::of(entry);
            let flag = match axis {
               Axis::Horizontal => &mut parts.is_mirrored,
               Axis::Vertical => &mut parts.is_upturned,
            };
            *flag = !*flag;
            self.change("Flip tile", |tileset| {
               tileset_place::set_entry(tileset, &name, slot as i64, parts.entry()?)
            });
         }
         Some(Json::Text(_)) if key == "tiles" => {
            self.change("Flip tile", |tileset| {
               tilesets::flip_tile(tileset, &name, slot, axis)
            });
         }
         _ => {}
      }
   }
}

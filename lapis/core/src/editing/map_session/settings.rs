//! The session's edits besides the cells: layers, border, tilesets, and the world's maps and their groups.

use super::{MapSession, MapTool, stamped_cells};
use crate::error::Outcome;
use crate::json::Json;
use crate::worlds::format::Cell;
use crate::worlds::map_border::{self, MapBorder};
use crate::worlds::{NewMap, Stamp, map_cells, map_dictionary, map_layers};

impl MapSession {
   // -- the map's settings -------------------------------------------------------------------------------------------

   /// Adds a tile layer on a free background and chooses it.
   pub fn add_layer(&mut self, bg: i64) {
      if self.edit_map("Add layer", |_, map| map_layers::add(map, bg).map(drop)) {
         self.current_bg = Some(bg);
         self.changed();
      }
   }

   /// Removes the current tile layer with everything painted on it.
   pub fn remove_layer(&mut self) {
      match self.layer() {
         Some(layer) => {
            self.edit_map("Remove layer", |_, map| map_layers::remove(map, layer));
         }
         None => self.say("Pick a tile layer (not Attributes) to remove"),
      }
   }

   /// Changes the current tile layer; a hidden layer stays hidden on its new background.
   pub fn set_layer(&mut self, bg: i64, priority: i64, purpose: &str) {
      let (Some(layer), Some(old_bg)) = (self.layer(), self.current_bg) else {
         return;
      };
      let layers = self.layers();
      let now = &layers[layer];

      if (bg, priority, purpose) == (old_bg, map_layers::priority(now), map_layers::purpose(now)) {
         return;
      }

      if bg != old_bg && layers.iter().any(|other| map_layers::bg(other) == bg) {
         self.say(format!("BG{bg} already holds another layer of this map"));
         self.changed();
         return;
      }

      if self.edit_map("Layer", |_, map| {
         map_layers::set(map, layer, bg, priority, purpose)
      }) {
         self.current_bg = Some(bg);

         if self.hidden_bgs.remove(&old_bg) {
            self.hidden_bgs.insert(bg);
         }

         self.changed();
      }
   }

   /// The border cells a drag covers: each cell gets the whole stamp, whatever paints it.
   pub fn border_footprint(&self, drag: &[Cell]) -> Vec<Cell> {
      match &self.stamp {
         Some(stamp) => stamped_cells(stamp, drag),
         None => drag.to_vec(),
      }
   }

   /// Paints border cells of the current tile layer, or clears them.
   pub fn paint_border(&mut self, cells: &[Cell]) {
      let Some(layer) = self.layer() else {
         self.say("The border has no attributes (it is always blocked): pick a tile layer to paint it");
         return;
      };

      if matches!(self.tool, MapTool::Clear | MapTool::Erase) {
         self.edit_map("Clear border", |_, map| map_border::clear(map, layer, cells));
      } else if let (Some(stamp), Some(&anchor)) = (self.stamp.clone(), cells.first()) {
         let covered = self.border_footprint(cells);
         self.edit_map("Paint border", |world, map| {
            map_border::paint(map, layer, &covered, &stamp, anchor, &|t| world.metatile_names(t))
         });
      } else {
         self.say("Pick a metatile in the palette first");
      }
   }

   /// Takes a border cell's metatile on the current layer as what is painted next.
   pub fn pick_border(&mut self, cell: Cell) {
      let (Some(document), Some(layer)) = (self.document(), self.layer()) else {
         return;
      };
      let border = MapBorder::of(&document.data());

      if border.area().contains(cell) {
         let index = border.patterns[layer][(cell.y * border.w + cell.x) as usize];

         if let Some(name) = self.name_of(index) {
            self.select_stamp(Stamp::single(&name));
         }
      }
   }

   /// Changes the border's size.
   pub fn resize_border(&mut self, w: i64, h: i64) {
      let area = self
         .document()
         .map(|document| MapBorder::of(&document.data()).area());

      if area.is_some_and(|area| (i64::from(area.w), i64::from(area.h)) == (w, h)) {
         return;
      }

      self.edit_map("Border size", |_, map| map_border::resize(map, w, h));
   }

   /// Changes the color behind every layer ("#rrggbb").
   pub fn set_backdrop(&mut self, color: &str) {
      self.edit_map("Backdrop", |_, map| {
         map.set("backdrop", color);
         Ok(())
      });
   }

   /// Removes the chunks without a painted cell.
   pub fn trim(&mut self) {
      self.edit_map("Remove empty chunks", |_, map| {
         map_cells::trim(map);
         Ok(())
      });
   }

   /// Sets the tilesets the map draws from.
   pub fn set_tilesets(&mut self, tilesets: &[String]) {
      let order = self.world.tileset_names();
      let mut chosen = tilesets.to_vec();
      chosen.sort_by_key(|t| order.iter().position(|known| known == t));
      self.edit_map("Map tilesets", |world, map| {
         map_dictionary::set_tilesets(map, &chosen, &order, &|t| world.metatile_names(t))
      });
   }

   /// Makes the map's dictionary every metatile of its tilesets, or the metatiles painted.
   pub fn set_uses_all(&mut self, all: bool) {
      if self
         .document()
         .is_some_and(|document| map_dictionary::uses_all(&document.data()) == all)
      {
         return;
      }

      self.edit_map("Dictionary", |world, map| {
         map_dictionary::set_uses_all(map, all, &|t| world.metatile_names(t))
      });
   }

   // -- the world's maps ---------------------------------------------------------------------------------------------

   /// Adds a blank map and shows it.
   pub fn add_map(&mut self, name: &str, tilesets: &[String], group: &[String]) {
      let start = NewMap {
         tilesets: tilesets.to_vec(),
         group: group.to_vec(),
         ..NewMap::default()
      };

      match self.world.add_map(name, start) {
         Ok(_) => {
            self.select_map(name);
            self.edited_last = Some(self.world.file().clone());
         }
         Err(refused) => self.warn("New map", refused.message()),
      }
   }

   /// Changes the world's map groups, as one undo step. Tells whether it went through.
   pub fn edit_groups(&mut self, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> bool {
      let file = self.world.file().clone();
      self.run(label, &file, |_, world| change(world))
   }
}

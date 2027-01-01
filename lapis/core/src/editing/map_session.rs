//! The state and actions of the map editor without a window.

mod settings;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::palette::PaletteSection;
use crate::compilers::CompiledMap;
use crate::documents::DocumentRef;
use crate::drawing::{AtlasEntry, MetatileAtlas};
use crate::error::{Outcome, StudioError};
use crate::json::Json;
use crate::worlds::format::{
   AttributeField, Cell, CellArea, MAX_ANIMATIONS, MAX_METATILES, MAX_PALETTES, MAX_TILES,
};
use crate::worlds::{Stamp, World, map_cells, map_dictionary, map_layers};

/// Letters of a behavior shown on a cell.
const SHORT_NAME_LENGTH: usize = 4;

/// The map tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapTool {
   /// Paints cells along a drag.
   #[default]
   Paint,
   /// Paints a rectangle.
   Rectangle,
   /// Fills the area that shows the same thing.
   Fill,
   /// Clears the current layer; the cells stay painted.
   Clear,
   /// Unpaints cells on every layer.
   Erase,
   /// Takes what a cell shows.
   Pick,
}

impl MapTool {
   /// The tools in toolbar order.
   pub const ALL: [Self; 6] = [
      Self::Paint,
      Self::Rectangle,
      Self::Fill,
      Self::Clear,
      Self::Erase,
      Self::Pick,
   ];

   /// The tool's name in action files.
   pub const fn name(self) -> &'static str {
      match self {
         Self::Paint => "paint",
         Self::Rectangle => "rectangle",
         Self::Fill => "fill",
         Self::Clear => "clear",
         Self::Erase => "erase",
         Self::Pick => "pick",
      }
   }

   /// The tool with a name.
   pub fn named(name: &str) -> Option<Self> {
      Self::ALL.into_iter().find(|tool| tool.name() == name)
   }

   /// Whether the tool puts a stamp down.
   const fn paints_stamp(self) -> bool {
      matches!(self, Self::Paint | Self::Rectangle | Self::Fill)
   }
}

/// The map and layer being edited, what is painted, and every tool of the map editor. After every action,
/// [`MapSession::revision`] tells whether something shown changed, and [`MapSession::take_status`] gives the line for
/// the status bar.
pub struct MapSession {
   /// The world.
   world: Rc<World>,
   map_name: Option<String>,
   tool: MapTool,
   stamp: Option<Stamp>,
   field: AttributeField,
   field_value: i64,
   /// The value painted for Encounter; choosing another attribute keeps it.
   has_encounters: bool,
   field_behavior: Option<String>,
   attributes_shown: bool,
   front_faded: bool,
   hidden_bgs: HashSet<i64>,
   /// The current tile layer's background; none for the attribute layer.
   current_bg: Option<i64>,
   /// False until a map with tile layers was shown: it starts on its back one, not the attributes.
   layer_chosen: bool,
   names: Vec<String>,
   palette: Vec<PaletteSection>,
   atlas: MetatileAtlas,
   /// What the atlas was drawn for.
   atlas_key: Option<String>,
   atlas_revision: u64,
   compiled: Option<Rc<CompiledMap>>,
   error: Option<String>,
   /// The document the last edit changed when it was not the map: Undo takes that back first.
   edited_last: Option<DocumentRef>,
   status: Option<String>,
   /// The last edit that was refused: what it was called, and why.
   refusal: Option<(String, String)>,
   revision: u64,
}

impl MapSession {
   /// Starts editing a world, on its first map.
   pub fn new(world: Rc<World>) -> Self {
      let mut session = Self {
         world,
         map_name: None,
         tool: MapTool::default(),
         stamp: None,
         field: AttributeField::Collision,
         field_value: 1,
         has_encounters: true,
         field_behavior: None,
         attributes_shown: true,
         front_faded: false,
         hidden_bgs: HashSet::new(),
         current_bg: None,
         layer_chosen: false,
         names: Vec::new(),
         palette: Vec::new(),
         atlas: MetatileAtlas::default(),
         atlas_key: None,
         atlas_revision: 0,
         compiled: None,
         error: None,
         edited_last: None,
         status: None,
         refusal: None,
         revision: 0,
      };
      session.refresh();
      session
   }

   // -- what is shown ------------------------------------------------------------------------------------------------

   /// The world.
   pub fn world(&self) -> &Rc<World> {
      &self.world
   }

   /// The map being edited.
   pub fn map_name(&self) -> Option<&str> {
      self.map_name.as_deref()
   }

   /// The tool in use.
   pub fn tool(&self) -> MapTool {
      self.tool
   }

   /// What Paint puts down; nothing when nothing is chosen.
   pub fn stamp(&self) -> Option<&Stamp> {
      self.stamp.as_ref()
   }

   /// The attribute painted and shown.
   pub fn field(&self) -> AttributeField {
      self.field
   }

   /// The value painted for a numeric attribute. The ones that are no number have values of their own.
   pub fn field_value(&self) -> i64 {
      self.field_value
   }

   /// Whether painting Encounter turns encounters on.
   pub fn has_encounters(&self) -> bool {
      self.has_encounters
   }

   /// The behavior painted; nothing when the world has none.
   pub fn field_behavior(&self) -> Option<&str> {
      self.field_behavior.as_deref()
   }

   /// Whether the attribute is drawn over the cells.
   pub fn attributes_shown(&self) -> bool {
      self.attributes_shown
   }

   /// Whether the layers in front of the current one are drawn see-through.
   pub fn front_faded(&self) -> bool {
      self.front_faded
   }

   /// The map's resolved metatile dictionary.
   pub fn names(&self) -> &[String] {
      &self.names
   }

   /// The tilesets the palette shows, with their metatiles.
   pub fn palette(&self) -> &[PaletteSection] {
      &self.palette
   }

   /// The metatiles' pictures.
   pub fn atlas(&self) -> &MetatileAtlas {
      &self.atlas
   }

   /// Grows when the metatiles' pictures were drawn again.
   pub fn atlas_revision(&self) -> u64 {
      self.atlas_revision
   }

   /// Why the map does not compile.
   pub fn error(&self) -> Option<&str> {
      self.error.as_deref()
   }

   /// The map compiled; nothing when it does not compile.
   pub fn compiled(&self) -> Option<&Rc<CompiledMap>> {
      self.compiled.as_ref()
   }

   /// Grows with every change of anything shown.
   pub fn revision(&self) -> u64 {
      self.revision
   }

   /// The line for the status bar since the last call.
   pub fn take_status(&mut self) -> Option<String> {
      self.status.take()
   }

   /// The map's document; nothing without a map.
   pub fn document(&self) -> Option<DocumentRef> {
      self.world.map(self.map_name.as_deref()?).ok()
   }

   /// The map's tile layers.
   pub fn layers(&self) -> Vec<Json> {
      self
         .document()
         .map(|document| map_layers::of(&document.data()).to_vec())
         .unwrap_or_default()
   }

   /// The current tile layer's index; nothing on the attribute layer.
   pub fn layer(&self) -> Option<usize> {
      let current = self.current_bg?;
      map_layers::of(&self.document()?.data())
         .iter()
         .position(|layer| map_layers::bg(layer) == current)
   }

   // -- choosing -----------------------------------------------------------------------------------------------------

   fn changed(&mut self) {
      self.revision += 1;
   }

   /// Shows a line in the status bar.
   pub fn say(&mut self, line: impl Into<String>) {
      self.status = Some(line.into());
   }

   /// Tells about an edit that was refused, in the status bar and for a message.
   fn warn(&mut self, label: &str, problem: &str) {
      self.say(format!("{label}: {problem}"));
      self.refusal = Some((label.to_string(), problem.to_string()));
   }

   /// The edit refused since the last call: what it was called, and why.
   pub fn take_refusal(&mut self) -> Option<(String, String)> {
      self.refusal.take()
   }

   /// Shows another map. One whose file cannot be read is not shown; the status line says why.
   pub fn select_map(&mut self, name: &str) {
      if let Err(problem) = self.world.map(name) {
         self.say(format!("{name}: {problem}"));
         return;
      }

      self.map_name = Some(name.to_string());
      self.edited_last = None;
      self.refresh();
   }

   /// Chooses a tool.
   pub fn select_tool(&mut self, chosen: MapTool) {
      self.tool = chosen;
      self.changed();
   }

   /// Chooses the layer painted on: a tile layer's index, or none for the attribute layer.
   pub fn select_layer(&mut self, index: Option<usize>) {
      self.current_bg = index.and_then(|i| self.layers().get(i).map(map_layers::bg));
      self.changed();
   }

   /// Chooses what Paint puts down.
   pub fn select_stamp(&mut self, chosen: Stamp) {
      self.stamp = Some(chosen);
      self.changed();
   }

   /// Chooses the attribute painted and shown.
   pub fn select_field(&mut self, chosen: AttributeField) {
      self.field = chosen;

      if !matches!(chosen, AttributeField::Behavior | AttributeField::Encounter) {
         self.field_value = self.field_value.min(chosen.highest());
      }

      self.changed();
   }

   /// Chooses the attribute value painted (Encounter: 1 or 0).
   pub fn select_value(&mut self, value: i64) {
      if self.field == AttributeField::Encounter {
         self.has_encounters = value != 0;
      } else {
         self.field_value = value.clamp(0, self.field.highest());
      }

      self.changed();
   }

   /// Chooses the behavior painted.
   pub fn select_behavior(&mut self, name: Option<&str>) {
      self.field_behavior = name.map(str::to_string);
      self.changed();
   }

   /// Whether a tile layer is drawn.
   pub fn is_shown(&self, index: usize) -> bool {
      self
         .layers()
         .get(index)
         .is_some_and(|layer| !self.hidden_bgs.contains(&map_layers::bg(layer)))
   }

   /// Shows or hides a tile layer.
   pub fn show_layer(&mut self, index: usize, shown: bool) {
      let Some(bg) = self.layers().get(index).map(map_layers::bg) else {
         return;
      };

      if if shown {
         self.hidden_bgs.remove(&bg)
      } else {
         self.hidden_bgs.insert(bg)
      } {
         self.changed();
      }
   }

   /// Shows or hides the attribute drawn over the cells.
   pub fn show_attributes(&mut self, shown: bool) {
      self.attributes_shown = shown;
      self.changed();
   }

   /// Draws the layers in front of the current one see-through, or not.
   pub fn fade_front(&mut self, faded: bool) {
      self.front_faded = faded;
      self.changed();
   }

   /// Whether a tile layer is drawn see-through: it lies in front of the current one.
   pub fn is_faded(&self, index: usize) -> bool {
      let (true, Some(current), Some(document)) = (self.front_faded, self.layer(), self.document()) else {
         return false;
      };
      let order = map_layers::draw_order(&document.data());
      let place = |layer| order.iter().position(|&i| i == layer);
      place(index) > place(current)
   }

   // -- undo ---------------------------------------------------------------------------------------------------------

   /// The document Undo and Redo act on: the map, or the world or another document right after a change
   /// to it.
   pub fn undo_target(&self) -> Option<DocumentRef> {
      let has_steps = |own: &&DocumentRef| own.undo_label().or(own.redo_label()).is_some();
      let other = self.edited_last.as_ref().filter(has_steps).cloned();
      other.or_else(|| self.document())
   }

   /// Undo and Redo act on another document than the map from now on: a change was made in it.
   pub fn follow(&mut self, document: DocumentRef) {
      self.edited_last = Some(document);
   }

   /// Takes the last change back.
   pub fn undo(&mut self) {
      if self.undo_target().is_some_and(|document| document.undo()) {
         self.refresh();
      }
   }

   /// Applies the last change taken back again.
   pub fn redo(&mut self) {
      if self.undo_target().is_some_and(|document| document.redo()) {
         self.refresh();
      }
   }

   /// Writes every changed file.
   pub fn save(&mut self) -> Outcome<()> {
      let result = self.world.save_all();
      self.changed();
      result
   }

   /// Reads the world again after a change: palette, pictures and compile result.
   pub fn refresh(&mut self) {
      let known = self.world.map_names();

      if self.map_name.as_ref().is_none_or(|name| !known.contains(name)) {
         self.map_name = known.into_iter().find(|name| self.world.map(name).is_ok());
      }

      let behaviors = self.world.behavior_names();

      if self
         .field_behavior
         .as_ref()
         .is_none_or(|name| !behaviors.contains(name))
      {
         self.field_behavior = behaviors.into_iter().next();
      }

      self.read_map();
      self.changed();
   }

   fn read_map(&mut self) {
      let (Some(document), Some(name)) = (self.document(), self.map_name.clone()) else {
         self.names.clear();
         self.palette.clear();
         self.compiled = None;
         self.error = None;
         return;
      };

      let data = document.data();
      self.names = map_dictionary::names(&data, &|tileset| self.world.metatile_names(tileset));
      self.read_palette(&data);

      match self.world.compiled_map(&name) {
         Ok(compiled) => (self.compiled, self.error) = (Some(compiled), None),
         Err(problem) => (self.compiled, self.error) = (None, Some(problem.to_string())),
      }

      // A layer that is gone, or none chosen yet: the back tile layer.
      if self.layer().is_none() && (self.current_bg.is_some() || !self.layer_chosen) {
         let back = map_layers::draw_order(&data).first().copied();
         self.layer_chosen = back.is_some();
         self.current_bg = back.map(|i| map_layers::bg(&map_layers::of(&data)[i]));
      }
   }

   fn read_palette(&mut self, data: &Json) {
      let world = &self.world;
      let uses = world.tilesets_of(data);
      let section = |tileset: &String| PaletteSection {
         tileset: tileset.clone(),
         names: world
            .metatile_names(tileset)
            .iter()
            .map(|m| format!("{tileset}/{m}"))
            .collect(),
      };
      self.palette = uses.iter().map(section).collect();

      // Painted metatiles always draw, also from a tileset the map no longer lists.
      let painted = self
         .names
         .iter()
         .map(|name| map_dictionary::tileset_of(name).to_string());
      let mut drawn = map_dictionary::distinct(uses.iter().cloned().chain(painted));
      let known = world.tileset_names();
      drawn.retain(|tileset| known.contains(tileset));
      let keys: Vec<String> = drawn.iter().map(|tileset| world.tileset_key(tileset)).collect();
      let key = format!("{}|{}", world.file().revision(), keys.join("|"));

      if self.atlas_key.as_ref() != Some(&key) {
         let previews: Vec<_> = drawn
            .iter()
            .map(|tileset| world.compiled_preview(tileset, &uses))
            .collect();
         let is_complete = previews.iter().all(Result::is_ok);
         let entries = previews.into_iter().flatten().flat_map(|source| {
            let names = source.dictionary.clone();
            names.into_iter().enumerate().map(move |(id, name)| AtlasEntry {
               name,
               source: source.clone(),
               id,
            })
         });
         self.atlas = MetatileAtlas::new(entries.collect());
         self.atlas_revision += 1;
         self.atlas_key = is_complete.then_some(key);
      }

      // What was picked may be gone.
      let offered: HashSet<&str> = self
         .palette
         .iter()
         .flat_map(|s| &s.names)
         .map(String::as_str)
         .collect();

      if self
         .stamp
         .as_ref()
         .is_none_or(|stamp| stamp.names().any(|name| !offered.contains(name)))
      {
         self.stamp = self
            .palette
            .iter()
            .flat_map(|s| &s.names)
            .next()
            .map(|name| Stamp::single(name));
      }
   }

   // -- tools --------------------------------------------------------------------------------------------------------

   /// Reads everything again after another area's tool changed the map or a file of its own.
   pub fn read_changes(&mut self) {
      self.edited_last = None;
      self.refresh();
   }

   /// The stamp the current tool puts down on the current layer.
   pub fn active_stamp(&self) -> Option<&Stamp> {
      self
         .stamp
         .as_ref()
         .filter(|_| self.tool.paints_stamp() && self.layer().is_some())
   }

   /// The cells a stroke covers: with Paint, each cell gets the whole stamp.
   pub fn footprint(&self, stroke: &[Cell]) -> Vec<Cell> {
      match self
         .active_stamp()
         .filter(|stamp| self.tool == MapTool::Paint && !stamp.is_single())
      {
         Some(stamp) => stamped_cells(stamp, stroke),
         None => stroke.to_vec(),
      }
   }

   /// Applies the current tool to cells, as one undo step.
   pub fn apply(&mut self, cells: &[Cell]) {
      let (Some(target), Some(&first)) = (self.document(), cells.first()) else {
         return;
      };

      match (self.tool, self.layer()) {
         (MapTool::Pick, _) => self.pick(first),
         (MapTool::Erase, _) => {
            self.run("Erase", &target, |_, map| {
               for &cell in cells {
                  map_cells::erase(map, cell);
               }

               map_cells::trim(map);
               map_dictionary::compact(map)?;
               map_dictionary::compact_behaviors(map)
            });
         }
         (_, None) => self.apply_attribute(&target, cells),
         (MapTool::Clear, Some(layer)) => {
            self.run("Clear", &target, |_, map| {
               for &cell in cells {
                  map_cells::paint(map, layer, cell, None)?;
               }

               map_dictionary::compact(map)
            });
         }
         (_, Some(layer)) => self.paint(&target, layer, cells),
      }
   }

   fn paint(&mut self, target: &DocumentRef, layer: usize, cells: &[Cell]) {
      let Some(stamp) = self.stamp.clone() else {
         self.say("Pick a metatile in the palette first (Tilesets... chooses what it shows)");
         return;
      };

      let tool = self.tool;
      let covered = self.footprint(cells);
      let label = match tool {
         MapTool::Rectangle => "Paint rectangle",
         MapTool::Fill => "Fill",
         _ => "Paint",
      };

      self.run(label, target, |world, map| {
         // Every metatile of the stamp joins the dictionary first; the ones not used leave it again below.
         let mut index = HashMap::new();

         for name in stamp.names() {
            index.insert(
               name,
               map_dictionary::index_of(map, name, &|t| world.metatile_names(t))?,
            );
         }

         // The stamp repeats from the stroke's first cell (a rectangle's top-left).
         let anchor = cells[0];
         let tile = |cell| stamp.at(anchor, cell).map(|name| index[name]);

         if tool == MapTool::Fill {
            map_cells::fill(map, layer, anchor, tile, stamp.is_single())?;
         } else {
            for &cell in &covered {
               if let Some(shown) = tile(cell) {
                  map_cells::paint(map, layer, cell, Some(shown))?;
               }
            }
         }

         map_dictionary::compact(map)
      });
   }

   fn apply_attribute(&mut self, target: &DocumentRef, cells: &[Cell]) {
      if self.tool == MapTool::Clear {
         self.say(
            "Clear removes metatiles; on the attribute layer, paint the value you want (Erase unpaints cells)",
         );
         return;
      }

      let field = self.field;
      let behavior = self
         .field_behavior
         .clone()
         .filter(|_| field == AttributeField::Behavior);

      if field == AttributeField::Behavior && behavior.is_none() {
         self.say("The world has no behaviors");
         return;
      }

      if !cells
         .iter()
         .any(|&cell| map_cells::is_painted(&target.data(), cell))
      {
         self.say(
            "Attributes go on painted cells: paint a metatile there first (unpainted cells show the border and are \
             always blocked)",
         );
         return;
      }

      let number = if field == AttributeField::Encounter {
         i64::from(self.has_encounters)
      } else {
         self.field_value
      };
      let tool = self.tool;
      self.run(&format!("Set {}", field.name()), target, |world, map| {
         let value = match &behavior {
            Some(name) => map_dictionary::behavior_index(map, name, &world.behavior_names())?,
            None => number,
         };

         for &cell in cells {
            if tool == MapTool::Fill {
               map_cells::fill_attribute(map, cell, field, value)?;
            } else {
               map_cells::set_attribute(map, cell, field, value)?;
            }
         }

         map_dictionary::compact_behaviors(map)
      });
   }

   /// Takes a cell's metatile on the current layer, or its attribute, as what is painted next.
   pub fn pick(&mut self, cell: Cell) {
      let Some(document) = self.document() else {
         return;
      };
      let data = document.data();
      let Some(found) = map_cells::get_attribute(&data, cell) else {
         return;
      };

      if let Some(layer) = self.layer() {
         if let Some(name) = self.name_of(map_cells::get_tile(&data, layer, cell)) {
            self.select_stamp(Stamp::single(&name));
         }
      } else if self.field == AttributeField::Behavior {
         let name = map_dictionary::behavior_name(&data, found, &self.world.behavior_names());
         self.select_behavior(Some(&name));
      } else {
         self.select_value(self.field.get(found));
      }
   }

   /// Takes a rectangle of the current layer as a stamp; its empty cells paint nothing.
   pub fn pick_area(&mut self, area: CellArea) {
      let (Some(document), Some(layer), true) = (self.document(), self.layer(), area.w * area.h > 1) else {
         self.pick(Cell::new(area.x, area.y));
         return;
      };

      let data = document.data();
      let name = |x, y| self.name_of(map_cells::get_tile(&data, layer, Cell::new(x, y)));
      let rows: Vec<Vec<Option<String>>> = (area.y..area.y + area.h)
         .map(|y| (area.x..area.x + area.w).map(|x| name(x, y)).collect())
         .collect();

      if rows.iter().flatten().all(Option::is_none) {
         self.say("Nothing on this layer there to pick");
      } else if let Ok(stamp) = Stamp::new(rows) {
         self.select_stamp(stamp);
         self.say(format!(
            "Picked {}x{} metatiles from the map: paint with them",
            area.w, area.h
         ));
      }
   }

   /// A dictionary entry's name.
   pub fn name_of(&self, index: Option<usize>) -> Option<String> {
      self.names.get(index?).cloned()
   }

   // -- text ---------------------------------------------------------------------------------------------------------

   /// What a cell holds, for the line under the map.
   pub fn describe(&self, cell: Cell) -> String {
      let Some(document) = self.document() else {
         return String::new();
      };
      let data = document.data();
      let Cell { x, y } = cell;
      let Some(found) = map_cells::get_attribute(&data, cell) else {
         return format!("{x}, {y}: unpainted (border, blocked)");
      };

      // The front layer comes first, as in the layer list.
      let mut shown = Vec::new();

      for layer in map_layers::draw_order(&data).into_iter().rev() {
         if let Some(tile) = map_cells::get_tile(&data, layer, cell) {
            let name = self.name_of(Some(tile)).unwrap_or_else(|| "?".to_string());
            shown.push(format!(
               "BG{} {name}",
               map_layers::bg(&map_layers::of(&data)[layer])
            ));
         }
      }

      let metatiles = if shown.is_empty() {
         "no metatiles".to_string()
      } else {
         shown.join(", ")
      };
      let behavior = map_dictionary::behavior_name(&data, found, &self.world.behavior_names());
      let (collision, elevation) = (
         AttributeField::Collision.get(found),
         AttributeField::Elevation.get(found),
      );
      let mut text =
         format!("{x}, {y}: {metatiles}  |  {behavior}, collision {collision}, elevation {elevation}");

      if AttributeField::Encounter.get(found) != 0 {
         text += &format!(", encounters (slot {})", AttributeField::Slot.get(found));
      }

      if AttributeField::Env.get(found) != 0 {
         text += &format!(", env {}", AttributeField::Env.get(found));
      }

      text
   }

   /// The map's size and what it uses of the GBA's limits.
   pub fn summary(&self) -> String {
      let (Some(document), Some(name)) = (self.document(), &self.map_name) else {
         return "No map. Use New map...".to_string();
      };
      let data = document.data();
      let used = if map_dictionary::uses_all(&data) {
         "every metatile of its tilesets"
      } else {
         "metatiles used"
      };
      let mut text = format!(
         "{name}: {} chunks, {} tile layers, {} {used} (of {MAX_METATILES})",
         map_cells::chunks(&data).len(),
         map_layers::count(&data),
         self.names.len()
      );

      if let Some(compiled) = &self.compiled {
         text += &format!(
            ", {}/{MAX_TILES} tiles, {}/{MAX_PALETTES} palettes, {}/{MAX_ANIMATIONS} animations",
            compiled.tiles.len(),
            compiled.palettes.len(),
            compiled.animations.len()
         );
      }

      text
   }

   /// The text drawn on a painted cell for the attribute shown.
   pub fn attribute_text(&self, map: &Json, cell: i64) -> Option<String> {
      let value = self.field.get(cell);

      match self.field {
         AttributeField::Elevation => Some(format!("{value:X}")),
         AttributeField::Slot if AttributeField::Encounter.get(cell) != 0 => Some(value.to_string()),
         AttributeField::Env if value != 0 => Some(value.to_string()),
         AttributeField::Behavior if value != 0 => {
            let name = map_dictionary::behavior_name(map, cell, &self.world.behavior_names());
            Some(name.chars().take(SHORT_NAME_LENGTH).collect())
         }
         _ => None,
      }
   }

   // -- helpers ------------------------------------------------------------------------------------------------------

   /// Changes the map as one undo step. Tells whether it went through.
   fn edit_map(&mut self, label: &str, change: impl FnOnce(&World, &mut Json) -> Outcome<()>) -> bool {
      match self.document() {
         Some(target) => self.run(label, &target, change),
         None => {
            self.say(format!("{label}: no map is chosen"));
            false
         }
      }
   }

   /// Runs an edit as one undo step and tells whether it went through; a refused one leaves everything as it was and
   /// says why.
   fn run(
      &mut self,
      label: &str,
      target: &DocumentRef,
      change: impl FnOnce(&World, &mut Json) -> Outcome<()>,
   ) -> bool {
      self.status = None;
      let revision = target.revision();
      let result: Result<(), StudioError> = target.edit(label, |data| change(&self.world, data));
      let went_through = result.is_ok();

      match result {
         Ok(()) => {
            self.edited_last = Rc::ptr_eq(target, self.world.file()).then(|| target.clone());

            if target.revision() == revision {
               self.say(format!("{label}: nothing to change"));
            }
         }
         Err(refused) => self.warn(label, refused.message()),
      }

      self.refresh();
      went_through
   }
}

/// The cells that stamps with their corners on some cells cover, each once.
fn stamped_cells(stamp: &Stamp, corners: &[Cell]) -> Vec<Cell> {
   let mut seen = HashSet::new();
   corners
      .iter()
      .flat_map(|&cell| stamp.cells_at(cell))
      .filter(|&cell| seen.insert(cell))
      .collect()
}

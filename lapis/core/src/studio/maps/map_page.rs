//! The map editor: the maps on the left, the map and its tools in the middle, the layers and the palette on the
//! right.

use std::cell::RefCell;
use std::rc::Rc;

use super::SessionRef;
use super::border_view::BorderView;
use super::extensions::{ExtensionHost, MapContext, MapExtensions, OPTION_PREFIX, TOOL_PREFIX};
use super::map_list::{MAPS, MapList, TILESET_PREFIX, tileset_boxes};
use super::map_view::{MapView, ZOOM_LEVELS, context_of};
use super::palette_view::PaletteView;
use crate::documents::DocumentRef;
use crate::editing::{MapSession, MapTool};
use crate::error::Outcome;
use crate::json::Json;
use crate::studio::GameRef;
use crate::studio::canvas::Canvas;
use crate::studio::form::{Element, Input, Kind, MenuItem, Row};
use crate::studio::page::{Answer, Ask, Page};
use crate::worlds::diagnostics::VALIDATORS;
use crate::worlds::format::{
   AttributeField, DEFAULT_BACKDROP, MAX_BORDER_SIZE, MAX_LAYERS, MAX_PRIORITY, PURPOSES,
};
use crate::worlds::map_border::MapBorder;
use crate::worlds::{Validator, World, map_cells, map_dictionary, map_layers};

const SIDE_WIDTH: i32 = 320;

/// Key of the attribute layer's row.
const ATTRIBUTES: &str = "attributes";

/// The tools with what their buttons say.
const TOOLS: [(MapTool, &str, &str); 6] = [
   (
      MapTool::Paint,
      "Paint",
      "Paint the chosen metatile on the current layer, or the chosen attribute on the attribute layer (drag for a line \
       of cells)",
   ),
   (
      MapTool::Rectangle,
      "Rectangle",
      "Drag a rectangle (metatile or attribute, like Paint)",
   ),
   (
      MapTool::Fill,
      "Fill",
      "Flood-fill the area that shows the same thing on the current layer",
   ),
   (
      MapTool::Clear,
      "Clear",
      "Remove the current layer's metatile (the cell stays painted on the other layers)",
   ),
   (
      MapTool::Erase,
      "Erase",
      "Unpaint cells on every layer: the border shows there and they are always blocked",
   ),
   (
      MapTool::Pick,
      "Pick",
      "Take the metatile of the current layer, or the attribute, of a cell (right click does this too)",
   ),
];

/// About the border's pattern.
const BORDER_TIP: &str = "The border has one pattern per tile layer. This shows every shown layer and paints the layer \
                          selected in Layers above (pick another layer there to paint its pattern); it has no \
                          attributes and is always blocked.";

/// The map editor's page.
pub struct MapPage {
   game: GameRef,
   session: SessionRef,
   maps: MapList,
   /// The other areas' tools and overlays.
   host: Rc<ExtensionHost>,
   map: MapView,
   border: BorderView,
   palette: PaletteView,
   ask: Option<Ask>,
   /// The session's revision the canvases were read for.
   seen: u64,
   revision: u64,
}

impl MapPage {
   /// The page for a world of a game.
   pub fn new(game: &GameRef, world: Rc<World>) -> Self {
      Self::with_extensions(game, world, MapExtensions::of(game), VALIDATORS)
   }

   /// The page with some areas' tools, overlays and validators.
   pub fn with_extensions(
      game: &GameRef,
      world: Rc<World>,
      extensions: MapExtensions,
      validators: &[Validator],
   ) -> Self {
      let host = Rc::new(ExtensionHost::new(extensions, validators));
      let session = Rc::new(RefCell::new(MapSession::new(world)));
      let mut page = Self {
         game: game.clone(),
         map: MapView::new(session.clone(), host.clone()),
         host,
         border: BorderView::new(session.clone()),
         palette: PaletteView::new(session.clone()),
         maps: MapList::new(session.clone()),
         session,
         ask: None,
         seen: 0,
         revision: 0,
      };
      page.maps.follow_map();
      page
   }

   /// Reads the session again if it changed.
   fn sync(&mut self) {
      let now = self.session.borrow().revision();

      if now != self.seen {
         self.seen = now;
         self.game.choose_map(self.session.borrow().map_name());
         self.map.refresh();
         self.border.refresh();
         self.palette.refresh();
      }
   }

   fn document(&self) -> Option<DocumentRef> {
      self.session.borrow().document()
   }

   // -- the middle ---------------------------------------------------------------------------------------------------

   fn cell_line(&self) -> Element {
      let session = self.session.borrow();
      let describe = |cell| {
         let mut text = session.describe(cell);
         let document = session.document();
         let attributes = document.and_then(|document| map_cells::get_attribute(&document.data(), cell));

         if let (Some(attributes), Some(map)) = (attributes, context_of(&session)) {
            text += &self.host.hover_text(&map, cell, attributes);
         }

         text
      };
      let text = self.map.hover().map(describe).unwrap_or_default();
      Element::new(Kind::Text, "cell", text)
   }

   fn context(&self) -> Option<MapContext> {
      context_of(&self.session.borrow())
   }

   /// Why the chosen overlay draws nothing.
   fn overlay_problem(&self) -> Option<String> {
      let (overlay, map) = (self.host.overlay()?, self.context()?);
      let problem = overlay.prepare(&map).err()?;
      Some(format!("overlay {}: {problem}", overlay.title()))
   }

   fn middle(&self) -> Element {
      let session = self.session.borrow();
      let tool = |&(tool, label, tip): &(MapTool, &str, &str)| {
         let toggle = Element::new(Kind::Toggle, format!("tool:{}", tool.name()), label);
         toggle
            .with_tip(tip)
            .with_value(session.tool() == tool && self.host.tool().is_none())
      };
      let zooms = ZOOM_LEVELS.map(|level| (level.to_string(), format!("{level}%")));
      let view = vec![
         Element::check("grid", "Grid", self.map.is_grid_shown()),
         Element::check("fade", "Fade layers in front", session.front_faded())
            .with_tip("Draw the layers in front of the one being painted see-through"),
         self.host.overlay_choice(),
      ];
      let below = vec![
         self.cell_line().growing(),
         Element::choice("zoom", "Zoom", self.map.zoom_percent().to_string(), zooms)
            .with_tip("How large the map is drawn: 100% is one screen pixel per map pixel"),
      ];
      let tools = TOOLS.iter().map(tool).chain(self.host.buttons());
      let map = self.context();
      let mut parts = vec![Element::group(Kind::Row, "tools", tools.collect())];
      parts.extend(map.as_ref().and_then(|map| self.host.options(map)));
      parts.extend([
         Element::group(Kind::Row, "view", view),
         Element::new(Kind::Canvas, "map", "Map").growing(),
         Element::group(Kind::Row, "below_map", below),
      ]);
      Element::group(Kind::Column, "map_pane", parts).growing()
   }

   /// Why the map does not compile, and what the areas found on it.
   fn problems(&self) -> Option<Element> {
      let session = self.session.borrow();
      let map = self.context();
      let error = session.error().map(|error| format!("Not compiling: {error}"));
      let findings = map
         .map(|map| self.host.findings(&map))
         .filter(|text| !text.is_empty());
      let is_wrong = error.is_some() || findings.as_ref().is_some_and(|text| text.contains("Error:"));
      let lines: Vec<String> = error
         .into_iter()
         .chain(self.overlay_problem())
         .chain(findings)
         .collect();

      let kind = if is_wrong { Kind::Problem } else { Kind::Note };
      (!lines.is_empty()).then(|| Element::new(kind, "problem", lines.join("\n")))
   }

   // -- the side pane ------------------------------------------------------------------------------------------------

   fn layer_rows(&self, map: &Json) -> Vec<Row> {
      let session = self.session.borrow();
      let row = |key: String, text: String, shown| Row {
         key,
         cells: vec![text],
         checked: Some(shown),
         ..Row::default()
      };
      let attributes = row(
         ATTRIBUTES.to_string(),
         "Attributes (collision, behavior, ...)".to_string(),
         session.attributes_shown(),
      );
      let layers = map_layers::draw_order(map).into_iter().rev().map(|index| {
         row(
            index.to_string(),
            map_layers::label(&map_layers::of(map)[index]),
            session.is_shown(index),
         )
      });
      [attributes].into_iter().chain(layers).collect()
   }

   /// The current layer's settings, or the attribute being painted.
   fn layer_settings(&self, map: &Json) -> Vec<Element> {
      let session = self.session.borrow();

      if let Some(index) = session.layer() {
         let layer = &map_layers::of(map)[index];
         let backgrounds = (0..MAX_LAYERS).map(|bg| (bg.to_string(), format!("BG{bg}")));
         let priority = map_layers::priority(layer);
         return vec![
            Element::choice(
               "layer_bg",
               "Background",
               map_layers::bg(layer).to_string(),
               backgrounds,
            )
            .with_tip("The GBA background this layer is drawn on (BG0 is shared with text windows)"),
            Element::number("layer_priority", "Priority", priority, 0, MAX_PRIORITY)
               .with_tip("Draw priority: 0 is in front; on a tie the lower BG is in front"),
            Element::choice(
               "layer_purpose",
               "Purpose",
               map_layers::purpose(layer),
               PURPOSES.map(|p| (p, p)),
            ),
         ];
      }

      let field = session.field();
      let label_of = |field| match field {
         AttributeField::Collision => "Collision",
         AttributeField::Elevation => "Elevation",
         AttributeField::Behavior => "Behavior",
         AttributeField::Encounter => "Encounter",
         AttributeField::Slot => "Encounter slot",
         AttributeField::Env => "Environment tag",
      };
      let fields = AttributeField::ALL.map(|field| (field.name(), label_of(field)));
      let (is_behavior, is_encounter) = (
         field == AttributeField::Behavior,
         field == AttributeField::Encounter,
      );
      let is_number = !is_behavior && !is_encounter;
      // What the value box holds fits the last attribute it was for.
      let highest = if is_number {
         field.highest()
      } else {
         session.field_value().max(1)
      };
      let names = session.world().behavior_names();
      let behavior = session.field_behavior().unwrap_or_default();
      vec![
         Element::choice("field", "Attribute", field.name(), fields),
         Element::number("field_value", "Value", session.field_value(), 0, highest).when(is_number),
         Element::choice(
            "field_behavior",
            "Behavior",
            behavior,
            names.iter().map(|name| (name, name)),
         )
         .when(is_behavior),
         Element::choice(
            "field_encounter",
            "Encounter",
            i64::from(session.has_encounters()).to_string(),
            [("1", "Encounters"), ("0", "No encounters")],
         )
         .when(is_encounter),
      ]
   }

   /// The border's pattern and size, and what the whole map has.
   fn border_settings(&self, map: &Json) -> Vec<Element> {
      let border = MapBorder::of(map);
      let backdrop = map.text("backdrop").unwrap_or(DEFAULT_BACKDROP);
      let size = vec![
         Element::number("border_w", "", i64::from(border.w), 1, MAX_BORDER_SIZE).with_tip("Width"),
         Element::text("border_by", "x"),
         Element::number("border_h", "", i64::from(border.h), 1, MAX_BORDER_SIZE).with_tip("Height"),
      ];
      vec![
         Element::new(
            Kind::Text,
            "border_text",
            "Border (fills the space outside the map; painted on the current layer)",
         )
         .with_tip(BORDER_TIP),
         Element::new(Kind::Canvas, "border", "Border").with_tip(BORDER_TIP),
         Element::new(Kind::Text, "border_size_text", "Pattern size (metatiles)"),
         Element::group(Kind::Row, "border_size", size),
         Element::new(Kind::Color, "backdrop", "Backdrop color")
            .with_tip("The color behind every layer")
            .with_value(backdrop),
         Element::button(
            "trim",
            "Remove empty chunks",
            "Remove the chunks without a painted cell",
         ),
      ]
   }

   /// The tilesets the map draws from, and every metatile of them.
   fn palette_pane(&self, map: &Json) -> Element {
      let session = self.session.borrow();
      let uses: Vec<&str> = session
         .palette()
         .iter()
         .map(|section| section.tileset.as_str())
         .collect();
      let uses = if uses.is_empty() {
         "none yet".to_string()
      } else {
         uses.join(", ")
      };
      let tilesets = vec![
         Element::text("tilesets_used", format!("Tilesets: {uses}")).growing(),
         Element::button(
            "tilesets",
            "Tilesets...",
            "Choose the tilesets this map draws from; the palette shows all their metatiles",
         ),
      ];
      let mut parts = vec![
         Element::group(Kind::Row, "tilesets_row", tilesets),
         Element::check("uses_all", "Dictionary: every metatile of the tilesets", map_dictionary::uses_all(map))
            .with_tip(
               "On: the map's cells index all metatiles of its tilesets in order (\"metatiles\": \"all\", as imported \
                maps are; up to the engine's limit). Off: the dictionary lists the metatiles painted. Switching \
                renumbers the cells; they show the same.",
            ),
         Element::new(Kind::Canvas, "palette", "Metatiles")
            .growing()
            .with_tip("Click a metatile, or drag (or shift-click) to pick several and paint them together"),
         self.stamp_name(),
      ];
      parts.extend(self.problems());
      Element::group(Kind::Column, "palette_pane", parts).growing()
   }

   fn stamp_name(&self) -> Element {
      let session = self.session.borrow();
      let text = match (self.palette.hover(), session.stamp()) {
         (Some(name), _) => name.to_string(),
         (None, Some(stamp)) if stamp.is_single() => stamp.names().next().unwrap_or_default().to_string(),
         (None, Some(stamp)) => format!("{} x {} metatiles", stamp.w(), stamp.h()),
         (None, None) => String::new(),
      };
      Element::new(Kind::Text, "stamp", text)
   }

   fn side(&self) -> Element {
      let document = self.document();
      let blank = Json::object([]);
      let data = document.as_ref().map(|document| document.data());
      let map = data.as_deref().unwrap_or(&blank);
      let session = self.session.borrow();
      let current = session
         .layer()
         .map_or(ATTRIBUTES.to_string(), |index| index.to_string());
      let buttons = vec![
         Element::button("add_layer", "Add layer", "Add a tile layer on a free BG"),
         Element::button(
            "remove_layer",
            "Remove layer",
            "Remove the current tile layer and everything painted on it",
         ),
      ];
      // Without a map there is nothing to paint on.
      let layer_rows = if data.is_some() {
         self.layer_rows(map)
      } else {
         Vec::new()
      };
      let mut settings = vec![
         Element::new(Kind::Heading, "layers_heading", "Layers (front to back)"),
         Element::rows("layers", current, layer_rows).with_tip(
            "The layer being painted. Unticking a tile layer hides it; unticking Attributes hides the attribute overlay",
         ),
         Element::group(Kind::Row, "layer_buttons", buttons),
      ];
      settings.extend(self.layer_settings(map));
      settings.extend(self.border_settings(map));
      Element::group(
         Kind::Column,
         "side",
         vec![
            Element::group(Kind::Scroll, "settings", settings).growing(),
            self.palette_pane(map),
         ],
      )
      .wide(SIDE_WIDTH)
   }

   /// Changes one setting of the current layer, or two, keeping the others.
   fn set_layer(&mut self, bg: Option<i64>, priority: Option<i64>, purpose: Option<&str>) {
      let mut session = self.session.borrow_mut();
      let Some(layer) = session
         .layer()
         .and_then(|index| session.layers().into_iter().nth(index))
      else {
         return;
      };
      let bg = bg.unwrap_or(map_layers::bg(&layer));
      let priority = priority.unwrap_or(map_layers::priority(&layer));
      session.set_layer(bg, priority, purpose.unwrap_or(map_layers::purpose(&layer)));
   }

   fn resize_border(&mut self, w: Option<i64>, h: Option<i64>) {
      if let Some(document) = self.document() {
         let border = MapBorder::of(&document.data());
         let (w, h) = (w.unwrap_or(i64::from(border.w)), h.unwrap_or(i64::from(border.h)));
         self.session.borrow_mut().resize_border(w, h);
      }
   }

   fn explain(&self, action: &str) {
      self
         .session
         .borrow_mut()
         .say(format!("{action}: no map is chosen"));
   }

   fn ask_for_layer(&mut self) {
      let Some(document) = self.document() else {
         self.explain("Add layer");
         return;
      };
      let label = |bg: &i64| match bg {
         0 => "BG0 (shared with text windows)".to_string(),
         _ => format!("BG{bg}"),
      };
      let free = map_layers::free_bgs(&document.data());
      let options: Vec<_> = free.iter().rev().map(|bg| (bg.to_string(), label(bg))).collect();

      let Some(first) = free.last() else {
         self
            .session
            .borrow_mut()
            .say("The map already uses all four backgrounds");
         return;
      };
      let choice = Element::choice("bg", "Background for the new layer:", first.to_string(), options);
      self.ask = Some(Ask::form("add_layer", "Add layer", "OK", vec![choice]));
   }

   fn remove_layer(&mut self) {
      if self.document().is_none() {
         self.explain("Remove layer");
         return;
      }

      let layer = self.session.borrow().layer();
      let (Some(document), Some(index)) = (self.document(), layer) else {
         self.session.borrow_mut().remove_layer();
         return;
      };
      let map = document.data();

      if map_layers::is_used(&map, index) {
         let name = map_layers::label(&map_layers::of(&map)[index]);
         let text = format!("Remove {name} and the metatiles painted on it? (Undo brings it back.)");
         let question = vec![Element::new(Kind::Text, "text", text)];
         self.ask = Some(Ask::form("remove_layer", "Remove layer", "Remove", question));
      } else {
         drop(map);
         self.session.borrow_mut().remove_layer();
      }
   }

   fn ask_for_tilesets(&mut self) {
      let session = self.session.borrow();
      let Some(document) = session.document() else {
         drop(session);
         self.explain("Tilesets");
         return;
      };
      let offered = session.world().tileset_names();
      let text = format!("Tilesets {} draws from:", session.map_name().unwrap_or_default());
      let boxes = tileset_boxes(&offered, &session.world().tilesets_of(&document.data()));
      drop(session);

      if offered.is_empty() {
         let mut session = self.session.borrow_mut();
         session.say("The world has no tilesets yet (Tileset tab: New tileset...)");
         return;
      }

      let elements = vec![Element::new(Kind::Text, "text", text), boxes];
      self.ask = Some(Ask::form("tilesets", "Map tilesets", "OK", elements));
   }

   /// A tool's button, or a setting of the chosen one.
   fn tool_input(&mut self, id: &str, input: &Input) {
      if let Some(option) = id.strip_prefix(OPTION_PREFIX) {
         if let Some(map) = self.context() {
            self.host.option_changed(&map, option, input);
            self.map.finish(&map);
         }
      } else if !self.host.choose_tool(id)
         && let Some(tool) = id.strip_prefix(TOOL_PREFIX).and_then(MapTool::named)
      {
         self.session.borrow_mut().select_tool(tool);
      }

      self.border.set_other_tool(self.host.tool().is_some());
   }

   fn layers_input(&mut self, input: Input) {
      let mut session = self.session.borrow_mut();

      match input {
         Input::Value(key) => session.select_layer(key.parse().ok()),
         Input::CheckRow(key, shown) => match key.parse() {
            Ok(index) => session.show_layer(index, shown),
            Err(_) => session.show_attributes(shown),
         },
         _ => {}
      }
   }
}

impl Page for MapPage {
   fn id(&self) -> &str {
      "map"
   }

   fn title(&self) -> &str {
      "Map"
   }

   fn shown(&mut self) {
      // Another tab may have chosen a map, or changed one.
      let chosen = self.game.chosen_map();

      if let Some(name) = chosen.filter(|name| Some(name.as_str()) != self.session.borrow().map_name()) {
         self.session.borrow_mut().select_map(&name);
         self.maps.follow_map();
      }

      self.session.borrow_mut().refresh();
      self.sync();
   }

   fn revision(&self) -> u64 {
      self.revision + self.session.borrow().revision()
   }

   fn form(&self) -> Element {
      Element::group(
         Kind::Split,
         "world",
         vec![self.maps.form(), self.middle(), self.side()],
      )
   }

   fn hover_elements(&self) -> Vec<Element> {
      vec![self.cell_line(), self.stamp_name()]
   }

   fn input(&mut self, id: &str, input: Input) {
      self.revision += 1;

      match id {
         "filter" | MAPS | "new_map" | "new_group" => self.maps.input(id, input),
         "grid" => self.map.show_grid(input.flag()),
         "fade" => self.session.borrow_mut().fade_front(input.flag()),
         "zoom" => input
            .number()
            .into_iter()
            .for_each(|percent| self.map.set_zoom(percent as i32)),
         "layers" => self.layers_input(input),
         "add_layer" => self.ask_for_layer(),
         "remove_layer" => self.remove_layer(),
         "layer_bg" => self.set_layer(input.number(), None, None),
         "layer_priority" => self.set_layer(None, input.number(), None),
         "layer_purpose" => self.set_layer(None, None, input.text()),
         "field" => {
            if let Some(field) = input.text().and_then(AttributeField::named) {
               self.session.borrow_mut().select_field(field);
            }
         }
         "field_value" | "field_encounter" => {
            if let Some(value) = input.number() {
               self.session.borrow_mut().select_value(value);
            }
         }
         "field_behavior" => self.session.borrow_mut().select_behavior(input.text()),
         "border_w" => self.resize_border(input.number(), None),
         "border_h" => self.resize_border(None, input.number()),
         "backdrop" => {
            if let Some(color) = input.text() {
               self.session.borrow_mut().set_backdrop(color);
            }
         }
         "trim" => self.session.borrow_mut().trim(),
         "uses_all" => self.session.borrow_mut().set_uses_all(input.flag()),
         "tilesets" => self.ask_for_tilesets(),
         "overlay" => {
            self.host.choose_overlay(input.text().unwrap_or_default());
            self.map.refresh();
         }
         _ => self.tool_input(id, &input),
      }

      self.sync();
   }

   fn row_menu(&self, id: &str, row: Option<&str>) -> Vec<MenuItem> {
      match id {
         MAPS => self.maps.menu(row),
         _ => Vec::new(),
      }
   }

   fn menu_chosen(&mut self, id: &str, row: Option<&str>, item: &str) {
      self.revision += 1;

      if id == MAPS {
         self.maps.menu_chosen(row, item);
      }

      self.sync();
   }

   fn canvas(&mut self, id: &str) -> Option<&mut dyn Canvas> {
      // A stroke on one canvas changes the others.
      self.sync();

      match id {
         "map" => Some(&mut self.map),
         "border" => Some(&mut self.border),
         "palette" => Some(&mut self.palette),
         _ => None,
      }
   }

   fn take_ask(&mut self) -> Option<Ask> {
      let refused = |session: &SessionRef| {
         let (label, problem) = session.borrow_mut().take_refusal()?;
         Some(Ask::tell(&label, &problem))
      };
      self
         .ask
         .take()
         .or_else(|| self.maps.take_ask())
         .or_else(|| refused(&self.session))
   }

   fn answer(&mut self, id: &str, answer: &Answer) {
      self.revision += 1;

      match id {
         "add_layer" => {
            if let Some(bg) = answer.value("bg").and_then(|bg| bg.parse().ok()) {
               self.session.borrow_mut().add_layer(bg);
            }
         }
         "remove_layer" if matches!(answer, Answer::Accept(_)) => self.session.borrow_mut().remove_layer(),
         "tilesets" => {
            if let Some(chosen) = answer.ticked(TILESET_PREFIX) {
               self.session.borrow_mut().set_tilesets(&chosen);
            }
         }
         _ => self.maps.answer(id, answer),
      }

      self.sync();
   }

   fn take_status(&mut self) -> Option<String> {
      self.session.borrow_mut().take_status()
   }

   fn is_dirty(&self) -> bool {
      self.session.borrow().world().is_dirty()
   }

   fn undo_label(&self) -> Option<String> {
      self.session.borrow().undo_target()?.undo_label()
   }

   fn redo_label(&self) -> Option<String> {
      self.session.borrow().undo_target()?.redo_label()
   }

   fn undo(&mut self) {
      self.session.borrow_mut().undo();
      self.maps.follow_map();
      self.sync();
   }

   fn redo(&mut self) {
      self.session.borrow_mut().redo();
      self.maps.follow_map();
      self.sync();
   }

   fn save(&mut self) -> Outcome<()> {
      self.session.borrow_mut().save()
   }
}

//! The form of the screen graphics panel.

use super::*;

impl ScreenGraphicsPanel {
   pub(super) fn list_pane(&self) -> Element {
      Element::group(
         Kind::Column,
         "list_pane",
         vec![
            Element::heading("graphics_heading", "Tiles, tilemaps and palettes"),
            asset_list("graphics", self.key.as_deref(), &self.keys(), &self.desk.session),
            buttons(
               "new_buttons",
               [
                  (
                     "new.tiles",
                     "New tiles...",
                     "An empty canvas of index 0 to draw shapes on",
                  ),
                  ("new.tilemap", "New tilemap...", "32 x 32 cells of tile 0"),
               ],
            ),
            buttons(
               "more_buttons",
               [
                  ("new.palette", "New palette...", "A bank of gray ramp colours"),
                  (
                     "import",
                     "Import PNG...",
                     "An indexed PNG becomes tiles (a file beside the manifest), a tilemap and a palette",
                  ),
               ],
            ),
            buttons(
               "asset_buttons",
               [("rename", "Rename...", ""), ("delete", "Delete", "")],
            ),
         ],
      )
   }

   pub(super) fn tiles_form(&self, asset: &Json) -> Vec<Element> {
      let file = asset.get("data").and_then(Json::as_text);
      let is_drawn = !asset.has("data");
      let source = match file {
         Some(file) => format!("data file {file}"),
         None => "shapes drawn on a canvas".to_string(),
      };
      let number = |name: &str, usual: i64| asset.integer(name).unwrap_or(usual);
      let bits = |depth: BitsPerPixel| depth.bits().to_string();
      let depths = [
         (bits(BitsPerPixel::Four), "4bpp (16 colours, a bank)"),
         (bits(BitsPerPixel::Eight), "8bpp (256 colours)"),
      ];
      let block = asset.list("block");
      let side = |at: usize| {
         let side = block.and_then(|block| block.get(at)).and_then(Json::as_integer);
         side.unwrap_or(1)
      };
      let tile = TILE_SIZE as i64;
      let row = |id: &str, elements: Vec<Element>| Element::group(Kind::Row, id, elements);
      let shapes_tip = "The asset compiler's shapes (rect, frame, circle, ring, ellipse, gradients, stripes, checker, \
                        dots ...) drawn in order with palette indices";
      let note = (!is_drawn).then_some("a data file's tiles have no shapes");
      vec![
         Element::text("source", format!("Source: {source}")),
         Element::choice(
            "bpp",
            "Colours",
            number("bpp", BitsPerPixel::Four.bits() as i64).to_string(),
            depths,
         ),
         Element::number("columns", "Sheet columns", number("columns", 0), 0, MAX_COLUMNS)
            .lowest_as("(not recorded)"),
         row(
            "canvas_row",
            vec![
               Element::number("width", "Canvas", number("width", tile), tile, MAX_CANVAS)
                  .in_steps(tile)
                  .when(is_drawn),
               Element::number("height", "x", number("height", tile), tile, MAX_CANVAS)
                  .in_steps(tile)
                  .when(is_drawn),
               Element::text("canvas_note", "pixels"),
            ],
         ),
         Element::number("fill", "Fill index", number("fill", 0), 0, MAX_INDEX).when(is_drawn),
         row(
            "block_row",
            vec![
               Element::check("use_block", "cut by blocks (sprite frames)", block.is_some()).when(is_drawn),
               Element::number("block_w", "", side(0), 1, MAX_CANVAS / tile).when(is_drawn),
               Element::number("block_h", "x", side(1), 1, MAX_CANVAS / tile).when(is_drawn),
               Element::text("block_note", "tiles"),
            ],
         ),
         self.shapes.form("shapes", "Shapes", shapes_tip, note),
         Element::button(
            "export",
            "Export PNG...",
            "The sheet as an indexed PNG in the preview's palette (import it back after painting)",
         ),
      ]
   }

   pub(super) fn map_form(&self, asset: &Json) -> Vec<Element> {
      let is_file = asset.has("data");
      let source = match asset.text("data") {
         Some(file) => format!("data file {file}"),
         None => "cells in the manifest".to_string(),
      };
      let map = self
         .compiled
         .as_ref()
         .and_then(|compiled| compiled.tilemaps.first());
      let count = match asset.list("cells") {
         Some(cells) if !is_file => cells.len(),
         _ => map.map_or(0, |map| map.cells.len()),
      };
      let columns = map_columns(asset);
      let rows = (count as i64 + columns - 1) / columns.max(1);
      let brush = self.brush;
      let entry = self.entry();
      let row = |id: &str, elements: Vec<Element>| Element::group(Kind::Row, id, elements);
      vec![
         row(
            "source_row",
            vec![
               Element::text("source", format!("Source: {source}")).growing(),
               Element::button(
                  "to_cells",
                  "Turn into cells",
                  "Copy the file's entries into the manifest, so they can be painted (the file stays)",
               )
               .when(is_file && map.is_some()),
            ],
         ),
         Element::number("map_columns", "Columns", columns, 1, MAX_COLUMNS),
         Element::number("rows", "Rows", rows.max(1), 1, MAX_ROWS).when(!is_file),
         Element::check(
            "affine",
            "affine (one tile byte a cell, 8bpp tiles)",
            self.is_affine(),
         ),
         row(
            "paint_row",
            vec![
               Element::number("paint.tile", "Paint: tile", brush.tile, 0, MAX_TILE),
               Element::number("paint.bank", "bank", brush.bank, 0, MAX_BANK),
               Element::check("paint.h_flip", "h-flip", brush.is_flipped_h),
               Element::check("paint.v_flip", "v-flip", brush.is_flipped_v),
            ],
         ),
         row(
            "size_row",
            vec![
               Element::number("paint.w", "Rectangle", brush.w, 1, 2 * ROW_CELLS),
               Element::number("paint.h", "x", brush.h, 1, 2 * ROW_CELLS),
               Element::number("paint.step", "cells, tile step", brush.step, 0, MAX_TILE)
                  .with_tip("0: the same tile everywhere; 1: a run of tiles, cell by cell, row by row"),
            ],
         ),
         Element::text(
            "entry",
            format!(
               "Entry: {} (0x{entry:04X})",
               graphics::entry_text(entry, self.is_affine())
            ),
         ),
         Element::note(
            "paint_note",
            "Click a cell of the preview to paint the entry there; click the tiles strip to pick a tile.",
         ),
      ]
   }

   pub(super) fn palette_form(&self) -> Vec<Element> {
      let colors = self.colors();
      let banks = colors.len().div_ceil(BANK_SIZE).max(1);
      let color = colors.get(self.color).map(|color| graphics::hex_of(*color));
      let label = match &color {
         Some(color) => format!("entry {}: {color}", self.color),
         None => format!("entry {}: not given", self.color),
      };
      let text = color.unwrap_or_default();
      vec![
         Element::number(
            "banks",
            "Banks",
            banks as i64,
            1,
            (MAX_SCREEN_COLORS / BANK_SIZE) as i64,
         ),
         picture("swatches"),
         Element::text("color_label", label),
         Element::group(
            Kind::Row,
            "color_row",
            vec![
               Element::line("color_text", "Colour", &text)
                  .with_hint("#rrggbb")
                  .with_tip("#rrggbb, or a BGR555 number")
                  .growing(),
               Element::new(Kind::Color, "color", "")
                  .with_value(if text.is_empty() { "#000000" } else { &text })
                  .with_tip("Choose the colour (5 bits a channel are kept)"),
            ],
         ),
         Element::note(
            "palette_note",
            "Entry 0 of a bank is transparent for tiles and sprites; a BG bank 0's entry 0 is the backdrop.",
         ),
      ]
   }

   pub(super) fn asset_pane(&self) -> Element {
      let mut elements = match (&self.asset, self.kind) {
         (Some(asset), Some(GraphicKind::Tiles)) => self.tiles_form(asset),
         (Some(asset), Some(GraphicKind::Tilemap)) => self.map_form(asset),
         (Some(_), Some(GraphicKind::Palette)) => self.palette_form(),
         _ => Vec::new(),
      };

      if let Some(problem) = &self.problem {
         elements.push(Element::problem("problem", problem));
      }

      Element::group(Kind::Column, "asset_pane", elements)
   }

   pub(super) fn preview_pane(&self) -> Element {
      let data = self.desk.session.document.data();
      let choice = |id: &str, label: &str, kind: GraphicKind, chosen: &Option<String>, none: &str| {
         let keys = graphics::keys(&data, kind).into_iter();
         let options =
            std::iter::once((String::new(), none.to_string())).chain(keys.map(|key| (key.clone(), key)));
         Element::choice(id, label, chosen.as_deref().unwrap_or_default(), options)
      };
      let is_map = self.kind == Some(GraphicKind::Tilemap);
      let tip = "The tile number the tiles' first tile has (where a layer loads them)";
      let mut elements = vec![
         choice("palette", "Palette", GraphicKind::Palette, &self.palette, GRAY),
         Element::number("bank", "Bank", self.bank, 0, MAX_BANK).when(self.kind == Some(GraphicKind::Tiles)),
         choice("tiles", "Tiles", GraphicKind::Tiles, &self.tiles, NO_TILES).when(is_map),
         Element::number("first_tile", "First tile", self.first_tile, 0, MAX_TILE)
            .with_tip(tip)
            .when(is_map),
         Element::number("zoom", "Zoom", self.zoom, 1, MOST_ZOOM),
         picture("preview"),
      ];

      if is_map && chosen(&self.tiles).is_some() {
         elements.push(picture("strip").with_tip("Click a tile to paint with it"));
      }

      Element::group(Kind::Scroll, "preview_pane", elements)
   }
}

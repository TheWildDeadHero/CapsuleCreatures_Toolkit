//! The edited map on a canvas: what is drawn, and mouse drags as tool strokes. Moving the mouse draws only the cells
//! it touches again. The view never stops the scroll bars.

use std::rc::Rc;

use super::extensions::{CellMark, ExtensionHost, MapContext, StrokeKind};
use super::{SessionRef, picture_of, view_colors as colors};
use crate::compilers::PixelImage;
use crate::drawing::METATILE;
use crate::editing::{MapSession, MapStroke, MapTool};
use crate::json::Json;
use crate::studio::canvas::{Button, Canvas, Draw, Paint, Pointer, Rect, Scroll};
use crate::worlds::format::{AttributeField, CHUNK_MASK, Cell, CellArea};
use crate::worlds::map_border::MapBorder;
use crate::worlds::{map_cells, map_layers};

/// Zoom steps, in percent: 100 is one screen pixel per map pixel.
pub const ZOOM_LEVELS: [i32; 7] = [50, 100, 150, 200, 300, 400, 600];

/// Zoom a map opens at.
const DEFAULT_ZOOM: i32 = 200;

const PERCENT: f64 = 100.0;

/// Unpainted cells shown around the map, on each side.
const MARGIN: i32 = 4;

/// Cells shown of a map without chunks, on each side.
const EMPTY_SIZE: i32 = 16;

/// Smallest cell that still gets the cell grid, in pixels.
const SMALLEST_GRID_CELL: f64 = 16.0;

const FADED_OPACITY: f64 = 0.35;
const STAMP_OPACITY: f64 = 0.6;

/// Pixels a frame reaches past its cells.
const FRAME_MARGIN: f64 = 2.0;

/// Pixels between a cell's edge and its text.
const TEXT_INSET: f64 = 2.0;

/// Pixels the shade behind a text is moved by.
const TEXT_SHADE_OFFSET: f64 = 1.0;

/// The map's canvas.
pub struct MapView {
   session: SessionRef,
   /// The other areas' tools and overlays.
   host: Rc<ExtensionHost>,
   area: CellArea,
   shown_map: Option<String>,
   zoom_percent: i32,
   grid_shown: bool,
   hover: Option<Cell>,
   stroke: Option<MapStroke>,
   /// Whether the drag in progress picks (right button) rather than paints.
   is_picking: bool,
   is_shift_held: bool,
   damage: Option<Rect>,
   scroll: Option<Scroll>,
}

impl MapView {
   /// A view of a session's map.
   pub fn new(session: SessionRef, host: Rc<ExtensionHost>) -> Self {
      let mut view = Self {
         session,
         host,
         area: CellArea::new(0, 0, EMPTY_SIZE, EMPTY_SIZE),
         shown_map: None,
         zoom_percent: DEFAULT_ZOOM,
         grid_shown: true,
         hover: None,
         stroke: None,
         is_picking: false,
         is_shift_held: false,
         damage: None,
         scroll: None,
      };
      view.refresh();
      view
   }

   /// The zoom, in percent.
   pub fn zoom_percent(&self) -> i32 {
      self.zoom_percent
   }

   /// Changes the zoom, keeping the middle of the view in place.
   pub fn set_zoom(&mut self, percent: i32) {
      if percent != self.zoom_percent && ZOOM_LEVELS.contains(&percent) {
         self.scroll = Some(Scroll::Scale(f64::from(percent) / f64::from(self.zoom_percent)));
         self.zoom_percent = percent;
         self.damage_all();
      }
   }

   /// Whether lines are drawn between the cells.
   pub fn is_grid_shown(&self) -> bool {
      self.grid_shown
   }

   /// Shows or hides the lines between the cells.
   pub fn show_grid(&mut self, shown: bool) {
      self.grid_shown = shown;
      self.damage_all();
   }

   /// The cell under the mouse.
   pub fn hover(&self) -> Option<Cell> {
      self.hover
   }

   /// Reads the map's size again after a change.
   pub fn refresh(&mut self) {
      let (bounds, name) = {
         let session = self.session.borrow();
         let bounds = session
            .document()
            .and_then(|document| map_cells::bounds(&document.data()));
         (bounds, session.map_name().map(str::to_string))
      };
      let old = self.area;
      self.area = bounds.map_or(CellArea::new(0, 0, EMPTY_SIZE, EMPTY_SIZE), |b| {
         CellArea::new(
            b.x - MARGIN,
            b.y - MARGIN,
            b.w + MARGIN + MARGIN,
            b.h + MARGIN + MARGIN,
         )
      });

      // A chunk added left of or above the view must not move the map under the mouse.
      if self.shown_map == name && (old.x, old.y) != (self.area.x, self.area.y) {
         let side = self.cell_size();
         self.scroll = Some(Scroll::By(
            f64::from(old.x - self.area.x) * side,
            f64::from(old.y - self.area.y) * side,
         ));
      }

      self.shown_map = name;
      self.damage_all();
   }

   /// Pixels per cell.
   fn cell_size(&self) -> f64 {
      METATILE as f64 * f64::from(self.zoom_percent) / PERCENT
   }

   fn whole(&self) -> Rect {
      self.rect_of(self.area)
   }

   fn rect_of(&self, cells: CellArea) -> Rect {
      let side = self.cell_size();
      Rect::new(
         f64::from(cells.x - self.area.x) * side,
         f64::from(cells.y - self.area.y) * side,
         f64::from(cells.w) * side,
         f64::from(cells.h) * side,
      )
   }

   fn cell_at(&self, x: f64, y: f64) -> Cell {
      let side = self.cell_size();
      Cell::new(
         self.area.x + (x / side).floor() as i32,
         self.area.y + (y / side).floor() as i32,
      )
   }

   fn damage_all(&mut self) {
      self.damage = Some(self.whole());
   }

   fn damage_cells(&mut self, cells: CellArea) {
      let rect = self.rect_of(cells).grown(FRAME_MARGIN);
      self.damage = Some(self.damage.map_or(rect, |known| known.joined(rect)));
   }

   /// The cells a click would touch: Paint puts the whole stamp down.
   fn hover_area(&self, session: &MapSession, cell: Cell) -> CellArea {
      match session
         .active_stamp()
         .filter(|_| session.tool() == MapTool::Paint && self.host.tool().is_none())
      {
         Some(stamp) => CellArea::new(cell.x, cell.y, stamp.w(), stamp.h()),
         None => single(cell),
      }
   }

   // -- mouse --------------------------------------------------------------------------------------------------------

   fn set_hover(&mut self, cell: Option<Cell>) {
      for changed in [self.hover, cell].into_iter().flatten() {
         let area = self.hover_area(&self.session.borrow(), changed);
         self.damage_cells(area);
      }

      self.hover = cell;
   }

   fn press(&mut self, button: Button, cell: Cell) {
      let (tool, has_map) = {
         let session = self.session.borrow();
         (session.tool(), session.document().is_some())
      };

      if !has_map || self.stroke.is_some() {
         return;
      }

      let stroke = self.host.tool().map(|tool| tool.stroke());
      let (is_click, is_rectangle) = match stroke {
         Some(stroke) => (
            stroke == StrokeKind::Click,
            stroke == StrokeKind::Rectangle || self.is_shift_held,
         ),
         None => (
            matches!(tool, MapTool::Fill | MapTool::Pick),
            tool == MapTool::Rectangle,
         ),
      };

      if button == Button::Left && is_click {
         self.apply(&[cell]);
         return;
      }

      self.is_picking = button == Button::Right;
      self.stroke = Some(MapStroke::new(cell, self.is_picking || is_rectangle));
      self.damage_all();
   }

   fn move_to(&mut self, cell: Cell) {
      if self.hover == Some(cell) {
         return;
      }

      self.set_hover(Some(cell));

      if let Some(stroke) = &mut self.stroke {
         stroke.extend(cell);
         self.damage_all();
      }
   }

   fn release(&mut self) {
      if let Some(done) = self.stroke.take() {
         if self.is_picking {
            self.session.borrow_mut().pick_area(done.area());
         } else {
            self.apply(&done.cells());
         }

         self.damage_all();
      }
   }

   /// Uses the chosen tool, the page's own or an area's.
   fn apply(&self, cells: &[Cell]) {
      if self.host.tool().is_none() {
         self.session.borrow_mut().apply(cells);
         return;
      }

      // The area's tool changes the documents itself; the session is free meanwhile.
      let map = context_of(&self.session.borrow());

      if let Some(map) = map {
         self.host.apply(&map, cells);
         self.finish(&map);
      }
   }

   /// Shows what an area's tool changed and said.
   pub fn finish(&self, map: &MapContext) {
      let mut session = self.session.borrow_mut();
      session.read_changes();
      map.take_changed()
         .into_iter()
         .for_each(|other| session.follow(other));
      map.take_status().into_iter().for_each(|text| session.say(text));
   }

   // -- drawing ------------------------------------------------------------------------------------------------------

   fn cells_in(&self, region: Rect) -> CellArea {
      let first = self.cell_at(region.x, region.y);
      let last = self.cell_at(region.right(), region.bottom());
      let (x, y) = (first.x.max(self.area.x), first.y.max(self.area.y));
      let right = (last.x + 1).min(self.area.x + self.area.w);
      let bottom = (last.y + 1).min(self.area.y + self.area.h);
      CellArea::new(x, y, (right - x).max(0), (bottom - y).max(0))
   }

   fn draw_map(&self, session: &MapSession, map: &Json, visible: CellArea, out: &mut Vec<Draw>) {
      let index = map_cells::chunk_index(map);
      let chunks = map_cells::chunks(map);
      let cells: Vec<_> = visible
         .cells()
         .map(|cell| {
            let chunk = index.get(&map_cells::chunk_of(cell)).map(|&at| &chunks[at]);
            (
               cell,
               chunk,
               chunk.and_then(|chunk| map_cells::attribute_in(chunk, cell)),
            )
         })
         .collect();
      let border = MapBorder::of(map);
      let pictures: Vec<Rect> = session
         .names()
         .iter()
         .map(|name| picture_of(session, Some(name)))
         .collect();
      let missing = picture_of(session, None);
      out.push(Draw::fill(
         self.rect_of(visible),
         Paint::of_manifest(map.get("backdrop")),
      ));

      // Back to front; a cell's tiles never reach another cell, so whole layers can follow each other.
      for layer in map_layers::draw_order(map)
         .into_iter()
         .filter(|&layer| session.is_shown(layer))
      {
         let opacity = if session.is_faded(layer) {
            FADED_OPACITY
         } else {
            1.0
         };

         for &(cell, chunk, attributes) in &cells {
            let (tile, opacity) = match (attributes, chunk) {
               (Some(_), Some(chunk)) => (map_cells::tile_in(chunk, layer, cell), opacity),
               _ => (border.patterns[layer][border.position_at(cell)], 1.0),
            };

            if let Some(tile) = tile {
               let source = pictures.get(tile).copied().unwrap_or(missing);
               out.push(Draw::picture(self.rect_of(single(cell)), source, opacity));
            }
         }
      }

      let context = context_of(session);
      let overlay = self.host.overlay().zip(context.as_ref());
      // An overlay that fails draws nothing; the page says why.
      let marks = overlay.map(|(overlay, context)| overlay.prepare(context).ok());

      for &(cell, _, attributes) in &cells {
         match (attributes, &marks) {
            (None, _) => out.push(Draw::fill(self.rect_of(single(cell)), colors::BORDER_SHADE)),
            (Some(value), Some(Some(marks))) => self.draw_mark(cell, marks(cell, value), out),
            (Some(value), None) if session.attributes_shown() => {
               self.draw_attribute(session, map, cell, value, out);
            }
            _ => {}
         }
      }

      self.draw_lines(visible, out);
      self.draw_mouse(session, out);
   }

   fn draw_attribute(&self, session: &MapSession, map: &Json, cell: Cell, stored: i64, out: &mut Vec<Draw>) {
      let at = self.rect_of(single(cell));
      let value = session.field().get(stored);
      let encounters = AttributeField::Encounter.get(stored) != 0;
      let tint = match session.field() {
         AttributeField::Collision if value != 0 => Some(colors::BLOCKED),
         AttributeField::Encounter | AttributeField::Slot if encounters => Some(colors::ENCOUNTER),
         AttributeField::Behavior if value != 0 => {
            Some(colors::BEHAVIORS[(value - 1) as usize % colors::BEHAVIORS.len()])
         }
         _ => None,
      };
      out.extend(tint.map(|tint| Draw::fill(at, tint)));

      if let Some(text) = session.attribute_text(map, stored) {
         draw_text(at, text, out);
      }
   }

   fn draw_mark(&self, cell: Cell, mark: CellMark, out: &mut Vec<Draw>) {
      let at = self.rect_of(single(cell));
      out.extend(mark.color.map(|color| Draw::fill(at, color)));

      if let Some(text) = mark.text.filter(|text| !text.is_empty()) {
         draw_text(at, text, out);
      }
   }

   fn draw_lines(&self, visible: CellArea, out: &mut Vec<Draw>) {
      let rect = self.rect_of(visible);
      let side = self.cell_size();
      let cell_lines = self.grid_shown && side >= SMALLEST_GRID_CELL;
      let paint_of = |at: i32| match at & CHUNK_MASK {
         0 => Some(colors::CHUNK_LINE),
         _ => cell_lines.then_some(colors::GRID),
      };

      // The far edge of the last cell gets a line too.
      for x in visible.x..=visible.x + visible.w {
         let at = Rect::new(f64::from(x - self.area.x) * side, rect.y, 0.0, rect.h);
         out.extend(paint_of(x).map(|paint| Draw::line(at, paint)));
      }

      for y in visible.y..=visible.y + visible.h {
         let at = Rect::new(rect.x, f64::from(y - self.area.y) * side, rect.w, 0.0);
         out.extend(paint_of(y).map(|paint| Draw::line(at, paint)));
      }
   }

   /// The drag in progress, or what a click would do.
   fn draw_mouse(&self, session: &MapSession, out: &mut Vec<Draw>) {
      if let Some(stroke) = &self.stroke {
         if self.is_picking {
            out.push(Draw::dashes(self.rect_of(stroke.area()), colors::PICK_AREA));
         } else {
            let shade = |cell| Draw::fill(self.rect_of(single(cell)), colors::STROKE_SHADE);
            let covered = match self.host.tool() {
               Some(_) => stroke.cells(),
               None => session.footprint(&stroke.cells()),
            };
            out.extend(covered.into_iter().map(shade));
         }

         return;
      }

      let Some(under) = self.hover else {
         return;
      };
      let covered = self.hover_area(session, under);

      // What a click would put down, see-through.
      if let Some(stamp) = session.active_stamp().filter(|_| self.host.tool().is_none()) {
         for cell in covered.cells() {
            if let Some(name) = stamp.at(under, cell) {
               let source = picture_of(session, Some(name));
               out.push(Draw::picture(self.rect_of(single(cell)), source, STAMP_OPACITY));
            }
         }
      }

      out.push(Draw::frame(self.rect_of(covered), colors::HOVER));
   }
}

/// The session's map, as the areas' tools take it.
pub(super) fn context_of(session: &MapSession) -> Option<MapContext> {
   Some(MapContext::new(session.world(), session.map_name()?))
}

/// A cell's text, with a shade behind it.
fn draw_text(at: Rect, text: String, out: &mut Vec<Draw>) {
   let shade = (at.x + TEXT_INSET + TEXT_SHADE_OFFSET, at.y + TEXT_SHADE_OFFSET);
   out.push(Draw::text(shade.0, shade.1, text.clone(), colors::TEXT_SHADE));
   out.push(Draw::text(at.x + TEXT_INSET, at.y, text, colors::TEXT));
}

fn single(cell: Cell) -> CellArea {
   CellArea::new(cell.x, cell.y, 1, 1)
}

impl Canvas for MapView {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      let whole = self.whole();
      (whole.w, whole.h)
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      let session = self.session.borrow();
      use_sheet(&session.atlas().image, session.atlas_revision());
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let session = self.session.borrow();
      let mut out = Vec::new();

      if let Some(document) = session.document() {
         self.draw_map(&session, &document.data(), self.cells_in(region), &mut out);
      }

      out
   }

   fn hold_shift(&mut self, held: bool) {
      self.is_shift_held = held;
   }

   fn pointer(&mut self, event: Pointer) {
      match event {
         Pointer::Double(..) => {}
         Pointer::Press(button, x, y) => self.press(button, self.cell_at(x, y)),
         Pointer::Move(x, y) => self.move_to(self.cell_at(x, y)),
         Pointer::Release => self.release(),
         Pointer::Leave => self.set_hover(None),
         Pointer::Cancel => {
            self.stroke = None;
            self.damage_all();
         }
      }
   }

   fn zoom(&mut self, step: i32) {
      let index = ZOOM_LEVELS
         .iter()
         .position(|&level| level == self.zoom_percent)
         .unwrap_or(0) as i32
         + step;

      if let Some(&percent) = usize::try_from(index)
         .ok()
         .and_then(|index| ZOOM_LEVELS.get(index))
      {
         self.set_zoom(percent);
      }
   }

   fn take_damage(&mut self) -> Option<Rect> {
      self.damage.take()
   }

   fn take_scroll(&mut self) -> Option<Scroll> {
      self.scroll.take()
   }
}

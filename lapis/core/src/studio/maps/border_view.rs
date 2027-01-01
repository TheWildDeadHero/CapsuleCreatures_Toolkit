//! The border pattern on a canvas: every shown layer is drawn, the current one is painted. The tools work as on the
//! map; the right button picks.

use super::{SessionRef, picture_of, view_colors as colors};
use crate::compilers::PixelImage;
use crate::editing::{MapSession, MapTool};
use crate::json::Json;
use crate::studio::canvas::{Button, Canvas, Draw, Paint, Pointer, Rect};
use crate::worlds::format::{Cell, CellArea};
use crate::worlds::map_border::MapBorder;
use crate::worlds::map_layers;

/// Pixels per cell.
const CELL_SIZE: f64 = 32.0;

/// Room for the grid's last line, in pixels.
const LINE: f64 = 1.0;

/// The border's canvas.
pub struct BorderView {
   session: SessionRef,
   drag: Vec<Cell>,
   damaged: bool,
   /// Whether a tool of another area is chosen.
   has_other_tool: bool,
}

impl BorderView {
   /// A view of a session's border.
   pub fn new(session: SessionRef) -> Self {
      Self {
         session,
         drag: Vec::new(),
         has_other_tool: false,
         damaged: true,
      }
   }

   /// Draws everything again after a change.
   pub fn refresh(&mut self) {
      self.damaged = true;
   }

   /// Tells whether a tool is chosen that the border does not take.
   pub fn set_other_tool(&mut self, is_other: bool) {
      self.has_other_tool = is_other;
   }

   fn area(&self) -> CellArea {
      let document = self.session.borrow().document();
      document.map_or(CellArea::new(0, 0, 0, 0), |document| {
         MapBorder::of(&document.data()).area()
      })
   }

   fn cell_at(&self, x: f64, y: f64) -> Option<Cell> {
      let cell = Cell::new((x / CELL_SIZE).floor() as i32, (y / CELL_SIZE).floor() as i32);
      self.area().contains(cell).then_some(cell)
   }

   /// What the drag in progress puts down.
   fn draw_drag(&self, session: &MapSession, map: &Json, out: &mut Vec<Draw>) {
      let Some(&anchor) = self.drag.first() else {
         return;
      };
      let clears = matches!(session.tool(), MapTool::Clear | MapTool::Erase);
      let covered = match session.stamp().filter(|_| !clears) {
         Some(stamp) => {
            let cells = session.border_footprint(&self.drag);
            let named = |&cell: &Cell| stamp.at(anchor, cell).map(|name| (cell, name));
            let area = MapBorder::of(map).area();
            let inside = cells
               .into_iter()
               .filter(|&cell| area.contains(cell))
               .collect::<Vec<_>>();
            out.extend(
               inside
                  .iter()
                  .filter_map(named)
                  .map(|(cell, name)| Draw::picture(rect_of(cell), picture_of(session, Some(name)), 1.0)),
            );
            inside
         }
         None => self.drag.clone(),
      };
      out.extend(
         covered
            .into_iter()
            .map(|cell| Draw::fill(rect_of(cell), colors::STROKE_SHADE)),
      );
   }

   fn press(&mut self, button: Button, cell: Cell) {
      let tool = self.session.borrow().tool();

      if button == Button::Right {
         self.session.borrow_mut().pick_border(cell);
      } else if self.has_other_tool {
         self
            .session
            .borrow_mut()
            .say("The border takes Paint, Fill, Clear and Pick");
      } else if tool == MapTool::Pick {
         self.session.borrow_mut().pick_border(cell);
      } else if tool == MapTool::Fill {
         let cells: Vec<Cell> = self.area().cells().collect();
         self.session.borrow_mut().paint_border(&cells);
      } else if self.session.borrow().layer().is_none() {
         self
            .session
            .borrow_mut()
            .say("Pick a tile layer to paint the border (it has no attributes: always blocked)");
      } else {
         self.drag = vec![cell];
      }
   }
}

fn rect_of(cell: Cell) -> Rect {
   Rect::new(
      f64::from(cell.x) * CELL_SIZE,
      f64::from(cell.y) * CELL_SIZE,
      CELL_SIZE,
      CELL_SIZE,
   )
}

impl Canvas for BorderView {
   fn size(&mut self, _view_width: f64) -> (f64, f64) {
      let area = self.area();
      (
         f64::from(area.w) * CELL_SIZE + LINE,
         f64::from(area.h) * CELL_SIZE + LINE,
      )
   }

   fn sheet(&self, use_sheet: &mut dyn FnMut(&PixelImage, u64)) {
      let session = self.session.borrow();
      use_sheet(&session.atlas().image, session.atlas_revision());
   }

   fn draw(&self, region: Rect) -> Vec<Draw> {
      let session = self.session.borrow();
      let Some(document) = session.document() else {
         return Vec::new();
      };
      let map = document.data();
      let border = MapBorder::of(&map);
      let mut out = vec![Draw::fill(region, Paint::of_manifest(map.get("backdrop")))];
      let shown = |layer: &usize| session.is_shown(*layer) || Some(*layer) == session.layer();

      for layer in map_layers::draw_order(&map).into_iter().filter(shown) {
         for (cell, tile) in border.area().cells().zip(&border.patterns[layer]) {
            if tile.is_some() {
               let name = session.name_of(*tile);
               out.push(Draw::picture(
                  rect_of(cell),
                  picture_of(&session, name.as_deref()),
                  1.0,
               ));
            }
         }
      }

      out.extend(
         border
            .area()
            .cells()
            .map(|cell| Draw::frame(rect_of(cell), colors::GRID)),
      );
      self.draw_drag(&session, &map, &mut out);
      out
   }

   fn pointer(&mut self, event: Pointer) {
      match event {
         Pointer::Double(..) => {}
         Pointer::Press(button, x, y) => {
            if let Some(cell) = self.cell_at(x, y) {
               self.press(button, cell);
            }
         }
         Pointer::Move(x, y) => {
            let cell = self
               .cell_at(x, y)
               .filter(|cell| !self.drag.is_empty() && !self.drag.contains(cell));
            self.drag.extend(cell);
         }
         Pointer::Release => {
            let cells = std::mem::take(&mut self.drag);

            if !cells.is_empty() {
               self.session.borrow_mut().paint_border(&cells);
            }
         }
         Pointer::Leave => {}
         Pointer::Cancel => self.drag.clear(),
      }

      self.damaged = true;
   }

   fn take_damage(&mut self) -> Option<Rect> {
      let (w, h) = self.size(0.0);
      std::mem::take(&mut self.damaged).then_some(Rect::new(0.0, 0.0, w, h))
   }
}

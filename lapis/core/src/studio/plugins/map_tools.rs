//! What plugins add to the map editor: tools, overlays and texts about the cell under the mouse.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::{Outcome, StudioError};
use crate::plugins::registry::{MapOverlay, MapTool, Registry};
use crate::plugins::{self, OverlayCell};
use crate::studio::canvas::Paint;
use crate::studio::maps::{
   CellMark, CellMarks, MapContext, MapExtensions, OverlayExtension, StrokeKind, ToolExtension,
};
use crate::worlds::format::CHUNK;
use crate::worlds::{Cell, CellArea, map_cells};

/// What parts a plugin's id from the name of something it adds.
const ID_MARK: char = '/';

/// The plugins' tools, overlays and hover texts.
pub fn map_extensions() -> MapExtensions {
   let Some(plugins) = plugins::active() else {
      return MapExtensions::default();
   };
   let mut added = MapExtensions::default();

   for tool in &plugins.tools {
      added.tools.push(Rc::new(PluginTool {
         plugins: Rc::clone(&plugins),
         tool: tool.clone(),
      }));
   }

   for overlay in &plugins.overlays {
      added.overlays.push(Rc::new(PluginOverlay {
         plugins: Rc::clone(&plugins),
         overlay: overlay.clone(),
         marks: RefCell::default(),
      }));
   }

   let last: RefCell<(String, Vec<String>)> = RefCell::default();
   added.hover_texts.push(Box::new(move |map, cell, attributes| {
      let (world, name) = (map.world(), map.map_name());
      // The line is made more often than the mouse comes to another cell.
      let key = format!("{},{} {name} {}", cell.x, cell.y, world.revisions());

      if last.borrow().0 != key {
         let texts = plugins.hover_texts(world, name, cell, attributes);
         last.replace((key, texts));
      }

      let texts = &last.borrow().1;
      Ok((!texts.is_empty()).then(|| texts.join("  |  ")))
   }));
   added
}

/// A plugin's tool.
struct PluginTool {
   plugins: Rc<Registry>,
   tool: MapTool,
}

impl ToolExtension for PluginTool {
   fn area(&self) -> &str {
      self.tool.id.split(ID_MARK).next().unwrap_or_default()
   }

   fn id(&self) -> &str {
      self
         .tool
         .id
         .split_once(ID_MARK)
         .map_or(&self.tool.id, |(_, name)| name)
   }

   fn label(&self) -> &str {
      &self.tool.label
   }

   fn tip(&self) -> &str {
      &self.tool.tooltip
   }

   fn stroke(&self) -> StrokeKind {
      match self.tool.stroke.as_str() {
         "rect" => StrokeKind::Rectangle,
         "click" => StrokeKind::Click,
         _ => StrokeKind::Line,
      }
   }

   fn apply(&self, map: &MapContext, cells: &[Cell]) -> Outcome<()> {
      let said = self
         .plugins
         .use_tool(map.world(), map.map_name(), &self.tool, cells)?;

      if let Some(line) = said.last() {
         map.show_status(line.as_str());
      }

      Ok(())
   }
}

/// What a plugin's overlay shows, or why it shows nothing.
type Marks = Rc<Outcome<HashMap<Cell, CellMark>>>;

/// A plugin's overlay.
struct PluginOverlay {
   plugins: Rc<Registry>,
   overlay: MapOverlay,
   /// What it shows on a map, and the state of the world it was asked for.
   marks: RefCell<Option<(String, Marks)>>,
}

/// Every painted cell of a map with its attributes.
fn painted_cells(map: &MapContext) -> Vec<(Cell, i64)> {
   let Some(document) = map.document() else {
      return Vec::new();
   };
   let side = CHUNK as i32;
   let data = document.data();
   let chunks = map_cells::chunks(&data).iter();
   chunks
      .filter_map(|chunk| Some((chunk, map_cells::position(chunk)?)))
      .flat_map(|(chunk, at)| {
         let area = CellArea::new(at.x * side, at.y * side, side, side);
         let cell = |cell| Some((cell, map_cells::attribute_in(chunk, cell)?));
         area.cells().filter_map(cell)
      })
      .collect()
}

impl PluginOverlay {
   fn ask(&self, map: &MapContext) -> Outcome<HashMap<Cell, CellMark>> {
      let cells = painted_cells(map);
      let shown = self
         .plugins
         .overlay(map.world(), map.map_name(), &self.overlay.id, &cells)?;
      let mark = |own: OverlayCell| {
         let color = own
            .color
            .map(|[red, green, blue, opacity]| Paint::of(red, green, blue, opacity));
         let text = own.text;
         (own.at, CellMark { color, text })
      };
      Ok(shown.into_iter().map(mark).collect())
   }
}

impl OverlayExtension for PluginOverlay {
   fn title(&self) -> &str {
      &self.overlay.title
   }

   fn prepare<'a>(&'a self, map: &'a MapContext) -> Outcome<CellMarks<'a>> {
      let key = format!("{} {}", map.map_name(), map.world().revisions());
      let known = self
         .marks
         .borrow()
         .as_ref()
         .filter(|(own, _)| *own == key)
         .map(|(_, marks)| Rc::clone(marks));
      let marks = known.unwrap_or_else(|| {
         let marks: Marks = Rc::new(self.ask(map));
         self.marks.replace(Some((key, Rc::clone(&marks))));
         marks
      });

      if let Err(problem) = marks.as_ref() {
         return Err(StudioError::new(problem.message()));
      }

      Ok(Box::new(move |cell, _| match marks.as_ref() {
         Ok(marks) => marks.get(&cell).cloned().unwrap_or_default(),
         Err(_) => CellMark::default(),
      }))
   }
}

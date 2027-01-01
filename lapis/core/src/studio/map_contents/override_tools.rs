//! What override sets add to the map editor: the tool that paints the chosen set's cells or takes them out, the overlay
//! that marks the cells of sets, and what the sets change under the mouse.

use std::cell::{Cell as Shared, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::map_contents::events;
use crate::map_contents::override_sets::{self, Look};
use crate::studio::GameRef;
use crate::studio::canvas::Paint;
use crate::studio::form::{Element, Input};
use crate::studio::maps::{CellMark, CellMarks, MapContext, OverlayExtension, StrokeKind, ToolExtension};
use crate::worlds::Cell;

/// Keys of what the tool does, with their texts.
const ACTIONS: [(&str, &str); 2] = [
   (PAINT, "Paint the chosen set's cells"),
   (ERASE, "Take cells out of the set"),
];
const PAINT: &str = "paint";
const ERASE: &str = "erase";

/// How the cells of the chosen set and of the others are marked.
const CHOSEN: Paint = Paint::of(230, 60, 200, 140);
const OTHER: Paint = Paint::of(150, 90, 220, 90);
const LETTER: &str = "O";

/// What the tool paints.
#[derive(Clone, Debug, Default)]
pub struct PaintChoice {
   /// The map of the set.
   pub map: String,
   /// The set.
   pub set: Option<String>,
   /// The tile layer.
   pub layer: i64,
   /// The metatile the cells show; nothing: none.
   pub metatile: Option<String>,
}

/// Holds what the tab chose for the tool.
#[derive(Default)]
pub struct OverrideChoice(RefCell<PaintChoice>);

impl OverrideChoice {
   /// Sets what the tool paints.
   pub fn choose(&self, choice: PaintChoice) {
      self.0.replace(choice);
   }

   /// The chosen set of a map.
   fn set_of(&self, map: &str) -> Option<String> {
      let choice = self.0.borrow();
      choice.set.clone().filter(|_| choice.map == map)
   }
}

/// Paints cells of the chosen override set, or takes them out of it.
pub struct OverrideTool {
   chosen: Rc<OverrideChoice>,
   action: Shared<&'static str>,
}

impl OverrideTool {
   /// The tool for a game.
   pub fn new(game: &GameRef) -> Self {
      Self {
         chosen: game.shared(),
         action: Shared::new(PAINT),
      }
   }
}

impl ToolExtension for OverrideTool {
   fn area(&self) -> &str {
      "overrides"
   }

   fn id(&self) -> &str {
      "overrides"
   }

   fn label(&self) -> &str {
      "Override sets"
   }

   fn tip(&self) -> &str {
      "Drag over cells: they join the override set chosen on the Override sets tab, showing its metatile on its layer \
       when a script applies the set (or are taken out of the set)"
   }

   fn stroke(&self) -> StrokeKind {
      StrokeKind::Rectangle
   }

   fn apply(&self, map: &MapContext, cells: &[Cell]) -> Outcome<()> {
      let Some(document) = map.document().filter(|_| !cells.is_empty()) else {
         return Ok(());
      };
      let set = self.chosen.set_of(map.map_name());
      let known = override_sets::names(&document.data());
      let Some(set) = set.filter(|set| known.contains(set)) else {
         map.show_status("Choose an override set of this map first (Override sets tab)");
         return Ok(());
      };
      let cells: Vec<(i64, i64)> = cells.iter().map(|cell| (cell.x.into(), cell.y.into())).collect();
      let choice = self.chosen.0.borrow().clone();

      if self.action.get() == ERASE {
         const LABEL: &str = "Erase override cells";
         map.edit(LABEL, || {
            document.edit(LABEL, |data| {
               override_sets::erase(data, &set, &cells, choice.layer)
            })
         });
      } else {
         const LABEL: &str = "Paint override cells";
         let look = Look::Metatile(choice.metatile.as_deref());
         map.edit(LABEL, || {
            document.edit(LABEL, |data| {
               override_sets::paint(data, &set, &cells, choice.layer, look)
            })
         });
      }

      Ok(())
   }

   fn options(&self, _map: &MapContext) -> Vec<Element> {
      vec![Element::choice("action", "", self.action.get(), ACTIONS)]
   }

   fn option_changed(&self, _map: &MapContext, _id: &str, input: &Input) {
      let mut actions = ACTIONS.into_iter().map(|(action, _)| action);

      if let Some(action) = actions.find(|action| Some(*action) == input.text()) {
         self.action.set(action);
      }
   }
}

/// Marks the cells override sets change, the chosen set's brighter.
pub struct OverrideOverlay {
   chosen: Rc<OverrideChoice>,
}

impl OverrideOverlay {
   /// The overlay for a game.
   pub fn new(game: &GameRef) -> Self {
      Self {
         chosen: game.shared(),
      }
   }
}

/// The cell a set changes.
fn cell_of(change: &Json) -> Option<Cell> {
   events::cell_at(change.get("cell"))
}

impl OverlayExtension for OverrideOverlay {
   fn title(&self) -> &str {
      "Override sets"
   }

   fn prepare<'a>(&'a self, map: &'a MapContext) -> Outcome<CellMarks<'a>> {
      let mut marks: HashMap<Cell, bool> = HashMap::new();
      let chosen = self.chosen.set_of(map.map_name());

      if let Some(document) = map.document() {
         for set in override_sets::sets(&document.data()) {
            let is_chosen = chosen.is_some() && set.text("name") == chosen.as_deref();

            for cell in set.entries("cells").iter().filter_map(cell_of) {
               *marks.entry(cell).or_default() |= is_chosen;
            }
         }
      }

      Ok(Box::new(move |cell, _| match marks.get(&cell) {
         Some(is_chosen) => CellMark {
            color: Some(if *is_chosen { CHOSEN } else { OTHER }),
            text: Some(LETTER.to_string()),
         },
         None => CellMark::default(),
      }))
   }
}

/// What override sets change under the mouse.
pub fn hover_text(map: &MapContext, cell: Cell, _attributes: i64) -> Outcome<Option<String>> {
   let Some(document) = map.document() else {
      return Ok(None);
   };
   let data = document.data();
   let mut here = Vec::new();

   for set in override_sets::sets(&data) {
      for change in set.entries("cells") {
         if cell_of(change) != Some(cell) {
            continue;
         }

         let shown = |key: &str| plain(change.get(key).unwrap_or(&Json::Null));
         let look = match change.has("entries") {
            true => "entries".to_string(),
            false => shown("metatile"),
         };
         let layer = change.get("layer").map_or("0".to_string(), plain);
         let name = plain(set.get("name").unwrap_or(&Json::Null));
         here.push(format!("override set {name}: layer {layer} -> {look}"));
      }
   }

   Ok((!here.is_empty()).then(|| here.join("; ")))
}

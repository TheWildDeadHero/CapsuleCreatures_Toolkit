//! What objects add to the map editor: the tool that places, moves and removes them, the overlay that marks their cells
//! and what a spotter sees, and what the ones under the mouse are.

use std::cell::{Cell as Shared, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::error::Outcome;
use crate::json::{Json, plain};
use crate::map_contents::{events, objects};
use crate::studio::GameRef;
use crate::studio::canvas::Paint;
use crate::studio::form::{Element, Input};
use crate::studio::maps::{CellMark, CellMarks, MapContext, OverlayExtension, StrokeKind, ToolExtension};
use crate::worlds::Cell;

/// Keys of what the tool does, with their texts.
const ACTIONS: [(&str, &str); 3] = [
   (PLACE, "Place a new object"),
   (MOVE, "Move the selected object here"),
   (REMOVE, "Remove the objects here"),
];
const PLACE: &str = "place";
const MOVE: &str = "move";
const REMOVE: &str = "remove";

/// How objects, spotters and what a spotter sees are marked.
const OBJECT: Paint = Paint::of(170, 80, 220, 140);
const SPOTTER: Paint = Paint::of(230, 40, 40, 150);
const SIGHT: Paint = Paint::of(230, 40, 40, 60);

/// The object chosen.
#[derive(Clone, Debug)]
struct ChosenObject {
   map: String,
   index: usize,
   /// Its name when it was chosen: another object can have its number after an undo or a removal.
   name: Option<Json>,
}

/// Holds the object chosen, for the tool and the tab.
#[derive(Default)]
pub struct ObjectChoice(RefCell<Option<ChosenObject>>);

impl ObjectChoice {
   /// Chooses an object of a map.
   pub fn choose(&self, name: &str, map: &Json, index: usize) {
      let object = objects::objects(map).get(index);
      self.0.replace(Some(ChosenObject {
         map: name.to_string(),
         index,
         name: object.and_then(|object| object.given("name")).cloned(),
      }));
   }

   /// Chooses none.
   pub fn clear(&self) {
      self.0.take();
   }

   /// The object chosen, if it is on the map and still the same.
   pub fn on<'a>(&self, name: &str, map: &'a Json) -> Option<(usize, &'a Json)> {
      let chosen = self.0.borrow();
      let chosen = chosen.as_ref().filter(|chosen| chosen.map == name)?;
      let object = objects::object(map, chosen.index as i64).ok()?;
      let is_same = chosen.name.is_none() || chosen.name.as_ref() == object.get("name");
      is_same.then_some((chosen.index, object))
   }
}

/// Places a new object, moves the chosen one, or removes the ones on a cell.
pub struct ObjectTool {
   chosen: Rc<ObjectChoice>,
   action: Shared<&'static str>,
}

impl ObjectTool {
   /// The tool for a game.
   pub fn new(game: &GameRef) -> Self {
      Self {
         chosen: game.shared(),
         action: Shared::new(PLACE),
      }
   }

   fn place(&self, map: &MapContext, at: Cell) {
      const LABEL: &str = "Add object";
      let Some(document) = map.document() else {
         return;
      };
      let (x, y) = (at.x.into(), at.y.into());
      let added = map.edit(LABEL, || {
         document.edit(LABEL, |data| objects::add(data, x, y, None, &[]))
      });

      if let Some(index) = added {
         self.chosen.choose(map.map_name(), &document.data(), index);
         map.show_status(format!(
            "object added at {x},{y}: fill it in on the Studio's Objects tab or in the object editor"
         ));
      }
   }

   fn shift(&self, map: &MapContext, at: Cell) {
      const LABEL: &str = "Move object";
      let Some(document) = map.document() else {
         return;
      };
      let chosen = self
         .chosen
         .on(map.map_name(), &document.data())
         .map(|(index, _)| index);
      let Some(index) = chosen else {
         map.show_status("Choose an object of this map first: on the Studio's Objects tab, or place one");
         return;
      };
      map.edit(LABEL, || {
         document.edit(LABEL, |data| {
            objects::shift(data, index as i64, at.x.into(), at.y.into())
         })
      });
   }

   fn remove(&self, map: &MapContext, at: Cell) {
      const LABEL: &str = "Remove object";
      let Some(document) = map.document() else {
         return;
      };
      let here = objects::objects_at(&document.data(), at);

      if here.is_empty() {
         map.show_status(format!("No objects at {},{}", at.x, at.y));
         return;
      }

      let removed = map.edit(LABEL, || {
         document.edit(LABEL, |data| {
            let mut moved = Vec::new();

            // The last one first: the numbers of the others stay.
            for index in here.iter().rev() {
               moved = objects::remove(data, *index as i64)?;
            }

            Ok(moved)
         })
      });

      if let Some(moved) = removed.filter(|moved| !moved.is_empty()) {
         map.show_status(format!(
            "Local IDs after it moved down ({}); scripts naming them by number must follow",
            moved.join(", ")
         ));
      }

      self.chosen.clear();
   }
}

impl ToolExtension for ObjectTool {
   fn area(&self) -> &str {
      "objects"
   }

   fn id(&self) -> &str {
      "objects"
   }

   fn label(&self) -> &str {
      "Objects"
   }

   fn tip(&self) -> &str {
      "Click a cell: place an object there (then fill it in on the Studio's Objects tab or in the object editor), move \
       the object chosen on the Objects tab (or the one placed last) there, or remove the objects on it"
   }

   fn stroke(&self) -> StrokeKind {
      StrokeKind::Click
   }

   fn apply(&self, map: &MapContext, cells: &[Cell]) -> Outcome<()> {
      if let Some(&at) = cells.first() {
         match self.action.get() {
            PLACE => self.place(map, at),
            MOVE => self.shift(map, at),
            _ => self.remove(map, at),
         }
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

/// Marks objects, O with where they face (S for spotters), and the cells a spotter sees.
pub struct ObjectOverlay;

fn arrow_of(object: &Json) -> &'static str {
   match object.text("facing").unwrap_or("down") {
      "down" => "v",
      "up" => "^",
      "left" => "<",
      "right" => ">",
      _ => "",
   }
}

impl OverlayExtension for ObjectOverlay {
   fn title(&self) -> &str {
      "Map objects"
   }

   fn prepare<'a>(&'a self, map: &'a MapContext) -> Outcome<CellMarks<'a>> {
      let mut marks: HashMap<Cell, (String, Paint)> = HashMap::new();
      let mut seen: HashSet<Cell> = HashSet::new();

      if let Some(document) = map.document() {
         for object in objects::objects(&document.data()) {
            let Some(at) = events::cell_of(object) else {
               continue;
            };
            let is_spotter = object
               .get("spotter")
               .is_some_and(|spotter| spotter.as_object().is_some());
            let (letters, paint) = marks.entry(at).or_insert((String::new(), OBJECT));
            letters.push(if is_spotter { 'S' } else { 'O' });
            letters.push_str(arrow_of(object));

            if is_spotter {
               *paint = SPOTTER;
            }

            seen.extend(objects::sight_cells(object));
         }
      }

      Ok(Box::new(move |cell, _| match marks.get(&cell) {
         Some((letters, paint)) => CellMark {
            color: Some(*paint),
            text: Some(letters.clone()),
         },
         None => CellMark {
            color: seen.contains(&cell).then_some(SIGHT),
            text: None,
         },
      }))
   }
}

/// What the objects under the mouse are.
pub fn hover_text(map: &MapContext, cell: Cell, _attributes: i64) -> Outcome<Option<String>> {
   let Some(document) = map.document() else {
      return Ok(None);
   };
   let data = document.data();
   let line = |index: &usize| {
      let object = &objects::objects(&data)[*index];
      let name = plain(object.get("name").unwrap_or(&Json::Null));
      format!("object {index} {name}: {}", objects::describe(object))
   };
   let here: Vec<String> = objects::objects_at(&data, cell).iter().map(line).collect();
   Ok((!here.is_empty()).then(|| here.join("; ")))
}

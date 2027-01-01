//! What events add to the map editor: the tool that places, moves and removes them, the overlay that marks their
//! cells, and what the ones under the mouse do.

use std::cell::{Cell as Shared, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::error::Outcome;
use crate::json::Json;
use crate::map_contents::events::{self, Kind, Listed};
use crate::studio::GameRef;
use crate::studio::canvas::Paint;
use crate::studio::form::{Element, Input};
use crate::studio::maps::{CellMark, CellMarks, MapContext, OverlayExtension, StrokeKind, ToolExtension};
use crate::worlds::Cell;

/// The area's name.
const AREA: &str = "events";

/// Keys of what the tool does.
const PLACE: &str = "place";
const MOVE: &str = "move";
const REMOVE: &str = "remove";

/// Stands after a warp's letter when the game decides where it leads.
const DYNAMIC_MARK: char = '?';

/// The event chosen, for the tool and the tab.
#[derive(Clone, Debug)]
pub struct ChosenEvent {
   /// Its map.
   pub map: String,
   /// Its kind.
   pub kind: Kind,
   /// Its place among its kind.
   pub index: usize,
   /// Its cell when it was chosen: another event can have its place after an undo.
   pub at: Option<Json>,
}

/// Holds the event chosen.
#[derive(Default)]
pub struct EventChoice(RefCell<Option<ChosenEvent>>);

impl EventChoice {
   /// Chooses an event of a map.
   pub fn choose(&self, map: &str, kind: Kind, index: usize, at: Option<Json>) {
      self.0.replace(Some(ChosenEvent {
         map: map.to_string(),
         kind,
         index,
         at,
      }));
   }

   /// Chooses none.
   pub fn clear(&self) {
      self.0.take();
   }

   /// The event chosen, if it is on the map and still the same.
   pub fn on<'a>(&self, map: &'a Json, name: &str) -> Option<Listed<'a>> {
      let chosen = self.0.borrow();
      let chosen = chosen.as_ref().filter(|chosen| chosen.map == name)?;
      let event = events::events(map, chosen.kind).get(chosen.index)?;
      let is_same = chosen.at.is_none() || chosen.at.as_ref() == event.get("at");
      is_same.then_some(Listed {
         kind: chosen.kind,
         index: chosen.index,
         event,
      })
   }
}

/// Places a new event, moves the chosen one, or removes the ones on a cell.
pub struct EventTool {
   chosen: Rc<EventChoice>,
   action: Shared<&'static str>,
   kind: Shared<Kind>,
}

impl EventTool {
   /// The tool for a game.
   pub fn new(game: &GameRef) -> Self {
      Self {
         chosen: game.shared(),
         action: Shared::new(PLACE),
         kind: Shared::new(Kind::Sign),
      }
   }

   fn place(&self, map: &MapContext, at: Cell) {
      let Some(document) = map.document() else {
         return;
      };
      let kind = self.kind.get();
      let label = format!("Add {}", kind.word());
      let (x, y) = (at.x.into(), at.y.into());
      let added = map.edit(&label, || {
         document.edit(&label, |data| events::add(data, kind, x, y, &[]))
      });

      if let Some(index) = added {
         self
            .chosen
            .choose(map.map_name(), kind, index, Some(Json::array([x, y])));
         map.show_status(format!(
            "{} added at {x},{y}: fill it in on the Studio's Events tab or in the event editor",
            kind.word()
         ));
      }
   }

   fn shift(&self, map: &MapContext, at: Cell) {
      let Some(document) = map.document() else {
         return;
      };
      let chosen = self
         .chosen
         .on(&document.data(), map.map_name())
         .map(|listed| (listed.kind, listed.index));
      let Some((kind, index)) = chosen else {
         map.show_status("Choose an event of this map first: on the Studio's Events tab, or place one");
         return;
      };
      let label = format!("Move {}", kind.word());
      let (x, y) = (at.x.into(), at.y.into());
      let moved = map.edit(&label, || {
         document.edit(&label, |data| events::shift(data, kind, index as i64, x, y))
      });

      if moved.is_some() {
         self
            .chosen
            .choose(map.map_name(), kind, index, Some(Json::array([x, y])));
      }
   }

   fn remove(&self, map: &MapContext, at: Cell) {
      let Some(document) = map.document() else {
         return;
      };
      let mut here: Vec<(Kind, usize)> = events::events_at(&document.data(), at)
         .iter()
         .map(|listed| (listed.kind, listed.index))
         .collect();

      if here.is_empty() {
         map.show_status(format!("No events at {},{}", at.x, at.y));
         return;
      }

      // The last ones first: the places of the others stay.
      here.sort_by_key(|(_, index)| std::cmp::Reverse(*index));

      for (kind, index) in here {
         if let Err(refused) = events::remove(map.world(), map.map_name(), kind, index as i64) {
            map.show_status(refused.message());
            break;
         }
      }

      self.chosen.clear();
   }
}

impl ToolExtension for EventTool {
   fn area(&self) -> &str {
      AREA
   }

   fn id(&self) -> &str {
      "events"
   }

   fn label(&self) -> &str {
      "Events"
   }

   fn tip(&self) -> &str {
      "Click a cell: place a warp, trigger or sign there (then fill it in on the Studio's Events tab or in the event \
       editor), move the event chosen on the Events tab (or the one placed last) there, or remove the events on it"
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
      let actions = [
         (PLACE, "Place a new"),
         (MOVE, "Move the selected event here"),
         (REMOVE, "Remove the events here"),
      ];
      let action = self.action.get();
      let kinds = Kind::ALL.map(|kind| (kind.word(), kind.word()));
      vec![
         Element::choice("action", "", action, actions),
         Element::choice("kind", "", self.kind.get().word(), kinds).when(action == PLACE),
      ]
   }

   fn option_changed(&self, _map: &MapContext, id: &str, input: &Input) {
      let text = input.text().unwrap_or_default();

      if id == "kind" {
         self.kind.set(Kind::named(text).unwrap_or(self.kind.get()));
      } else if let Some(action) = [PLACE, MOVE, REMOVE].into_iter().find(|action| *action == text) {
         self.action.set(action);
      }
   }
}

/// Marks the cells with events: W a warp, D a door, A an arrow, L a cell others only land on, T a trigger, S a sign.
pub struct EventOverlay;

fn color_of(kind: Kind) -> Paint {
   const OPACITY: u8 = 130;
   match kind {
      Kind::Warp => Paint::of(60, 120, 255, OPACITY),
      Kind::Trigger => Paint::of(255, 150, 30, OPACITY),
      Kind::Sign => Paint::of(40, 200, 90, OPACITY),
   }
}

fn letters_of(listed: &Listed) -> String {
   use crate::compilers::event_compiler::DYNAMIC_TO;
   let letter = match (listed.kind, listed.event.text("trigger")) {
      (Kind::Trigger, _) => 'T',
      (Kind::Sign, _) => 'S',
      (Kind::Warp, Some("door")) => 'D',
      (Kind::Warp, Some("arrow")) => 'A',
      (Kind::Warp, Some("none")) => 'L',
      (Kind::Warp, _) => 'W',
   };
   let is_dynamic = listed.kind == Kind::Warp && listed.event.text("to") == Some(DYNAMIC_TO);
   let mut letters = letter.to_string();
   letters.extend(is_dynamic.then_some(DYNAMIC_MARK));
   letters
}

impl OverlayExtension for EventOverlay {
   fn title(&self) -> &str {
      "Map events"
   }

   fn prepare<'a>(&'a self, map: &'a MapContext) -> Outcome<CellMarks<'a>> {
      let mut marks: HashMap<Cell, CellMark> = HashMap::new();

      if let Some(document) = map.document() {
         for listed in events::all(&document.data()) {
            let Some(at) = events::cell_of(listed.event) else {
               continue;
            };
            let mark = marks.entry(at).or_default();
            mark.color.get_or_insert(color_of(listed.kind));
            mark.text.get_or_insert_default().push_str(&letters_of(&listed));
         }
      }

      Ok(Box::new(move |cell, _| {
         marks.get(&cell).cloned().unwrap_or_default()
      }))
   }
}

/// What the events under the mouse do.
pub fn hover_text(map: &MapContext, cell: Cell, _attributes: i64) -> Outcome<Option<String>> {
   let Some(document) = map.document() else {
      return Ok(None);
   };
   let data = document.data();
   let line = |listed: &Listed| {
      let (kind, index) = (listed.kind, listed.index);
      format!(
         "{} {index}: {}",
         kind.word(),
         events::describe(kind, listed.event)
      )
   };
   let here: Vec<String> = events::events_at(&data, cell).iter().map(line).collect();
   Ok((!here.is_empty()).then(|| here.join("; ")))
}

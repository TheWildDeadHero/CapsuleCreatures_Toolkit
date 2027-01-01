//! What other areas add to the map page: tools, overlays, hover texts and findings.

mod common;

use std::cell::Cell as Shared;
use std::rc::Rc;

use studio_core::json::Json;
use studio_core::studio::maps::{
   CellMark, CellMarks, MapContext, MapExtensions, MapPage, OverlayExtension, StrokeKind, ToolExtension,
};
use studio_core::studio::{
   Button, DrawKind, Element, Game, GameRef, Input, Kind, Page, Paint, Pointer, Rect,
};
use studio_core::worlds::{Cell, Diagnostic, Severity, Validator};
use studio_core::{Outcome, refuse};

/// The tint the test's overlay draws with.
const TINT: Paint = Paint(0x8012_3456);

/// Lists the cells it was used on in the map's "editor" notes.
struct Marker {
   stroke: StrokeKind,
   times: Shared<i64>,
}

impl ToolExtension for Marker {
   fn area(&self) -> &str {
      "test"
   }

   fn id(&self) -> &str {
      "marker"
   }

   fn label(&self) -> &str {
      "Mark"
   }

   fn tip(&self) -> &str {
      "Marks cells"
   }

   fn stroke(&self) -> StrokeKind {
      self.stroke
   }

   fn apply(&self, map: &MapContext, cells: &[Cell]) -> Outcome<()> {
      if cells.iter().any(|cell| cell.x < 0) {
         refuse!("no cell there");
      }

      let Some(document) = map.document() else {
         return Ok(());
      };
      map.edit("Mark", || {
         document.edit("Mark", |data| {
            data.set("editor", cells.len() as i64 * self.times.get());
            Ok(())
         })
      });
      Ok(())
   }

   fn options(&self, _map: &MapContext) -> Vec<Element> {
      vec![Element::number("times", "Times", self.times.get(), 1, 9)]
   }

   fn option_changed(&self, _map: &MapContext, id: &str, input: &Input) {
      if id == "times" {
         self.times.set(input.number().unwrap_or(1));
      }
   }
}

struct Tint;

impl OverlayExtension for Tint {
   fn title(&self) -> &str {
      "Tint"
   }

   fn prepare<'a>(&'a self, _map: &'a MapContext) -> Outcome<CellMarks<'a>> {
      Ok(Box::new(|cell, _| CellMark {
         color: (cell == Cell::new(1, 1)).then_some(TINT),
         text: None,
      }))
   }
}

fn page(game: &GameRef, stroke: StrokeKind) -> MapPage {
   let extensions = MapExtensions {
      tools: vec![Rc::new(Marker {
         stroke,
         times: Shared::new(1),
      })],
      overlays: vec![Rc::new(Tint)],
      hover_texts: vec![Box::new(|_, cell, _| {
         Ok((cell.x == 2).then(|| "second".to_string()))
      })],
   };
   let validator = Validator {
      source: "test",
      check: |_, map| {
         let on = |name: &str| Diagnostic::on_map(Severity::Warning, "odd", name, None);
         vec![
            on(map.unwrap_or_default()),
            on("house"),
            Diagnostic::new(Severity::Info, "fine"),
         ]
      },
   };
   MapPage::with_extensions(game, game.world().expect("a world"), extensions, &[validator])
}

fn find(element: &Element, id: &str) -> Option<Element> {
   if element.id == id {
      return Some(element.clone());
   }

   element.children.iter().find_map(|child| find(child, id))
}

/// Drags over the map's canvas, in cells of the map.
fn drag(page: &mut MapPage, from: (i32, i32), to: (i32, i32)) {
   let canvas = page.canvas("map").expect("the map");
   // The view shows four cells around the map, 32 pixels each.
   let place = |(x, y): (i32, i32)| (f64::from(x + 4) * 32.0 + 1.0, f64::from(y + 4) * 32.0 + 1.0);
   let (x, y) = place(from);
   canvas.pointer(Pointer::Move(x, y));
   canvas.pointer(Pointer::Press(Button::Left, x, y));
   let (x, y) = place(to);
   canvas.pointer(Pointer::Move(x, y));
   canvas.pointer(Pointer::Release);
}

fn mark(game: &GameRef) -> Option<i64> {
   let map = game.world()?.map("field").ok()?;
   let data = map.data();
   data.get("editor").and_then(Json::as_integer)
}

#[test]
fn a_tool_of_an_area_is_used_and_undone() {
   let place = common::small_world();
   let game = Game::open(&place.file("world.json")).expect("the world opens");
   let mut page = page(&game, StrokeKind::Line);
   assert!(find(&page.form(), "tool_options").is_none());

   page.input("tool:test/marker", Input::Value("true".into()));
   let button = find(&page.form(), "tool:test/marker").expect("the tool's button");
   assert_eq!(button.tip, "Marks cells (extension test)");
   assert_eq!(button.value, "true");
   assert_eq!(find(&page.form(), "tool:paint").expect("Paint").value, "false");

   drag(&mut page, (0, 0), (3, 0));
   assert_eq!(mark(&game), Some(4));

   // With Shift, the drag is a rectangle.
   page.canvas("map").expect("the map").hold_shift(true);
   page.input("option:times", Input::Value("2".into()));
   drag(&mut page, (0, 0), (3, 2));
   assert_eq!(mark(&game), Some(24));

   page.undo();
   assert_eq!(mark(&game), Some(4));
   page.undo();
   assert_eq!(mark(&game), None);
}

#[test]
fn a_tool_that_fails_says_so() {
   let place = common::small_world();
   let game = Game::open(&place.file("world.json")).expect("the world opens");
   let mut page = page(&game, StrokeKind::Click);
   page.input("tool:test/marker", Input::Value("true".into()));
   drag(&mut page, (-1, 0), (3, 0));
   assert_eq!(page.take_status().as_deref(), Some("Mark: no cell there"));
   assert_eq!(mark(&game), None);

   // One of the page's own tools takes over again.
   page.input("tool:erase", Input::Value("true".into()));
   assert_eq!(find(&page.form(), "tool:erase").expect("Erase").value, "true");
   assert_eq!(
      find(&page.form(), "tool:test/marker").expect("Mark").value,
      "false"
   );
}

#[test]
fn overlays_hover_texts_and_findings_are_shown() {
   let place = common::small_world();
   let game = Game::open(&place.file("world.json")).expect("the world opens");
   let mut page = page(&game, StrokeKind::Click);
   let has_tint = |page: &mut MapPage| {
      let drawn = page
         .canvas("map")
         .expect("the map")
         .draw(Rect::new(0.0, 0.0, 600.0, 600.0));
      drawn
         .iter()
         .any(|draw| matches!(draw.kind, DrawKind::Fill) && draw.paint == TINT)
   };
   assert!(!has_tint(&mut page));
   let chooser = find(&page.form(), "overlay").expect("the chooser");
   let titles: Vec<&str> = chooser
      .choices
      .iter()
      .map(|choice| choice.label.as_str())
      .collect();
   assert_eq!(titles, ["Attributes", "Tint"]);
   page.input("overlay", Input::Value(chooser.choices[1].key.clone()));
   assert!(has_tint(&mut page));

   page
      .canvas("map")
      .expect("the map")
      .pointer(Pointer::Move(6.5 * 32.0, 4.5 * 32.0));
   let line = find(&page.form(), "cell").expect("the cell's line").label;
   assert!(line.ends_with("  |  second"), "{line}");

   let problem = find(&page.form(), "problem").expect("the findings");
   assert_eq!(
      (problem.label.as_str(), problem.kind),
      ("Warning: odd", Kind::Note)
   );
}

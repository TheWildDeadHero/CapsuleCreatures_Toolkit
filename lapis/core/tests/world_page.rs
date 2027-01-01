//! The World page: its menu, the page without a world, and its tabs.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{Place, small_world};
use studio_core::json::Json;
use studio_core::studio::{
   Answer, AskKind, Button, Canvas, Element, Input, KEY_MARK, Page, Pointer, StudioWindow, accepted,
};

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// Times to look whether a compile is done, and the wait between.
const LOOKS: usize = 200;
const PAUSE: Duration = Duration::from_millis(20);

/// A window with a tab in front.
struct Desk {
   window: StudioWindow,
   tab: String,
}

impl Desk {
   fn open(path: &Path, tab: &str) -> Self {
      let mut window = StudioWindow::new();
      window.open(path);
      window.show_page(0);
      assert!(window.page().is_some(), "{}", window.status());
      let mut desk = Self {
         window,
         tab: String::new(),
      };
      desk.show(tab);
      desk
   }

   fn page(&mut self) -> &mut (dyn Page + 'static) {
      self.window.page_mut().expect("a page is open")
   }

   fn show(&mut self, tab: &str) {
      self.tab = tab.to_string();
      let value = format!("tab{TAB_MARK}{tab}");
      self.page().input("tabs", Input::Value(value));
   }

   fn id(&self, id: &str) -> String {
      format!("{}{TAB_MARK}{id}", self.tab)
   }

   fn element(&self, id: &str) -> Element {
      let form = self.window.page().expect("a page is open").form();
      let full = self.id(id);
      let found = form.find(&full).or_else(|| form.find(id));
      found.unwrap_or_else(|| panic!("no element {id}")).clone()
   }

   fn input(&mut self, id: &str, input: Input) {
      let id = self.id(id);
      self.page().input(&id, input);
   }

   fn press(&mut self, id: &str) {
      self.input(id, Input::Press);
   }

   fn set(&mut self, id: &str, value: &str) {
      self.input(id, Input::Value(value.to_string()));
   }

   fn edit(&mut self, id: &str, row: &str, column: usize, text: &str) {
      self.input(id, Input::EditCell(row.to_string(), column, text.to_string()));
   }

   /// Answers the question asked now with a value for one of its elements.
   fn answer(&mut self, id: &str, value: &str) {
      let ask = self.window.take_ask().expect("a question is asked");
      self.window.answer(&ask.id, &accepted([(id, value)]));
   }

   fn world(&self) -> Json {
      let world = self
         .window
         .game()
         .and_then(|game| game.world())
         .expect("a world is open");
      world.file().data().clone()
   }

   fn tileset(&self) -> Json {
      let world = self
         .window
         .game()
         .and_then(|game| game.world())
         .expect("a world is open");
      let tileset = world.tileset("plain").expect("the tileset is there");
      tileset.data().clone()
   }

   fn canvas(&mut self, id: &str) -> &mut dyn Canvas {
      let id = self.id(id);
      self.page().canvas(&id).expect("a canvas")
   }

   fn click(&mut self, id: &str, x: f64, y: f64, button: Button) {
      let canvas = self.canvas(id);
      canvas.size(200.0);
      canvas.pointer(Pointer::Press(button, x, y));
      canvas.pointer(Pointer::Release);
   }
}

/// A game around the small world, or without a world.
fn game(has_world: bool) -> Place {
   let place = small_world();
   let world = if has_world { r#""maps": "world.json","# } else { "" };
   place.write(
      "reference/project.json",
      &format!(r#"{{"schema": "capsule.project/1", {world} "name": "Small"}}"#),
   );
   place
}

#[test]
fn tells_that_a_small_world_compiles() {
   let place = game(true);
   let mut desk = Desk::open(&place.file("reference/project.json"), "levels");

   for _ in 0..LOOKS {
      desk.window.tick(0);

      if !desk.window.is_moving() {
         break;
      }

      std::thread::sleep(PAUSE);
   }

   assert_eq!(desk.window.status(), "world compiles");
   desk.window.command("world.validate");
   assert_eq!(desk.window.status(), "The world compiles.");
}

#[test]
fn edits_levels_and_takes_them_back() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "levels");
   desk.edit("levels", "1", 1, "cliff");
   assert_eq!(desk.window.status(), "");
   assert_eq!(desk.element("levels").rows[1].cells[1], "cliff");
   assert_eq!(
      desk.window.page().and_then(Page::undo_label),
      Some("Rename level".to_string())
   );
   desk.window.command("edit.undo");
   assert!(!desk.world().has("elevations"));
}

#[test]
fn keeps_every_tab_without_a_problem() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "tileset");

   for tab in [
      "levels",
      "movement_modes",
      "map_field",
      "behaviors",
      "doors_draw_order",
      "interactions",
      "tileset",
   ] {
      desk.show(tab);
      let form = desk.window.page().expect("a page is open").form();
      assert!(form.value.ends_with(tab), "{tab} is not a tab: {}", form.value);
      assert!(desk.window.take_ask().is_none());
   }
}

#[test]
fn names_fields_and_marks_maps() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "map_field");
   desk.press("add_name:1");
   desk.answer("name", " cave ");
   assert_eq!(desk.element("names:1").rows[0].key, "cave");
   desk.input("tags", Input::CheckRow("cave".to_string(), true));
   assert_eq!(desk.element("tags").rows[0].checked, Some(true));
   desk.set("names:1", "cave");
   desk.press("remove_name:1");
   let refused = desk.window.take_ask().expect("the refusal is told");
   assert!(refused.elements[0].label.contains("field"));

   desk.press("add_rule");
   desk.edit("rules", "0", 2, "black");
   assert_eq!(desk.element("rules").rows[0].cells[2], "black");
   desk.press("add_level");
   assert_eq!(desk.element("levels").rows.len(), 5);
}

#[test]
fn binds_doors_and_orders_objects() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "doors_draw_order");
   assert!(desk.element("verdict").label.starts_with("A is in front"));
   desk.set("metatile", "grass");
   desk.set("door", "door:wood");
   desk.press("add");
   assert_eq!(desk.element("bindings").value, "0");
   desk.set("metatile", "earth");
   desk.press("apply");
   assert_eq!(desk.element("bindings").rows[0].cells[1], "earth");
   desk.set("base:3", "4");
   assert_eq!(desk.element("base:3").value, "4");
   desk.press("reset");
   assert!(!desk.world().has("draw_order"));
   assert!(!desk.canvas("preview").draw(Default::default()).is_empty());
}

#[test]
fn stamps_tiles_on_metatiles() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "tileset");
   desk.click("maker", 10.0, 10.0, Button::Left);
   assert!(desk.window.status().starts_with("Pick a tile"));

   // The second tile of the sheet onto the first slot of "grass".
   desk.click("sheet", 30.0, 10.0, Button::Left);
   desk.click("maker", 10.0, 10.0, Button::Left);
   let first_tile = |desk: &Desk| {
      let tileset = desk.tileset();
      tileset.entries("metatiles")[0].entries("tiles")[0].clone()
   };
   assert_eq!(first_tile(&desk), "base:1".into());
   desk.canvas("maker").pointer(Pointer::Move(10.0, 10.0));
   assert!(desk.canvas("maker").key("H"));
   assert_eq!(first_tile(&desk), "base:1h".into());
   desk.click("maker", 10.0, 10.0, Button::Right);
   assert_eq!(first_tile(&desk), Json::Null);
   desk.window.command("edit.undo");
   assert_eq!(first_tile(&desk), "base:1h".into());

   desk.press("new_metatile");
   assert_eq!(desk.element("metatile_name").label, "Metatile: metatile");
   desk.press("delete_metatile");
   assert_eq!(desk.tileset().entries("metatiles").len(), 2);
}

#[test]
fn carries_tiles_from_the_sheet() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "tileset");
   let sheet = desk.canvas("sheet");
   sheet.pointer(Pointer::Press(Button::Left, 30.0, 10.0));
   assert!(sheet.carried().is_some());
   assert!(desk.canvas("metatile_list").carry_over(5.0, 5.0));
   desk.canvas("metatile_list").drop_carried(5.0, 5.0);
   assert_eq!(desk.tileset().entries("metatiles").len(), 3);
}

#[test]
fn animates_tiles() {
   let place = small_world();
   let mut desk = Desk::open(&place.file("world.json"), "tileset");
   desk.press("add_animation");
   desk.set("animation:period", "4");
   assert_eq!(desk.element("animation:period").value, "4");
   desk.set("use_targets", "true");
   desk.press("add_target");
   assert_eq!(desk.element("targets").rows.len(), 2);
   desk.edit("targets", "1", 1, "one");
   assert!(desk.window.status().starts_with("A target's first tile"));
   desk.edit("targets", "1", 1, "1");
   assert_eq!(desk.element("targets").rows[1].cells[1], "1");
   desk.set("play", "true");
   assert!(desk.window.is_moving());
   desk.show("levels");
   desk.show("tileset");
   assert_eq!(desk.element("play").value, "false");
   assert!(!desk.element("targets").value.contains(KEY_MARK));
}

#[test]
fn creates_a_world_for_a_game_without_one() {
   let place = game(false);
   let mut desk = Desk::open(&place.file("reference/project.json"), "");
   assert_eq!(
      desk.element("no_world_heading").label,
      "This game has no world yet"
   );
   desk.window.command("world.create");
   assert!(
      desk
         .window
         .status()
         .starts_with("Create a new world: new empty world")
   );
   assert!(place.file("data/world.json").is_file());
   assert_eq!(
      place.read("reference/project.json").text("maps"),
      Some("data/world.json")
   );
   assert!(!desk.window.is_dirty());
   desk.show("tileset");
   desk.press("new_tileset");
   desk.answer("name", "town");
   assert_eq!(desk.element("tilesets").value, "town");
}

#[test]
fn a_world_is_made_without_the_changes_that_are_not_wanted() {
   let place = game(false);
   let mut desk = Desk::open(&place.file("reference/project.json"), "");
   let written = place.read("reference/project.json");
   let project = desk.window.game().and_then(|game| game.project()).cloned();
   let project = project.expect("a game's manifest");
   let rename = |data: &mut Json| {
      data.set("name", "Other");
      Ok(())
   };
   project.edit("Rename", rename).expect("an edit");
   desk.window.command("world.create");
   let ask = desk.window.take_ask().expect("the changes are asked about");
   assert_eq!((ask.accept.as_str(), ask.other.as_str()), ("Save", "Don't save"));
   desk.window.answer(&ask.id, &Answer::Other);
   let after = place.read("reference/project.json");
   assert_eq!(after.text("name"), written.text("name"));
   assert_eq!(after.text("maps"), Some("data/world.json"));
   assert!(!desk.window.is_dirty());
}

#[test]
fn imports_the_ticked_maps() {
   let (place, other) = (small_world(), small_world());
   let mut desk = Desk::open(&place.file("world.json"), "levels");
   desk.window.command("world.import");
   let ask = desk.window.take_ask().expect("a file is asked for");
   assert_eq!(ask.kind, AskKind::OpenFile);
   desk
      .window
      .answer(&ask.id, &StudioWindow::path_answer(&other.file("world.json")));
   assert!(!desk.element("import_accept").enabled);
   desk
      .page()
      .input("import_maps", Input::CheckRow("house".to_string(), true));
   assert!(desk.element("preview").label.contains("map house: imported as"));
   desk.page().input("import_accept", Input::Press);
   assert!(desk.window.status().ends_with("(unsaved: Save all writes it)"));
   let chosen = desk.window.game().and_then(|game| game.chosen_map());
   assert_eq!(chosen.as_deref(), Some("house_2"));
}

#[test]
fn adds_a_world_from_elsewhere_to_a_game() {
   let (place, other) = (game(false), small_world());
   let mut desk = Desk::open(&place.file("reference/project.json"), "");
   desk.page().answer(
      "world.add_file",
      &StudioWindow::path_answer(&other.file("world.json")),
   );
   assert_eq!(
      desk.element("import_heading").label,
      "Add world to game: import into data/world.json"
   );
   assert!(!place.file("data/world.json").exists());
   desk.page().input("import_accept", Input::Press);
   assert!(place.file("data/world.json").is_file());
   assert_eq!(desk.world().entries("maps").len(), 0);
   assert!(desk.world().get("maps").is_some_and(|maps| maps.has("field")));
}

#[test]
fn settles_changes_before_another_world() {
   let (place, other) = (small_world(), small_world());
   let mut desk = Desk::open(&place.file("world.json"), "levels");
   desk.edit("levels", "1", 1, "cliff");
   desk.page().command("world.open");
   let ask = desk.window.take_ask().expect("unsaved changes are asked about");
   assert_eq!(ask.title, "Unsaved changes");
   desk.window.answer(&ask.id, &Answer::Other);
   let ask = desk.window.take_ask().expect("the world is asked for");
   assert_eq!(ask.title, "Open world");
   desk
      .window
      .answer(&ask.id, &StudioWindow::path_answer(&other.file("world.json")));
   assert!(!desk.window.is_dirty());
   assert_eq!(desk.element("levels").rows[1].cells[1], "level 1");
}

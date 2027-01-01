//! The World page's tabs for what is put on maps, and the map editor's tools for it, on a copy of the map sandbox.

mod common;

use std::fs;
use std::path::Path;
use std::rc::Rc;

use common::{Place, has_engine};
use studio_core::engine;
use studio_core::json::Json;
use studio_core::studio::{Button, Element, Input, Page, Pointer, StudioWindow, accepted};
use studio_core::worlds::World;

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// The world, from the engine's folder.
const WORLD: &str = "apps/sandbox_map/data/world.json";

/// A window with a tab of the World page in front, and the folder of its files.
struct Desk {
   window: StudioWindow,
   tab: String,
   _place: Place,
}

fn copy(from: &Path, to: &Path) {
   fs::create_dir_all(to).expect("a folder is made");

   for entry in fs::read_dir(from).expect("the folder is there").flatten() {
      let target = to.join(entry.file_name());

      if entry.path().is_dir() {
         copy(&entry.path(), &target);
      } else {
         fs::copy(entry.path(), target).expect("the file is copied");
      }
   }
}

impl Desk {
   /// Opens a copy of the sandbox; nothing without an engine.
   fn open(tab: &str) -> Option<Self> {
      if !has_engine() {
         return None;
      }

      let engine = engine::root().expect("an engine");
      let place = Place::new();

      for folder in ["apps/sandbox_map/data", "samples/starter"] {
         copy(&engine.join(folder), &place.file(folder));
      }

      let mut window = StudioWindow::new();
      window.open(&place.file(WORLD));
      assert!(window.page().is_some(), "{}", window.status());
      let mut desk = Self {
         window,
         tab: String::new(),
         _place: place,
      };
      desk.show(tab);
      Some(desk)
   }

   fn page(&mut self) -> &mut (dyn Page + 'static) {
      self.window.page_mut().expect("a page is open")
   }

   fn show(&mut self, tab: &str) {
      self.tab = tab.to_string();
      self
         .page()
         .input("tabs", Input::Value(format!("tab{TAB_MARK}{tab}")));
   }

   fn front(&self) -> String {
      let form = self.window.page().expect("a page").form();
      let tabs = form.find("tabs").expect("the tabs").value.clone();
      tabs.rsplit(TAB_MARK).next().unwrap_or_default().to_string()
   }

   fn element(&self, id: &str) -> Element {
      self.find(id).unwrap_or_else(|| panic!("no element {id}"))
   }

   fn find(&self, id: &str) -> Option<Element> {
      let form = self.window.page().expect("a page is open").form();
      form.find(&format!("{}{TAB_MARK}{id}", self.tab)).cloned()
   }

   fn input(&mut self, id: &str, input: Input) {
      let id = format!("{}{TAB_MARK}{id}", self.tab);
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

   /// Answers the question asked now.
   fn answer<const N: usize>(&mut self, values: [(&str, &str); N]) {
      let ask = self.window.take_ask().expect("a question is asked");
      self.window.answer(&ask.id, &accepted(values));
   }

   fn world(&self) -> Rc<World> {
      let game = self.window.game().expect("a game is open");
      game.world().expect("a world is open")
   }

   fn map(&self, name: &str) -> Json {
      self.world().map(name).expect("the map opens").data().clone()
   }

   fn undo(&mut self) {
      self.page().undo();
   }

   /// Clicks on a cell of the Map tab's map.
   fn click(&mut self, x: i32, y: i32) {
      let id = format!("map{TAB_MARK}map");
      let canvas = self.page().canvas(&id).expect("the map");
      let part = |place: i32| f64::from(place + 4) * 32.0 + 1.0;
      canvas.pointer(Pointer::Move(part(x), part(y)));
      canvas.pointer(Pointer::Press(Button::Left, part(x), part(y)));
      canvas.pointer(Pointer::Release);
   }

   fn rows(&self, id: &str) -> Vec<Vec<String>> {
      self.element(id).rows.into_iter().map(|row| row.cells).collect()
   }
}

// -- encounters -------------------------------------------------------------------------------------------------------

/// The tables of a map's encounter file.
fn tables(desk: &Desk, map: &str) -> Vec<Json> {
   use studio_core::map_contents::encounters::map_document;
   let file = map_document(&desk.world(), map).expect("the file opens");
   file.map_or_else(Vec::new, |file| file.data().entries("tables").to_vec())
}

#[test]
fn edits_the_encounters_of_a_map() {
   let Some(mut desk) = Desk::open("encounters") else {
      return;
   };
   desk.set("files", "hut");
   assert_eq!(desk.rows("tables").len(), 0);
   desk.press("add_table");
   assert_eq!(desk.rows("tables").len(), 1);
   desk.set("rate", "1/4");
   desk.set("label", "Dust");
   desk.press("add_entry");
   desk.press("add_entry");
   desk.edit("entries", "1", 1, "3-6");
   desk.edit("entries", "1", 2, "30");
   desk.edit("entries", "1", 3, "night");
   desk.set("entries", "1");
   desk.press("entry_up");

   let own = tables(&desk, "hut");
   assert_eq!(own[0].text("rate"), Some("1/4"));
   let first = &own[0].entries("entries")[0];
   assert_eq!(first.get("levels"), Some(&Json::array([3, 6])));
   assert_eq!(first.get("requires"), Some(&Json::array(["night"])));

   // Nothing needs the night: the other entry comes up always, until the box is ticked.
   assert_eq!(desk.rows("entries")[1][6], "100.0%");
   desk.set("preview:night", "true");
   assert_eq!(desk.rows("entries")[0][6], "75.0%");

   desk.edit("entries", "0", 1, "9-2");
   assert_eq!(desk.window.status(), "Levels: levels are 1-255, lowest first");
   assert!(desk.window.take_ask().is_some());

   for _ in 0..9 {
      desk.undo();
   }

   assert_eq!(tables(&desk, "hut").len(), 0);
}

#[test]
fn edits_methods_and_shared_tables() {
   let Some(mut desk) = Desk::open("encounters") else {
      return;
   };
   desk.press("add_method");
   desk.answer([("name", "lure"), ("trigger", "script")]);
   desk.set("methods", "walk");
   desk.press("rename_method");
   desk.answer([("name", "stroll")]);
   assert!(
      desk
         .rows("methods")
         .iter()
         .any(|row| row[0] == "stroll  (step: foot)")
   );
   let used = |table: &Json| table.text("method") == Some("stroll");
   assert!(tables(&desk, "meadow").iter().any(used));

   desk.set("files", "\u{0}shared");
   let count = desk.rows("tables").len();
   desk.press("add_shared");
   desk.answer([("name", "pond")]);
   assert_eq!(desk.rows("tables").len(), count + 1);
   assert_eq!(desk.element("tables").value, count.to_string());

   desk.set("files", "meadow");
   desk.set("tables", "0");
   desk.press("link_shared");
   desk.answer([("name", "pond")]);
   assert_eq!(tables(&desk, "meadow")[0].text("table"), Some("pond"));
   desk.press("unlink_shared");
   assert!(!tables(&desk, "meadow")[0].has("table"));
   desk.undo();
   desk.undo();
   assert_ne!(tables(&desk, "meadow")[0].text("table"), Some("pond"));
}

#[test]
fn shows_the_map_of_the_encounters() {
   let Some(mut desk) = Desk::open("encounters") else {
      return;
   };
   desk.set("files", "cave");
   desk.press("show_on_map");
   assert_eq!(desk.front(), "map");
   assert_eq!(
      desk.window.game().and_then(|game| game.chosen_map()).as_deref(),
      Some("cave")
   );
}

#[test]
fn paints_encounter_cells() {
   let Some(mut desk) = Desk::open("map") else {
      return;
   };
   desk.show_map("meadow");
   desk.set("tool:encounters/area", "true");
   desk.set("option:slot", "7");
   desk.click(1, 1);
   let cells = |desk: &Desk| studio_core::map_contents::encounters::slot_cells(&desk.map("meadow"));
   assert_eq!(cells(&desk).get(&7).map(Vec::len), Some(1));
   assert!(desk.element_text().contains("slot 7: no encounter table"));
   desk.undo();
   assert_eq!(cells(&desk).get(&7), None);
}

impl Desk {
   /// Shows a map in the Map tab.
   fn show_map(&mut self, name: &str) {
      let game = self.window.game().expect("a game is open").clone();
      game.choose_map(Some(name));
      self.page().shown();
   }

   /// What the map editor says about the cell under the mouse.
   fn element_text(&self) -> String {
      let page = self.window.page().expect("a page is open");
      let elements = page.hover_elements();
      elements.into_iter().map(|element| element.label).collect()
   }
}

// -- events -----------------------------------------------------------------------------------------------------------

#[test]
fn edits_the_events_of_a_map() {
   let Some(mut desk) = Desk::open("events") else {
      return;
   };
   desk.set("map", "meadow");
   let count = desk.rows("events").len();
   desk.press("add:warp");
   assert_eq!(desk.rows("events").len(), count + 1);
   desk.set("event:x", "2");
   desk.set("event:y", "3");
   desk.set("event:to", "cave");
   desk.set("event:trigger", "press");
   desk.set("event:direction", "left");
   desk.set("event:transition", "white");
   let warps = |desk: &Desk| {
      desk
         .map("meadow")
         .get("events")
         .map_or_else(Vec::new, |events| events.entries("warps").to_vec())
   };
   let own = warps(&desk).pop().expect("a warp");
   assert_eq!(own.get("at"), Some(&Json::array([2, 3])));
   assert_eq!(own.text("direction"), Some("left"));
   assert_eq!(
      desk.rows("events").iter().filter(|row| row[1] == "2,3").count(),
      1
   );

   desk.set("event:trigger", "step");
   let own = warps(&desk).pop().expect("a warp");
   assert!(!own.has("direction") && !own.has("trigger"));
   desk.press("remove");
   assert_eq!(desk.rows("events").len(), count);
   desk.undo();
   assert_eq!(desk.rows("events").len(), count + 1);

   desk.press("add_hook");
   desk.answer([("name", "tick"), ("period", "3")]);
   assert!(desk.window.status().contains("period must be a power of two"));
   desk.window.take_ask();
   desk.press("add_hook");
   desk.answer([("name", "tick"), ("period", "4")]);
   assert_eq!(
      desk.rows("hooks").pop(),
      Some(vec!["tick: every 4 steps".to_string()])
   );
}

#[test]
fn places_moves_and_removes_events_on_the_map() {
   let Some(mut desk) = Desk::open("map") else {
      return;
   };
   desk.show_map("meadow");
   desk.set("tool:events/events", "true");
   desk.set("option:kind", "trigger");
   desk.click(2, 2);
   let on = |desk: &Desk, x: i32, y: i32| {
      let map = desk.map("meadow");
      let cell = studio_core::worlds::Cell::new(x, y);
      studio_core::map_contents::events::events_at(&map, cell).len()
   };
   assert_eq!(on(&desk, 2, 2), 1);
   desk.set("option:action", "move");
   desk.click(1, 2);
   assert_eq!((on(&desk, 2, 2), on(&desk, 1, 2)), (0, 1));
   desk.show("events");
   assert_eq!(desk.element("event:x").value, "1");
   desk.show("map");
   desk.set("option:action", "remove");
   desk.click(1, 2);
   assert_eq!(on(&desk, 1, 2), 0);
   desk.undo();
   assert_eq!(on(&desk, 1, 2), 1);
}

// -- objects ----------------------------------------------------------------------------------------------------------

/// An object of a map by its name.
fn object(desk: &Desk, map: &str, name: &str) -> Json {
   let map = desk.map(map);
   let found = map
      .entries("objects")
      .iter()
      .find(|object| object.text("name") == Some(name));
   found.cloned().unwrap_or_else(|| panic!("no object {name}"))
}

#[test]
fn edits_the_objects_of_a_map() {
   let Some(mut desk) = Desk::open("objects") else {
      return;
   };
   desk.set("map", "showcase");
   let before = desk.map("showcase");
   let count = desk.rows("objects").len();
   desk.press("add");
   assert_eq!(desk.rows("objects").len(), count + 1);
   desk.set("object:name", "dancer");
   desk.set("object:x", "3");
   desk.set("object:movement", "turn");
   desk.set("args:count", "2");
   desk.set("args:table:0", "left");
   desk.set("args:delays", "short");
   desk.set("option:walk_anim", "false");
   desk.set("object:sight", "3");
   desk.set("object:until", "beat_rival");
   desk.set("object:self_switches", "true");
   let own = object(&desk, "showcase", "dancer");
   assert_eq!(own.entries("at")[0], Json::Integer(3));
   let settings = own.get("movement_args").expect("settings");
   assert_eq!(settings.get("choices"), Some(&Json::array(["left", "up"])));
   assert_eq!(settings.text("delays"), Some("short"));
   assert_eq!(
      own.get("options"),
      Some(&Json::object([("walk_anim", Json::Bool(false))]))
   );
   assert_eq!(
      own.get("spotter").and_then(|spotter| spotter.text("until")),
      Some("beat_rival")
   );

   desk.set("object:movement", "custom");
   desk.set("route:steps", "left 2\nfly");
   assert!(desk.element("route:verdict").label.starts_with("error: "));
   desk.set("route:steps", "left 2\n\n# back\nright 2");
   assert_eq!(desk.element("route:verdict").label, "The steps compile.");
   desk.set("route:skip", "true");
   desk.press("route:apply");
   let own = object(&desk, "showcase", "dancer");
   let route = own.get("route").expect("a route");
   assert_eq!(route.get("steps"), Some(&Json::array(["left 2", "right 2"])));
   assert_eq!(route.get("skip"), Some(&Json::Bool(true)));

   desk.press("remove");
   assert_eq!(desk.rows("objects").len(), count);

   while desk.window.page().expect("a page").undo_label().is_some() {
      desk.undo();
   }

   assert_eq!(desk.map("showcase"), before);
}

#[test]
fn edits_event_pages() {
   let Some(mut desk) = Desk::open("objects") else {
      return;
   };
   desk.set("map", "showcase");
   desk.set("objects", "0");
   desk.press("page_add");
   desk.set("when:flag", "");
   assert!(desk.window.take_ask().is_some());
   desk.set("self:B", "true");
   desk.set("when:flag", "");
   desk.set("when:var", "");
   desk.set("page:movement", "wander");
   desk.set("page:has_range", "true");
   desk.set("page:range_y", "4");
   let guide = object(&desk, "showcase", "guide");
   assert_eq!(guide.entries("pages")[0].get("range"), Some(&Json::array([1, 4])));
   desk.set("page:has_route", "true");
   desk.set("page:has_options", "true");
   desk.set("page_option:through", "true");
   desk.set("page:speed", "3");
   desk.press("page_add");
   desk.press("page_up");
   assert_eq!(desk.element("pages").value, "0");
   let guide = object(&desk, "showcase", "guide");
   let page = &guide.entries("pages")[1];
   assert_eq!(
      page.get("when").and_then(|when| when.get("self")),
      Some(&Json::from("B"))
   );
   assert!(!page.get("when").expect("conditions").has("persist"));
   assert_eq!(page.text("movement"), Some("custom"));
   assert_eq!(
      page.get("options").and_then(|options| options.get("through")),
      Some(&Json::Bool(true))
   );
   desk.set("pages", "1");
   desk.set("page:hidden", "true");
   assert!(!desk.element("page:speed").enabled);
   desk.press("page_remove");
   desk.press("page_remove");
   assert_eq!(desk.window.status(), "Remove page: no page is chosen");
   assert_eq!(object(&desk, "showcase", "guide").entries("pages").len(), 1);
}

#[test]
fn sets_the_object_view_of_a_map() {
   let Some(mut desk) = Desk::open("objects") else {
      return;
   };
   desk.set("map", "hut");
   desk.set("view", "true");
   desk.set("view:up", "5");
   desk.set("stacked", "true");
   let map = desk.map("hut");
   assert_eq!(map.get("object_view"), Some(&Json::array([9, 10, 5, 9])));
   assert_eq!(map.get("stacked_objects"), Some(&Json::Bool(true)));
   desk.set("view", "false");
   desk.set("stacked", "false");
   let map = desk.map("hut");
   assert!(!map.has("object_view") && !map.has("stacked_objects"));
}

#[test]
fn places_objects_on_the_map() {
   let Some(mut desk) = Desk::open("map") else {
      return;
   };
   desk.show_map("meadow");
   desk.set("tool:objects/objects", "true");
   let count = desk.map("meadow").entries("objects").len();
   desk.click(1, 1);
   let last = |desk: &Desk| desk.map("meadow").entries("objects").last().cloned();
   assert_eq!(
      last(&desk).and_then(|object| object.get("at").cloned()),
      Some(Json::array([1, 1]))
   );
   assert!(desk.element_text().contains(&format!("object {count} ")));
   desk.set("option:action", "move");
   desk.click(2, 1);
   assert_eq!(
      last(&desk).and_then(|object| object.get("at").cloned()),
      Some(Json::array([2, 1]))
   );

   // The tab shows the object the tool placed.
   desk.show("objects");
   assert_eq!(desk.element("objects").value, count.to_string());
   desk.show("map");
   desk.set("option:action", "remove");
   desk.click(2, 1);
   assert_eq!(desk.map("meadow").entries("objects").len(), count);
   desk.click(2, 1);
   assert_eq!(desk.window.status(), "No objects at 2,1");
}

// -- override sets ----------------------------------------------------------------------------------------------------

/// An override set of a map.
fn override_set(desk: &Desk, map: &str, name: &str) -> Json {
   use studio_core::map_contents::override_sets::find;
   find(&desk.map(map), name).expect("the set is there").clone()
}

/// The pixels of the picture of the shown set.
fn picture(desk: &mut Desk) -> Vec<u8> {
   let id = format!("overrides{TAB_MARK}preview");
   let canvas = desk.page().canvas(&id).expect("the picture");
   let mut pixels = Vec::new();
   canvas.sheet(&mut |image, _| pixels = image.rgba.clone());
   assert!(!pixels.is_empty());
   pixels
}

#[test]
fn edits_the_override_sets_of_a_map() {
   let Some(mut desk) = Desk::open("overrides") else {
      return;
   };
   desk.set("map", "showcase");
   assert_eq!(desk.element("sets").value, "garden");
   assert_eq!(desk.rows("sets"), [["garden: 3 cell(s) (garden_planted)"]]);
   assert_eq!(desk.rows("cells")[0], ["28,23", "0", "outdoor/flowers"]);
   assert_eq!(desk.element("problems").label, "");

   desk.press("add_set");
   desk.answer([("name", "pond")]);
   assert_eq!(desk.element("sets").value, "pond");
   assert_eq!(desk.rows("cells").len(), 1);

   // A flag is stored once it is chosen.
   desk.set("lasts", "flag");
   assert_eq!(desk.element("lasts").value, "flag");
   assert!(!override_set(&desk, "showcase", "pond").has("persist"));
   desk.set("which", "POND_FLOODED");
   assert_eq!(
      inside(&override_set(&desk, "showcase", "pond"), &["persist", "flag"]),
      Some("POND_FLOODED".into())
   );
   desk.set("lasts", "map");
   assert!(!override_set(&desk, "showcase", "pond").has("persist"));

   // Scripts name the set: it stays, and they follow its new name.
   desk.set("sets", "garden");
   desk.press("remove");
   assert_eq!(desk.rows("sets").len(), 2);
   desk.page().take_ask();
   desk.press("rename_set");
   desk.answer([("name", "orchard")]);
   assert_eq!(desk.element("sets").value, "orchard");
   let scripts = desk._place.file("apps/sandbox_map/data/scripts/sandbox.cscript");
   let text = fs::read_to_string(scripts).expect("the script is there");
   assert!(text.contains("override apply orchard;") && !text.contains("garden;"));
}

#[test]
fn repaints_the_cells_of_an_override_set() {
   let Some(mut desk) = Desk::open("overrides") else {
      return;
   };
   desk.set("map", "showcase");
   let before = override_set(&desk, "showcase", "garden");
   desk.set("layer", "1");
   desk.set("cells", "0\u{1E}1");
   desk.press("repaint");
   let set = override_set(&desk, "showcase", "garden");
   let layers = |set: &Json| -> Vec<i64> {
      let cells = set.entries("cells").iter();
      cells.map(|cell| cell.integer("layer").unwrap_or(0)).collect()
   };
   let mut found = layers(&set);
   found.sort_unstable();
   assert_eq!(found, [0, 1, 1]);
   desk.undo();
   assert_eq!(override_set(&desk, "showcase", "garden"), before);

   desk.set("cells", "2");
   desk.press("take_out");
   assert_eq!(
      override_set(&desk, "showcase", "garden").entries("cells").len(),
      2
   );
   desk.undo();

   // The picture shows the set, and the map without it.
   let applied = picture(&mut desk);
   desk.set("applied", "false");
   assert_ne!(picture(&mut desk), applied);
}

#[test]
fn paints_override_cells_on_the_map() {
   let Some(mut desk) = Desk::open("map") else {
      return;
   };
   desk.show_map("showcase");
   desk.set("tool:overrides/overrides", "true");
   desk.click(1, 1);
   assert!(desk.window.status().starts_with("Choose an override set"));

   desk.show("overrides");
   assert_eq!(desk.element("sets").value, "garden");
   desk.set("metatile", "outdoor/flowers");
   desk.show("map");
   desk.click(1, 1);
   let count = |desk: &Desk| override_set(desk, "showcase", "garden").entries("cells").len();
   assert_eq!(count(&desk), 4);
   assert!(
      desk
         .element_text()
         .contains("override set garden: layer 0 -> outdoor/flowers")
   );
   desk.set("option:action", "erase");
   desk.click(1, 1);
   assert_eq!(count(&desk), 3);
   desk.undo();
   assert_eq!(count(&desk), 4);
}

// -- locations --------------------------------------------------------------------------------------------------------

/// The world file.
fn world_file(desk: &Desk) -> Json {
   desk.world().file().data().clone()
}

/// A value inside a manifest.
fn inside(manifest: &Json, path: &[&str]) -> Option<Json> {
   let mut value = manifest;

   for key in path {
      value = value.get(key)?;
   }

   Some(value.clone())
}

#[test]
fn edits_the_banner_styles() {
   let Some(mut desk) = Desk::open("locations") else {
      return;
   };
   let before = world_file(&desk);
   desk.set("transition", "white");
   assert_eq!(world_file(&desk).text("transition"), Some("white"));
   desk.undo();
   assert_eq!(world_file(&desk), before);

   desk.set("styles", "sign");
   assert_eq!(desk.element("style:ink").value, "#302010");
   desk.set("style:ink", "#102030");
   desk.set("style:slide", "4");
   let style = |key: &str| ["banner_styles", "sign", key].map(str::to_string);
   let at = |desk: &Desk, key: &str| {
      let path = style(key);
      inside(&world_file(desk), &path.each_ref().map(String::as_str))
   };
   assert_eq!(at(&desk, "ink"), Some("#102030".into()));
   assert_eq!(at(&desk, "slide"), Some(4.into()));
   desk.set("style:ink", "");
   assert_eq!(at(&desk, "ink"), None);

   // Its locations follow a new name, and keep it from being removed.
   desk.set("style:name", "board");
   assert_eq!(desk.element("styles").value, "board");
   assert_eq!(
      inside(&world_file(&desk), &["locations", "meadow", "banner"]),
      Some("board".into())
   );
   desk.press("remove_style");
   assert_eq!(desk.rows("styles").len(), 2);
   desk.page().take_ask();
   desk.press("add_style");
   desk.answer([("name", "plain")]);
   assert_eq!(desk.element("styles").value, "plain");
   desk.press("remove_style");
   assert_eq!(desk.rows("styles").len(), 2);
}

#[test]
fn edits_the_locations() {
   let Some(mut desk) = Desk::open("locations") else {
      return;
   };
   assert!(desk.element("problems").label.contains("map hut: in no location"));
   desk.press("add_location");
   desk.answer([("key", "woods"), ("name", "Quiet Woods")]);
   assert_eq!(desk.element("locations").value, "woods");
   assert_eq!(desk.element("location:banner").value, "box");

   // A map goes into the location, and follows its new key.
   desk.set("map", "meadow");
   assert_eq!(desk.element("map_location").value, "meadow");
   desk.set("map_location", "woods");
   assert_eq!(desk.map("meadow").text("location"), Some("woods"));
   desk.set("location:key", "forest");
   assert_eq!(desk.element("locations").value, "forest");
   assert_eq!(desk.map("meadow").text("location"), Some("forest"));

   desk.set("location:name", "Old Forest");
   desk.set("location:banner", "");
   let forest = |desk: &Desk| inside(&world_file(desk), &["locations", "forest"]);
   assert_eq!(
      forest(&desk).and_then(|entry| entry.text("name").map(str::to_string)),
      Some("Old Forest".to_string())
   );
   assert!(!forest(&desk).is_some_and(|entry| entry.has("banner")));

   desk.press("remove_location");
   assert_eq!(forest(&desk), None);
   assert_eq!(desk.map("meadow").text("location"), None);
}

#[test]
fn edits_the_previews_of_a_location() {
   let Some(mut desk) = Desk::open("locations") else {
      return;
   };
   desk.set("locations", "cave");
   assert_eq!(desk.element("location:preview").value, "first");
   desk.set("location:preview", "always");
   assert_eq!(desk.element("location:preview").value, "always");

   // The first rule is the default: it is not stored.
   let shows = ["locations", "cave", "preview", "show"];
   assert_eq!(inside(&world_file(&desk), &shows), None);

   let sequence = desk
      ._place
      .file("apps/sandbox_map/data/sequences/cave_preview.json");
   desk.press("add_sequence");
   desk.answer([("path", &sequence.to_string_lossy())]);
   assert_eq!(desk.rows("sequences").len(), 2);
   desk.set("sequences", "1");
   assert_eq!(
      desk.element("location:sequence").value,
      "sequences/cave_preview.json"
   );
   desk.set("location:when", "night, ");
   assert_eq!(desk.element("location:when").value, "night");
   desk.undo();
   assert_eq!(desk.element("location:when").value, "");
   desk.press("remove_sequence");
   assert_eq!(desk.rows("sequences").len(), 1);
   desk.set("location:preview", "no preview");
   assert_eq!(
      inside(&world_file(&desk), &["locations", "cave", "preview"]),
      None
   );
}

//! The World page's own tabs on copies of the engine's worlds: what the Python editor's tests do with its panels.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use common::{Place, has_engine};
use studio_core::engine;
use studio_core::json::Json;
use studio_core::studio::{Element, Input, Page, Pointer, StudioWindow, accepted};
use studio_core::worlds::World;

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// The folders of the sandbox, the world's first.
const SANDBOX: [&str; 2] = ["apps/sandbox_map/data", "samples/starter"];

/// The folders of the map fixture.
const MAPS: [&str; 2] = ["tests/data/maps", "samples/starter"];

/// A window with a tab of the World page in front, and the folder of its files.
struct Desk {
   window: StudioWindow,
   tab: String,
   place: Place,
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
   /// Opens a copy of the world of the first of some folders; nothing without an engine.
   fn open(folders: &[&str], tab: &str) -> Option<Self> {
      if !has_engine() {
         return None;
      }

      let engine = engine::root().expect("an engine");
      let place = Place::new();

      for folder in folders {
         copy(&engine.join(folder), &place.file(folder));
      }

      let mut window = StudioWindow::new();
      window.open(&place.file(folders[0]).join("world.json"));
      assert!(window.page().is_some(), "{}", window.status());
      let mut desk = Self {
         window,
         tab: String::new(),
         place,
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

   fn id(&self, id: &str) -> String {
      format!("{}{TAB_MARK}{id}", self.tab)
   }

   fn find(&self, id: &str) -> Option<Element> {
      let form = self.window.page().expect("a page is open").form();
      form.find(&self.id(id)).cloned()
   }

   fn element(&self, id: &str) -> Element {
      self.find(id).unwrap_or_else(|| panic!("no element {id}"))
   }

   fn value(&self, id: &str) -> String {
      self.element(id).value
   }

   fn choices(&self, id: &str) -> Vec<String> {
      let choices = self.element(id).choices;
      choices.into_iter().map(|choice| choice.key).collect()
   }

   fn rows(&self, id: &str) -> Vec<Vec<String>> {
      self.element(id).rows.into_iter().map(|row| row.cells).collect()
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

   fn check(&mut self, id: &str, row: &str, on: bool) {
      self.input(id, Input::CheckRow(row.to_string(), on));
   }

   /// Answers the question asked now.
   fn answer(&mut self, name: &str, value: &str) {
      let ask = self.window.take_ask().expect("a question is asked");
      self.window.answer(&ask.id, &accepted([(name, value)]));
   }

   /// The text of the refusal that is told now.
   fn refusal(&mut self) -> String {
      let ask = self.window.take_ask().expect("a refusal is told");
      ask.elements[0].label.clone()
   }

   /// Presses a button, answers its question with a name.
   fn name(&mut self, button: &str, name: &str) {
      self.press(button);
      self.answer("name", name);
   }

   fn world(&self) -> Rc<World> {
      let game = self.window.game().expect("a game is open");
      game.world().expect("a world is open")
   }

   fn data(&self) -> Json {
      self.world().file().data().clone()
   }

   fn map(&self, name: &str) -> Json {
      self.world().map(name).expect("the map opens").data().clone()
   }

   fn undo(&mut self) {
      self.page().undo();
   }

   fn saved(&mut self, path: &str) -> Json {
      assert!(self.window.save(), "{}", self.window.status());
      self.place.read(path)
   }
}

// -- levels, movement modes, behaviors --------------------------------------------------------------------------------

#[test]
fn names_levels_and_movement_modes() {
   let Some(mut desk) = Desk::open(&SANDBOX, "levels") else {
      return;
   };
   assert_eq!(desk.rows("levels").len(), 16);
   desk.edit("levels", "15", 1, "overpass");
   desk.edit("levels", "3", 2, "overpass, 4");
   desk.edit("levels", "2", 4, "keep");
   let level = |desk: &Desk, place: usize| desk.data().entries("elevations")[place].clone();
   assert_eq!(level(&desk, 15).text("name"), Some("overpass"));
   let meets = Json::array([Json::from("overpass"), Json::from(4)]);
   assert_eq!(level(&desk, 3).get("meets"), Some(&meets));
   assert_eq!(desk.rows("levels")[3][3], "3, 4, 15");
   desk.undo();
   assert_eq!(level(&desk, 2).text("on_arrive"), Some("take"));

   desk.show("movement_modes");
   assert_eq!(desk.element("modes").rows.len(), 2);
   desk.name("add", "bike");
   assert_eq!(desk.value("modes"), "bike");
   desk.set("walk", "2");
   assert_eq!(desk.value("walk"), "2");
   desk.set("first_animation", "1");
   assert!(desk.refusal().contains("must be a multiple of 4"));
   desk.set("modes", "swim");
   desk.name("rename", "boat");
   let keys: Vec<String> = desk
      .element("modes")
      .rows
      .into_iter()
      .map(|row| row.key)
      .collect();
   assert_eq!(keys, ["foot", "boat", "bike"]);
   assert!(desk.element("enters").label.contains("water"));

   let saved = desk.saved("apps/sandbox_map/data/world.json");
   let vehicles = saved.entries("encounter_methods")[1].get("vehicles").cloned();
   assert_eq!(vehicles, Some(Json::array(["boat"])));
}

#[test]
fn sets_walls_kinds_and_turn_times() {
   let Some(mut desk) = Desk::open(&MAPS, "behaviors") else {
      return;
   };
   desk.set("behaviors", "fence_east");
   assert_eq!(desk.value("wall:right"), "true");
   desk.set("wall:down", "true");
   let data = desk.data();
   let fence = data
      .entries("behaviors")
      .iter()
      .find(|behavior| behavior.text("name") == Some("fence_east"));
   let walls = Json::array(["down", "right"]);
   assert_eq!(fence.and_then(|fence| fence.get("walls")), Some(&walls));
   desk.set("behaviors", "counter_top");
   assert_eq!(desk.value("kind"), "counter");

   desk.show("movement_modes");
   desk.set("modes", "trek");
   assert_eq!(desk.value("turn_frames"), "8");
   assert_eq!(desk.value("bumps"), "true");
   assert_eq!(desk.value("keeps_moving"), "true");
   desk.set("turn_frames", "4");
   assert_eq!(desk.value("turn_frames"), "4");
   assert!(desk.window.take_ask().is_none());
}

// -- field ------------------------------------------------------------------------------------------------------------

#[test]
fn sets_darkness_tags_and_flight_points() {
   let Some(mut desk) = Desk::open(&SANDBOX, "map_field") else {
      return;
   };
   desk.set("map", "cave");
   assert_eq!(desk.value("darkness"), "3");
   assert_eq!(desk.element("darkness").highest, 4);
   assert_eq!(desk.element("tags").rows[0].checked, Some(true));
   desk.press("add_level");
   assert_eq!(desk.element("darkness").highest, 5);
   desk.edit("levels", "5", 2, "12");
   assert_eq!(desk.rows("levels")[4][2], "12");
   desk.press("remove_level");
   desk.set("darkness", "1");
   desk.set("escape", "true");
   desk.check("tags", "dark", false);
   let cave = desk.map("cave");
   assert_eq!(cave.integer("darkness"), Some(1));
   assert_eq!(cave.get("escape_point"), Some(&Json::from(true)));
   assert!(cave.entries("tags").is_empty());

   desk.name("add_name:0", "boulder");
   desk.set("names:0", "bush");
   desk.name("rename_name:0", "shrub");
   assert_eq!(desk.rows("names:0"), [["shrub"], ["boulder"]]);
   desk.set("names:0", "shrub");
   desk.press("remove_name:0");
   assert_eq!(desk.refusal(), "'shrub' is used by showcase: bush");

   desk.name("new_flight", " pond ");
   desk.set("flights", "pond");
   desk.set("flight:x", "2");
   desk.set("flight:label", "Pond");
   let data = desk.data();
   let point = data.entries("flight_points").last().expect("a flight point");
   assert_eq!(
      (point.text("map"), point.integer("x"), point.text("label")),
      (Some("cave"), Some(2), Some("Pond"))
   );
   desk.press("remove_flight");
   assert_eq!(desk.rows("flights").len(), 3);
}

#[test]
fn sets_map_kinds_and_fade_rules() {
   let Some(mut desk) = Desk::open(&SANDBOX, "map_field") else {
      return;
   };
   desk.name("add_name:2", "town");
   desk.name("add_name:2", "cavern");
   desk.set("map", "cave");
   desk.set("map_kind", "cavern");
   desk.press("add_rule");
   desk.press("add_rule");
   desk.edit("rules", "1", 0, "cavern");
   desk.edit("rules", "1", 3, "black");
   let rule = |desk: &Desk, place: usize| desk.data().entries("fade_rules")[place].clone();
   assert_eq!(rule(&desk, 1).text("from"), Some("cavern"));
   assert!(!rule(&desk, 1).has("in"));
   desk.set("rules", "1");
   desk.press("rule_up");
   assert_eq!(desk.value("rules"), "0");

   desk.set("names:2", "cavern");
   desk.name("rename_name:2", "grotto");
   assert_eq!(desk.map("cave").text("kind"), Some("grotto"));
   assert_eq!(rule(&desk, 0).text("from"), Some("grotto"));
   desk.set("names:2", "grotto");
   desk.press("remove_name:2");
   assert!(!desk.refusal().is_empty());

   // A new rule is the chosen one, so Remove takes that one away again.
   desk.press("add_rule");
   assert_eq!(desk.value("rules"), "2");
   desk.press("remove_rule");
   assert_eq!(desk.rows("rules").len(), 2);
   assert_eq!(rule(&desk, 0).text("from"), Some("grotto"));
}

// -- doors, draw order, interactions ----------------------------------------------------------------------------------

#[test]
fn binds_doors_and_changes_the_draw_order() {
   let Some(mut desk) = Desk::open(&SANDBOX, "doors_draw_order") else {
      return;
   };
   assert_eq!(desk.rows("bindings"), [["outdoor", "hut_door", "door:HUT"]]);
   desk.set("tileset", "outdoor");
   desk.set("metatile", "flowers");
   desk.set("door", "door:HUT");
   desk.press("add");
   assert_eq!(desk.rows("bindings")[1], ["outdoor", "flowers", "door:HUT"]);
   desk.press("remove");
   assert_eq!(desk.rows("bindings").len(), 1);

   desk.set("row_a", "6");
   desk.set("row_b", "5");
   assert!(desk.element("verdict").label.starts_with("A is in front"));
   desk.set("level_b", "4");
   desk.set("base:3", "100");
   assert!(desk.element("verdict").label.starts_with("B is in front"));
   desk.press("reset");
   assert_eq!(desk.value("base:3"), "0");
   assert!(desk.element("verdict").label.starts_with("A is in front"));
}

#[test]
fn writes_cell_interactions() {
   let folders = ["tests/data/cell_interactions", "tests/data/doors_overrides"];
   let Some(mut desk) = Desk::open(&folders, "interactions") else {
      return;
   };
   assert_eq!(desk.rows("rules").len(), 7);
   assert!(
      desk
         .element("problems")
         .label
         .contains("the map compiler takes them")
   );
   assert_eq!(desk.value("script"), "use_pc");
   desk.set("rules", "1");
   assert_eq!(
      (desk.value("behavior"), desk.value("facing")),
      ("screen".into(), "up".into())
   );
   desk.set("behavior", "shelf");
   desk.set("script", "read");
   desk.set("facing", "left");
   desk.set("same_level", "true");
   desk.press("add");
   assert_eq!(desk.value("rules"), "2");
   desk.press("up");
   let rule = |desk: &Desk| {
      let data = desk.data();
      data.entries("interactions").get(1).cloned().expect("a rule")
   };
   assert_eq!(rule(&desk).text("facing"), Some("left"));
   desk.set("facing", "(any)");
   desk.press("apply");
   assert!(!rule(&desk).has("facing"));
   desk.set("script", "no_such_script");
   desk.press("apply");
   let problems = desk.element("problems").label;
   assert!(problems.contains("unknown script 'no_such_script'"), "{problems}");
   desk.undo();
   assert_eq!(rule(&desk).text("script"), Some("read"));
   desk.press("remove");
   assert_eq!(desk.rows("rules").len(), 7);

   desk.set("script", "");
   desk.press("add");
   assert!(desk.refusal().ends_with("a rule names its script"));
}

// -- events and objects -----------------------------------------------------------------------------------------------

#[test]
fn tells_which_scripts_may_wait() {
   let folders = ["tests/data/field_options", "tests/data/doors_overrides"];
   let Some(mut desk) = Desk::open(&folders, "events") else {
      return;
   };
   desk.set("map", "plain");
   desk.set("events", "trigger 0");
   assert_eq!(desk.value("event:run"), "immediate");
   assert!(desk.find("event:run_problem").is_none());
   desk.set("event:script", "pauses");
   assert!(desk.element("event:run_problem").label.contains("may wait"));
   desk.set("event:run", "step");
   assert!(
      !desk
         .map("plain")
         .get("events")
         .expect("events")
         .entries("triggers")[0]
         .has("run")
   );
}

#[test]
fn opens_warps_through_doors() {
   let Some(mut desk) = Desk::open(&MAPS, "events") else {
      return;
   };
   desk.set("map", "crowd");
   desk.set("events", "warp 1");
   assert_eq!(
      desk.choices("event:trigger"),
      ["step", "press", "arrow", "door", "none"]
   );
   desk.set("event:trigger", "door");
   desk.set("unpainted", "true");
   let crowd = desk.map("crowd");
   assert_eq!(
      crowd.get("events").expect("events").entries("warps")[1].text("trigger"),
      Some("door")
   );
   assert_eq!(crowd.get("unpainted_events"), Some(&Json::from(true)));

   let Some(mut desk) = Desk::open(&SANDBOX, "events") else {
      return;
   };
   desk.set("map", "showcase");
   desk.set("events", "warp 2");
   assert!(desk.choices("event:door").contains(&"door:HUT".to_string()));
   desk.set("event:door", "door:HUT");
   assert_eq!(
      desk
         .map("showcase")
         .get("events")
         .expect("events")
         .entries("warps")[2]
         .text("door"),
      Some("door:HUT")
   );
}

#[test]
fn settings_follow_the_movement() {
   let Some(mut desk) = Desk::open(&MAPS, "objects") else {
      return;
   };
   desk.set("map", "crowd");
   assert_eq!(desk.value("view"), "true");
   assert_eq!(desk.value("stacked"), "true");
   desk.set("objects", "1");
   assert_eq!(desk.value("args:count"), "2");
   desk.set("args:delays", "medium");
   let args = Json::object([("choices", Json::array(["down", "up"]))]);
   assert_eq!(
      desk.map("crowd").entries("objects")[1].get("movement_args"),
      Some(&args)
   );
   desk.set("view:left", "3");
   assert_eq!(desk.value("view:left"), "3");
   desk.set("objects", "0");
   assert!(desk.find("args:count").is_none());
}

// -- maps and tilesets ------------------------------------------------------------------------------------------------

#[test]
fn a_dictionary_is_every_metatile_or_a_list() {
   let Some(mut desk) = Desk::open(&MAPS, "map") else {
      return;
   };
   desk.set("maps", "map\u{1F}fixed_a");
   assert_eq!(desk.value("uses_all"), "true");
   let summary = desk.element("summary").label;
   assert!(summary.contains("every metatile of its tilesets"), "{summary}");
   assert!(summary.contains("/32 animations"), "{summary}");
   desk.set("uses_all", "false");
   assert!(!desk.map("fixed_a").entries("metatiles").is_empty());
   desk.undo();
   assert_eq!(desk.map("fixed_a").text("metatiles"), Some("all"));
   assert_eq!(desk.value("uses_all"), "true");
}

#[test]
fn edits_a_tileset_with_a_fixed_place() {
   /// The middle of the second bank's third color.
   const SWATCH: (f64, f64) = (70.0, 27.0);

   let Some(mut desk) = Desk::open(&MAPS, "tileset") else {
      return;
   };
   desk.set("tilesets", "fixed");
   assert_eq!(desk.value("place:tiles"), "8");
   let banks = desk.id("banks");
   let canvas = desk.page().canvas(&banks).expect("the banks");
   canvas.pointer(Pointer::Move(SWATCH.0, SWATCH.1));
   canvas.pointer(Pointer::Press(
      studio_core::studio::Button::Left,
      SWATCH.0,
      SWATCH.1,
   ));
   canvas.pointer(Pointer::Release);
   desk.answer("color", "#abcdef");
   desk.edit("entries", "0", 1, "5");
   assert_eq!(desk.rows("entries")[0][1], "5");
   desk.set("animations", "0");
   desk.set("animation:phase", "2");
   desk.set("animation:on_shift", "restart");

   let tileset = |desk: &Desk| {
      let world = desk.world();
      let tileset = world.tileset("fixed").expect("the tileset opens");
      tileset.data().clone()
   };
   let data = tileset(&desk);
   let bank = data.entries("palettes")[1].as_array().expect("a bank").to_vec();
   assert_eq!(bank[2], "#abcdef".into());
   assert_eq!(data.entries("animations")[0].integer("phase"), Some(2));
   assert_eq!(data.entries("animations")[0].text("on_shift"), Some("restart"));

   // The lowest phase is the automatic one: the manifest says nothing then.
   let lowest = desk.element("animation:phase").lowest.to_string();
   desk.set("animation:phase", &lowest);
   assert!(!tileset(&desk).entries("animations")[0].has("phase"));
}

#[test]
fn moves_the_targets_of_an_animation() {
   let Some(mut desk) = Desk::open(&SANDBOX, "tileset") else {
      return;
   };
   desk.set("tilesets", "outdoor");
   let tab = desk.id("animation_tab");
   desk.set("format_tabs", &tab);
   let place = |desk: &Desk, name: &str| {
      let rows = desk.rows("animations");
      rows
         .iter()
         .position(|row| row[0] == name)
         .unwrap_or_else(|| panic!("no {name} in {rows:?}"))
   };
   let flowers = place(&desk, "flowers");
   desk.set("animations", &flowers.to_string());
   assert_eq!(desk.rows("targets").len(), 4);
   assert!(!desk.element("animation:first").enabled);
   assert!(desk.element("target_info").label.contains("save"));
   desk.edit("targets", "1", 2, "3");
   assert_eq!(desk.rows("targets")[1][2], "3");

   let water = place(&desk, "water");
   desk.set("animations", &water.to_string());
   desk.set("use_targets", "true");
   assert_eq!(desk.rows("targets").len(), 1);
   desk.set("use_targets", "false");
   assert!(desk.rows("targets").is_empty());
}

/// A bitmap of 24 bits with one color, as other programs save it.
fn bitmap(side: u32, color: [u8; 3]) -> Vec<u8> {
   const HEADER: u32 = 54;
   let size = side * side * 3;
   let mut bytes = b"BM".to_vec();

   for word in [
      HEADER + size,
      0,
      HEADER,
      40,
      side,
      side,
      1 | 24 << 16,
      0,
      size,
      0,
      0,
      0,
      0,
   ] {
      bytes.extend(word.to_le_bytes());
   }

   let [red, green, blue] = color;
   bytes.extend([blue, green, red].repeat((side * side) as usize));
   bytes
}

#[test]
fn imports_sheets_of_other_formats() {
   let Some(mut desk) = Desk::open(&MAPS, "tileset") else {
      return;
   };
   let mut plain = b"P6 16 16 255\n".to_vec();
   plain.extend([32, 128, 32].repeat(16 * 16));
   let files = [
      ("one.bmp", bitmap(16, [64, 128, 200])),
      ("two.ppm", plain),
      ("bad.png", b"no image".to_vec()),
   ];

   for (name, bytes) in files {
      let path: PathBuf = desk.place.file(name);
      fs::write(&path, bytes).expect("the picture is written");
      desk.press("import_sheet");
      let ask = desk.window.take_ask().expect("a file is asked for");
      desk.window.answer(&ask.id, &StudioWindow::path_answer(&path));
   }

   assert!(desk.refusal().contains("bad.png"));
   assert_eq!(desk.value("sheets"), "two");
   let names: Vec<String> = desk
      .element("sheets")
      .rows
      .into_iter()
      .map(|row| row.key)
      .collect();
   assert_eq!(names, ["t", "frames", "one", "two"]);
   desk.press("from_blocks");
   assert_eq!(desk.window.status(), "1 metatiles added");
}

// -- encounters -------------------------------------------------------------------------------------------------------

#[test]
fn asks_before_entries_are_replaced() {
   let Some(mut desk) = Desk::open(&SANDBOX, "encounters") else {
      return;
   };
   desk.set("files", "cave");
   desk.press("add_table");
   desk.press("link_shared");
   desk.answer("name", "meadow_grass");
   assert!(
      desk.window.take_ask().is_none(),
      "an empty table has nothing to lose"
   );
   desk.press("unlink_shared");
   desk.press("link_shared");
   desk.answer("name", "meadow_grass");
   let ask = desk.window.take_ask().expect("the entries are asked about");
   assert_eq!(ask.accept, "Yes");
   assert!(desk.rows("tables")[0].iter().all(|cell| !cell.contains("shared")));
   desk.window.answer(&ask.id, &accepted([("", "")]));
   assert!(
      desk.rows("tables")[0]
         .iter()
         .any(|cell| cell.contains("shared meadow_grass"))
   );
}

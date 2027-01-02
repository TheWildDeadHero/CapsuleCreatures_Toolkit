//! What plugins add to the Studio's pages, on a copy of the engine's map sandbox with the engine's sample plugin.

mod common;

use std::fs;
use std::path::Path;

use common::{Place, has_engine};
use studio_core::json::{self, Json};
use studio_core::studio::{Element, Input, Kind, StudioWindow, accepted};

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

const GAME: &str = "apps/sandbox_map";
const PROJECT: &str = "apps/sandbox_map/reference/project.json";
const BATTLE: &str = "samples/starter/battle.json";
const SAMPLE: &str = "sample.party_moods";
const PARTY: &str = "Novice Kit";
const OTHER: &str = "Scholar Wen";

/// A plugin with panels and things for the map.
const PROBE: &str = r#"
from capsule_studio.plugins import native
from capsule_studio.plugins.registry import MapOverlay, MapTool


class Hello(native.NativePanel):
   """!A page."""

   def form(self):
      """!Its text."""
      return native.column("page", [native.text("hello", "Hello")])


class Settings(native.NativePanel):
   """!The brush's settings."""

   def __init__(self, host, brush):
      """!For a brush."""
      super().__init__(host)
      self.brush = brush

   def form(self):
      """!The word, and a button that changes the battle."""
      return native.row("page", [native.line("word", "Word", self.brush.word), native.button("battle", "Battle")])

   def handle(self, event):
      """!Takes them."""
      if event.id == "word":
         self.brush.word = event.value
         self.host.say(f"writes {event.value}")
      else:
         battle = self.host.document(self.host.game_file("battle"), "capsule.battle/1")
         self.host.edit("Name the battle", battle, lambda: battle.data.__setitem__("id", self.brush.word))


class Brush(MapTool):
   """!Writes a note into the map."""
   id = "brush"
   label = "Brush"
   tooltip = "Notes the cells"
   stroke = "rect"
   word = ""

   def options(self, host):
      """!Its settings."""
      return Settings(host, self)

   def apply(self, view, cells):
      """!Notes them."""
      data = view.doc.data
      view.edit("Note cells", lambda: data.__setitem__("editor", {"notes": self.word + str(len(cells))}))
      view.status(f"noted {len(cells)}")


class Shade(MapOverlay):
   """!Shades the cells of the first column."""
   id = "shade"
   title = "Shade"

   def prepare(self, view):
      """!The function for a cell."""
      return lambda x, y, cell: ((1, 2, 3, 4) if x == 0 else None, "s" if x == 0 else None)


def register(ctx):
   """!Adds them."""
   ctx.add_native_panel("acme-battle", "Acme battle", Hello, hosts=("battle-editor",))
   ctx.add_native_panel("acme-world", "Acme world", Hello, hosts=("studio",))
   ctx.add_native_panel("acme-assets", "Acme assets", Hello, hosts=("scene-editor",))
   ctx.add_map_tool(Brush())
   ctx.add_map_overlay(Shade())
   ctx.add_hover_text(lambda view, x, y, cell: f"acme {x},{y}")
"#;

struct Desk {
   window: StudioWindow,
   place: Place,
}

fn copy(from: &Path, to: &Path) {
   fs::create_dir_all(to).expect("the folder is made");

   for entry in fs::read_dir(from).expect("the folder is there") {
      let entry = entry.expect("an entry");
      let target = to.join(entry.file_name());

      if !entry.path().is_dir() {
         fs::copy(entry.path(), target).expect("the file is copied");
      } else if entry.file_name() != "__pycache__" {
         copy(&entry.path(), &target);
      }
   }
}

fn write(path: &Path, text: &str) {
   fs::create_dir_all(path.parent().expect("a folder")).expect("the folder is made");
   fs::write(path, text).expect("the file is written");
}

impl Desk {
   /// The sandbox with the sample plugin; nothing without an engine.
   fn open() -> Option<Self> {
      Self::open_with(|_, _| {})
   }

   fn open_with(prepare: impl FnOnce(&Place, &mut Json)) -> Option<Self> {
      if !has_engine() {
         return None;
      }

      let place = Place::new();
      let engine = studio_core::engine::root().expect("an engine");

      for part in [GAME, "samples/starter", "tests/data"] {
         copy(&engine.join(part), &place.file(part));
      }

      copy(
         &engine.join("samples/plugins/party_moods"),
         &place.file(GAME).join("plugins/party_moods"),
      );
      let project = place.file(PROJECT);
      let mut data = json::load(&project).expect("the project");
      data.set("plugins", Json::array(["plugins/party_moods"]));
      prepare(&place, &mut data);
      json::save(&project, &data).expect("the project is written");
      let mut window = StudioWindow::new();
      window.open(&project);
      Some(Self { window, place })
   }

   fn show(&mut self, tab: &str) {
      let tab = format!("tab{TAB_MARK}{tab}");
      self
         .window
         .page_mut()
         .expect("a page")
         .input("tabs", Input::Value(tab));
   }

   fn input(&mut self, id: &str, input: Input) {
      let id = format!("plugin-data{TAB_MARK}{id}");
      self.window.page_mut().expect("a page").input(&id, input);
   }

   fn set(&mut self, id: &str, value: &str) {
      self.input(id, Input::Value(value.to_string()));
   }

   fn press(&mut self, id: &str) {
      self.input(id, Input::Press);
   }

   fn element(&self, id: &str) -> Element {
      let id = format!("plugin-data{TAB_MARK}{id}");
      let form = self.window.page().expect("a page").form();
      form
         .find(&id)
         .unwrap_or_else(|| panic!("no element {id}"))
         .clone()
   }

   fn answer_path(&mut self, path: &Path) {
      let ask = self.window.take_ask().expect("a question is asked");
      let path = path.display().to_string();
      self.window.answer(&ask.id, &accepted([("path", path.as_str())]));
   }

   /// The block of a party as it is now, unsaved.
   fn party(&self, name: &str) -> Option<Json> {
      let game = self.window.game().expect("a game");
      let document = game
         .workspace()
         .find(&self.place.file(BATTLE))
         .expect("the battle");
      let data = document.data();
      let party = data
         .entries("parties")
         .iter()
         .find(|own| own.text("name") == Some(name));
      party?.get("ext")?.get(SAMPLE).cloned()
   }
}

fn block(text: &str) -> Option<Json> {
   Some(json::parse(text).expect("JSON"))
}

#[test]
fn blocks_are_added_changed_and_checked() {
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.show("plugin-data");
   assert_eq!(desk.element("plugin").value, SAMPLE);
   let points: Vec<String> = desk
      .element("point")
      .choices
      .into_iter()
      .map(|own| own.key)
      .collect();
   assert_eq!(points, ["party", "map", "cell"]);
   desk.set("records", PARTY);
   assert_eq!(
      desk.element("heading").label,
      format!("party {PARTY} has no block yet")
   );
   assert!(!desk.element("fields").enabled);
   desk.press("add");
   assert_eq!(desk.party(PARTY), block("{}"));
   desk.set("field.mood", "angry");
   desk.set("field.bonus", "6");
   assert_eq!(desk.party(PARTY), block(r#"{"mood": "angry", "bonus": 6}"#));
   assert_eq!(desk.element("problems").label, "No problems");
   assert!(
      desk
         .element("records")
         .rows
         .iter()
         .any(|row| row.cells[0] == format!("● {PARTY}"))
   );
   desk.set("field.rival", PARTY);

   // The checks of the connector itself run in Python.
   if studio_core::plugins::python::check().is_ok() {
      assert!(desk.element("problems").label.contains("its own rival"));
      desk.set("field.rival", OTHER);
      assert_eq!(desk.element("problems").label, "No problems");
      let preview = desk.element("preview_text").label;
      assert_eq!(
         preview,
         format!("{PARTY} fights angry.\nThe AI adds 6 to its scores.\nRival: {OTHER}.")
      );
   }

   desk.set("field.rival", "(none)");
   assert_eq!(
      desk.party(PARTY).expect("a block").get("rival"),
      Some(&Json::Null)
   );
   desk.window.page_mut().expect("a page").undo();
   assert_ne!(
      desk.party(PARTY).expect("a block").get("rival"),
      Some(&Json::Null)
   );
   desk.press("remove");
   assert_eq!(desk.party(PARTY), None);
}

#[test]
fn a_cell_gets_a_block() {
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.show("plugin-data");
   desk.set("point", "cell");
   desk.set("map", "cave");
   desk.set("x", "-3");
   desk.set("y", "-4");
   desk.press("go");
   assert_eq!(desk.element("heading").label, "cell cave@-3,-4 has no block yet");
   desk.press("add");
   assert!(desk.window.save());
   let map = json::load(&desk.place.file(GAME).join("data/maps/cave.json")).expect("the map");
   assert_eq!(
      map.get("cell_ext"),
      block(r#"{"sample.party_moods": [{"at": [-3, -4], "mood": "calm"}]}"#).as_ref()
   );
}

#[test]
fn files_are_exported_and_imported_in_one_step() {
   if studio_core::plugins::python::check().is_err() {
      return;
   }

   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.show("plugin-data");
   desk.set("records", PARTY);
   desk.press("add");
   desk.set("field.mood", "angry");
   let sheet = desk.place.file("moods.csv");
   desk.press("export");
   desk.answer_path(&sheet);
   assert_eq!(desk.window.status(), "Exported moods.csv");
   let text = fs::read_to_string(&sheet).expect("the sheet");
   assert!(text.contains(&format!("{PARTY},angry,0,")));
   write(
      &sheet,
      &text
         .replace(&format!("{PARTY},angry,0,"), &format!("{PARTY},,,"))
         .replace(&format!("{OTHER},,,"), &format!("{OTHER},cheerful,2,")),
   );
   desk.press("import");
   desk.answer_path(&sheet);
   assert_eq!(desk.window.status(), "Imported moods.csv: 2 record(s) changed");
   assert_eq!(desk.party(PARTY), None);
   assert_eq!(desk.party(OTHER), block(r#"{"mood": "cheerful", "bonus": 2}"#));
   desk.window.page_mut().expect("a page").undo();
   assert_eq!(desk.party(PARTY), block(r#"{"mood": "angry"}"#));
   assert_eq!(desk.party(OTHER), None);
}

#[test]
fn a_rename_follows_into_blocks() {
   let Some(mut desk) = Desk::open() else {
      return;
   };
   desk.show("plugin-data");
   desk.set("records", PARTY);
   desk.press("add");
   desk.set("field.rival", OTHER);
   assert!(desk.window.save());
   let battle = studio_core::battle::BattleProject::open(
      &desk.place.file(BATTLE),
      Some(desk.window.game().expect("a game").workspace()),
   )
   .expect("the battle");
   battle
      .step("Rename", || {
         battle.rename_entry(studio_core::battle::Kind::Parties, OTHER, "Wen")
      })
      .expect("it is renamed");
   assert_eq!(desk.party(PARTY).expect("a block").text("rival"), Some("Wen"));
}

#[test]
fn panels_tools_and_overlays_are_shown() {
   if studio_core::plugins::python::check().is_err() {
      return;
   }

   let desk = Desk::open_with(|place, project| {
      let folder = place.file(GAME).join("plugins/probe");
      write(
         &folder.join("plugin.json"),
         r#"{"schema": "capsule.plugin/1", "id": "acme.probe", "version": "2026.11.12.1080", "api": 4,
            "title": "Probe", "extension": {"module": "probe.studio"}}"#,
      );
      write(&folder.join("probe/__init__.py"), "");
      write(&folder.join("probe/studio.py"), PROBE);
      // A plugin whose page is written with Qt.
      let folder = place.file(GAME).join("plugins/windows");
      write(
         &folder.join("plugin.json"),
         r#"{"schema": "capsule.plugin/1", "id": "acme.windows", "version": "2026.11.12.1080", "api": 3,
            "extension": {"module": "windows.studio"}}"#,
      );
      write(&folder.join("windows/__init__.py"), "");
      write(
         &folder.join("windows/studio.py"),
         "def make(host):\n   from PySide6 import QtWidgets\n",
      );
      let plugins = ["plugins/probe", "plugins/windows", "plugins/none"];
      project.set("plugins", Json::array(plugins));
   });
   let Some(mut desk) = desk else {
      return;
   };
   let ask = desk.window.take_ask().expect("the plugin that is not there");
   assert!(ask.elements[0].label.starts_with("Some plugins were not loaded:"));
   let refused = "plugin acme.windows: windows/studio.py:2 imports PySide6; plugins describe their pages with the \
                  Extension API";
   assert!(
      ask.elements[0].label.contains(refused),
      "{}",
      ask.elements[0].label
   );
   desk.show("acme-world");
   let form = desk.window.page().expect("a page").form();
   let shown = form
      .find(&format!("acme-world{TAB_MARK}hello"))
      .expect("the text");
   assert_eq!(shown.label, "Hello");
   desk.show("map");
   let form = desk.window.page().expect("a page").form();
   let button = form
      .find(&format!("map{TAB_MARK}tool:acme.probe/brush"))
      .expect("the tool's button");
   assert_eq!(button.tip, "Notes the cells (extension acme.probe)");
   let plugins = studio_core::plugins::active().expect("plugins");
   let world = desk.window.game().expect("a game").world().expect("a world");
   let cells = [0, 1].map(|x| (studio_core::worlds::Cell::new(x, 2), 5));

   // The second question is about the world the Python side knows already.
   for _ in 0..2 {
      let shown = plugins
         .overlay(&world, "cave", "acme.probe/shade", &cells)
         .expect("an overlay");
      assert_eq!(shown.len(), 1);
      assert_eq!((shown[0].at, shown[0].color), (cells[0].0, Some([1, 2, 3, 4])));
   }

   assert_eq!(plugins.hover_texts(&world, "cave", cells[1].0, 5), ["acme 1,2"]);
   let said = plugins
      .use_tool(&world, "cave", &plugins.tools[0], &cells.map(|(at, _)| at))
      .expect("the tool works");
   assert_eq!(said, ["noted 2"]);
   let map = world.map("cave").expect("the map");
   assert_eq!(map.data().get("editor"), block(r#"{"notes": "2"}"#).as_ref());
   assert_eq!(map.undo_label().as_deref(), Some("Note cells"));
   map.undo();
   let pages = desk.window.pages();
   let battle = pages
      .iter()
      .find(|page| page.id() == "battle")
      .expect("the Battle page");
   let rows = battle
      .form()
      .find("battle.nav")
      .expect("the navigator")
      .rows
      .clone();
   assert!(
      rows
         .iter()
         .any(|row| row.key == "acme-battle" && row.cells[0] == "Acme battle")
   );
   assert!(rows.iter().any(|row| row.cells[0] == "Plugins"));
}

#[test]
fn a_tool_has_settings() {
   if studio_core::plugins::python::check().is_err() {
      return;
   }

   let desk = Desk::open_with(|place, project| {
      let folder = place.file(GAME).join("plugins/probe");
      write(
         &folder.join("plugin.json"),
         r#"{"schema": "capsule.plugin/1", "id": "acme.probe", "version": "2026.11.12.1080", "api": 4,
            "extension": {"module": "probe.studio"}}"#,
      );
      write(&folder.join("probe/__init__.py"), "");
      write(&folder.join("probe/studio.py"), PROBE);
      project.set("plugins", Json::array(["plugins/probe"]));
   });
   let Some(mut desk) = desk else {
      return;
   };
   desk.show("map");
   let setting = |name: &str| format!("map{TAB_MARK}option:{name}");
   let page = desk.window.page_mut().expect("a page");
   assert!(
      page.form().find(&setting("word")).is_none(),
      "another tool is chosen"
   );
   page.input(
      &format!("map{TAB_MARK}tool:acme.probe/brush"),
      Input::Value("true".into()),
   );
   page.input(&setting("word"), Input::Value("seen ".into()));
   assert_eq!(
      page.form().find(&setting("word")).expect("the field").value,
      "seen "
   );
   assert_eq!(page.take_status().as_deref(), Some("writes seen "));
   assert_eq!(page.undo_label(), None);
   page.input(&setting("battle"), Input::Press);
   assert_eq!(page.undo_label().as_deref(), Some("Name the battle"));
   page.undo();
   let plugins = studio_core::plugins::active().expect("plugins");
   let world = desk.window.game().expect("a game").world().expect("a world");
   plugins
      .use_tool(
         &world,
         "cave",
         &plugins.tools[0],
         &[studio_core::worlds::Cell::new(0, 2)],
      )
      .expect("the tool works");
   let map = world.map("cave").expect("the map");
   assert_eq!(map.data().get("editor"), block(r#"{"notes": "seen 1"}"#).as_ref());
}

/// Puts a plugin with these attach points into the game, in place of the sample.
fn with_connector(place: &Place, data: &mut Json, attached: &str) {
   let folder = place.file(GAME).join("plugins/probe");
   write(&folder.join("probe/__init__.py"), "");
   write(
      &folder.join("probe/connector.py"),
      &format!("def register(c):\n{attached}"),
   );
   write(
      &folder.join("plugin.json"),
      r#"{"schema": "capsule.plugin/1", "id": "acme.probe", "version": "2026.12.27.0600", "api": 3,
         "connector": {"module": "probe.connector"}}"#,
   );
   data.set("plugins", Json::array(["plugins/probe"]));
}

/// The blocks beside an object, as they are saved.
fn saved_blocks(object: &Json) -> Option<Json> {
   object.get("ext").cloned()
}

#[test]
fn decimals_json_and_the_battle_data_get_blocks() {
   if studio_core::plugins::python::check().is_err() {
      return;
   }

   let attached = "   c.attach('battle', c.block(scale=c.integer(1, 100, default=10)))\n   \
                   c.attach('item', c.block(base=c.number(0, 255, default=1), rule=c.json(default=None)))\n";
   let Some(mut desk) = Desk::open_with(|place, data| with_connector(place, data, attached)) else {
      return;
   };
   desk.show("plugin-data");
   desk.set("point", "item");
   let item = desk.element("records").rows[0].key.clone();
   desk.set("records", &item);
   desk.press("add");
   let base = desk.element("field.base");
   assert_eq!(
      (base.kind, base.digits, base.highest),
      (Kind::Decimal, 3, 255_000)
   );
   desk.set("field.base", "1.5");
   let first_item = |desk: &Desk| {
      let game = desk.window.game().expect("a game");
      let document = game
         .workspace()
         .find(&desk.place.file(BATTLE))
         .expect("the battle");
      let data = document.data();
      let items = data.entries("items");
      let own = items.iter().find(|own| own.text("name") == Some(&item)).cloned();
      saved_blocks(&own.expect("the item"))
   };
   assert_eq!(first_item(&desk), block(r#"{"acme.probe": {"base": 1.5}}"#));
   desk.set("field.base", "2");
   assert_eq!(
      first_item(&desk),
      block(r#"{"acme.probe": {"base": 2}}"#),
      "whole stays whole"
   );
   desk.set("field.base", "999");
   assert_eq!(desk.element("field.base").value, "255.000");
   desk.set("field.rule", "{\"a\": ");
   desk.press("apply.rule");
   assert!(desk.window.status().contains("not JSON") || desk.window.take_ask().is_some());
   desk.set("field.rule", "{\"a\": [1, 2]}");
   assert!(desk.element("field.rule").takes_enter);
   desk.input("field.rule", Input::Enter);
   assert_eq!(
      first_item(&desk),
      block(r#"{"acme.probe": {"base": 255, "rule": {"a": [1, 2]}}}"#)
   );

   desk.set("point", "battle");
   desk.set("records", "battle");
   desk.press("add");
   assert!(desk.window.save());
   let battle = json::load(&desk.place.file(BATTLE)).expect("the battle");
   assert_eq!(saved_blocks(&battle), block(r#"{"acme.probe": {}}"#));
}

#[test]
fn the_bestiary_and_its_areas_get_blocks() {
   if studio_core::plugins::python::check().is_err() {
      return;
   }

   let attached = "   c.attach('bestiary', c.block(source=c.text(20, default='')))\n   \
                   c.attach('area', c.block(section=c.integer(0, 255, default=0)))\n";
   let Some(mut desk) = Desk::open_with(|place, data| with_connector(place, data, attached)) else {
      return;
   };
   let path = desk.place.file(GAME).join("data/bestiary.json");
   let areas = json::load(&path).expect("the bestiary");
   let area = areas.entries("areas")[0]
      .text("name")
      .expect("a name")
      .to_string();
   desk.show("plugin-data");
   desk.set("point", "area");
   desk.set("records", &area);
   desk.press("add");
   desk.set("field.section", "7");
   desk.set("point", "bestiary");
   desk.set("records", "bestiary");
   desk.press("add");
   assert!(desk.window.save());
   let saved = json::load(&path).expect("the bestiary");
   assert_eq!(
      saved_blocks(&saved.entries("areas")[0]),
      block(r#"{"acme.probe": {"section": 7}}"#)
   );
   assert_eq!(saved_blocks(&saved), block(r#"{"acme.probe": {}}"#));
}

#[test]
fn plugin_data_hides_without_connectors() {
   let has_tab = |desk: &Desk| {
      let form = desk.window.page().expect("a page").form();
      let tabs = form.find("tabs").expect("the tabs");
      let id = format!("tab{TAB_MARK}plugin-data");
      tabs.children.iter().any(|tab| tab.id == id)
   };
   let Some(with) = Desk::open() else {
      return;
   };
   assert!(has_tab(&with));
   let without = Desk::open_with(|_, data| data.set("plugins", Json::array(Vec::<Json>::new())));
   assert!(!has_tab(&without.expect("an engine")));
}

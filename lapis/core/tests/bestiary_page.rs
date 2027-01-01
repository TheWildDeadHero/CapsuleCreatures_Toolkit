//! The Bestiary tab of the World page, on a copy of the engine's bestiary sandbox.

mod common;

use std::fs;

use common::{Place, engine_apps, has_engine};
use studio_core::json::Json;
use studio_core::studio::{Element, Input, Pointer, Rect, StudioWindow, accepted};

/// Between a tab's name and an element's.
const TAB_MARK: char = '\u{1D}';

/// Between a parameter and a flag in the name of a flag's check box.
const FLAG_MARK: char = '\u{1F}';

const PROJECT: &str = "apps/sandbox_bestiary/reference/project.json";

struct Desk {
   window: StudioWindow,
   place: Place,
}

impl Desk {
   /// The sandbox's Bestiary tab with one of its tabs in front; nothing without an engine.
   fn open(tab: &str) -> Option<Self> {
      Self::open_changed(tab, |_| {})
   }

   fn open_changed(tab: &str, prepare: impl FnOnce(&Place)) -> Option<Self> {
      if !has_engine() {
         return None;
      }

      let place = engine_apps(&["sandbox_bestiary"]);
      prepare(&place);
      let mut window = StudioWindow::new();
      window.open(&place.file(PROJECT));
      let mut desk = Self { window, place };
      let world_tab = format!("tab{TAB_MARK}bestiary");
      desk
         .window
         .page_mut()
         .expect("a page")
         .input("tabs", Input::Value(world_tab));
      desk.set("tabs", &format!("part.{tab}"));
      Some(desk)
   }

   fn input(&mut self, id: &str, input: Input) {
      let id = format!("bestiary{TAB_MARK}{id}");
      self.window.page_mut().expect("a page").input(&id, input);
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

   fn answer<const N: usize>(&mut self, values: [(&str, &str); N]) {
      let ask = self.window.take_ask().expect("a question is asked");
      self.window.answer(&ask.id, &accepted(values));
   }

   fn find(&self, id: &str) -> Option<Element> {
      let form = self.window.page().expect("a page").form();
      form.find(&format!("bestiary{TAB_MARK}{id}")).cloned()
   }

   fn element(&self, id: &str) -> Element {
      self.find(id).unwrap_or_else(|| panic!("no element {id}"))
   }

   fn label(&self, id: &str) -> String {
      self.element(id).label
   }

   fn cells(&self, id: &str, row: usize) -> Vec<String> {
      self.element(id).rows[row].cells.clone()
   }

   fn bestiary(&self) -> Json {
      let game = self.window.game().expect("a game");
      let path = self.place.file("apps/sandbox_bestiary/data/bestiary.json");
      let document = game.workspace().find(&path).expect("the bestiary is open");
      document.data().clone()
   }

   fn value(&self, entry: &str, parameter: &str) -> Option<Json> {
      self.bestiary().get("values")?.get(entry)?.get(parameter).cloned()
   }

   fn undo(&mut self) {
      self.window.command("edit.undo");
   }
}

fn names<const N: usize>(names: [&str; N]) -> Json {
   Json::array(names)
}

#[test]
fn entries_are_edited_in_the_table_and_beside_it() {
   let Some(mut desk) = Desk::open("entries") else {
      return;
   };
   assert_eq!(
      desk.label("heading"),
      "bestiary.json: 8 entries, 2 dexes, 9 parameters, 4 areas; species from battle.json"
   );
   assert_eq!(desk.label("problems"), "The bestiary compiles.");
   let table = desk.element("entries");
   assert_eq!(table.columns[..4], ["#", "Key", "Species", "category (text)"]);
   assert_eq!(
      desk.cells("entries", 0)[..4],
      ["1", "sproutle", "Sproutle", "Seed"]
   );

   desk.edit("entries", "sproutle", 4, "0x10");
   assert_eq!(desk.value("sproutle", "height"), Some(16.into()));
   desk.edit("entries", "sproutle", 4, "tall");
   assert_eq!(desk.window.status(), "height: a number, got 'tall'");
   desk.edit("entries", "sproutle", 4, "5000");
   assert_eq!(desk.value("sproutle", "height"), Some(16.into()));
   assert!(desk.window.take_ask().is_some(), "the refusal is told");
   desk.undo();
   assert_eq!(desk.value("sproutle", "height"), Some(4.into()));

   desk.set("entries", "sproutle");
   let height = desk.element("value:height");
   assert_eq!((height.lowest, height.highest), (0, 1023));
   desk.input(
      &format!("flag:marks{FLAG_MARK}flies"),
      Input::Value("true".to_string()),
   );
   assert_eq!(
      desk.value("sproutle", "marks"),
      Some(names(["footprint", "flies"]))
   );
   desk.press("clear:marks");
   assert_eq!(desk.value("sproutle", "marks"), None);
   desk.set("value:rival", "-");
   assert_eq!(desk.value("sproutle", "rival"), None);

   desk.press("add");
   desk.answer([("name", "sprig")]);
   assert_eq!(desk.cells("entries", 1)[..3], ["2", "sprig", "-"]);
   desk.edit("entries", "sprig", 2, "Emberkit");
   desk.press("down");
   assert_eq!(desk.cells("entries", 2)[..3], ["3", "sprig", "Emberkit"]);
   desk.edit("entries", "sprig", 1, "twig");
   desk.press("remove");
   assert_eq!(desk.element("entries").rows.len(), 8);
   desk.undo();
   assert_eq!(desk.cells("entries", 2)[1], "twig");
   assert!(desk.window.save());
   let saved = desk.place.read("apps/sandbox_bestiary/data/bestiary.json");
   assert_eq!(saved, desk.bestiary());
}

#[test]
fn dexes_number_entries_in_their_own_order() {
   let Some(mut desk) = Desk::open("dexes") else {
      return;
   };
   assert_eq!(desk.element("every").value, "true");
   desk.set("dexes", "valley");
   assert_eq!(desk.element("every").value, "false");
   assert_eq!(desk.cells("dex_entries", 0), ["1. tidepup  (Tidepup)"]);
   desk.set("dex_entries", "tidepup");
   desk.set("outside", "starmote");
   desk.press("add_entry");
   assert_eq!(desk.cells("dex_entries", 1), ["2. starmote  (Starmote)"]);
   desk.press("entry_down");
   assert_eq!(desk.cells("dex_entries", 0), ["1. starmote  (Starmote)"]);
   desk.press("take_out");
   assert_eq!(desk.element("dex_entries").rows.len(), 5);
   desk.set("every", "true");
   assert_eq!(desk.element("dex_entries").rows.len(), 8);
   desk.press("rename");
   desk.answer([("name", "dale")]);
   assert_eq!(desk.element("dexes").value, "dale");
   desk.press("remove");
   desk.press("remove");
   assert_eq!(desk.element("dexes").rows.len(), 1, "one dex stays");
}

#[test]
fn parameters_have_the_settings_of_their_kind() {
   let Some(mut desk) = Desk::open("parameters") else {
      return;
   };
   desk.set("parameters", "height");
   assert_eq!(desk.element("setting:bits").value, "10");
   assert!(desk.find("setting:flags").is_none());
   desk.set("setting:bits", "many");
   desk.press("apply");
   assert_eq!(desk.window.status(), "Apply: bits: a whole number, got 'many'");
   desk.set("setting:bits", "12");
   desk.set("setting:default", "7");
   desk.press("apply");
   let height = desk.bestiary().entries("parameters")[1].clone();
   assert_eq!(height.get("bits"), Some(&12.into()));
   assert_eq!(height.get("default"), Some(&7.into()));
   assert_eq!(height.get("storage"), None, "the default storage is not written");

   desk.set("kind", "text");
   desk.press("apply");
   assert!(desk.window.take_ask().is_some(), "numbers are no texts");
   desk.set("drop", "true");
   desk.press("apply");
   assert_eq!(
      desk.bestiary().entries("parameters")[1].text("kind"),
      Some("text")
   );
   assert_eq!(desk.value("sproutle", "height"), None);

   desk.press("add");
   desk.answer([("name", "shiny"), ("kind", "number")]);
   assert_eq!(desk.element("parameters").value, "shiny");
   desk.press("remove");
   assert_eq!(desk.element("parameters").rows.len(), 9);
}

#[test]
fn areas_group_maps() {
   let Some(mut desk) = Desk::open("areas") else {
      return;
   };
   desk.set("areas", "pond");
   desk.input("maps", Input::CheckRow("pond".to_string(), false));
   assert_eq!(
      desk.label("unplaced"),
      "Maps with encounter tables in no area: pond"
   );
   desk.undo();
   assert_eq!(desk.label("unplaced"), "");
   desk.press("rename");
   desk.answer([("name", "lake")]);
   assert_eq!(desk.element("areas").value, "lake");
   desk.press("up");
   assert_eq!(desk.cells("areas", 0), ["lake"]);
}

#[test]
fn a_habitat_follows_tables_overrides_and_tiers() {
   let Some(mut desk) = Desk::open("habitat") else {
      return;
   };
   desk.set("habitat_entries", "sproutle");
   assert_eq!(desk.cells("areas", 0)[3], "yes");
   desk.edit("areas", "meadow", 2, "take out");
   assert_eq!(desk.cells("areas", 0)[2..4], ["take out", ""]);
   desk.edit("areas", "ridge", 2, "add");
   assert_eq!(desk.cells("areas", 3)[2..4], ["add", "yes"]);
   assert!(
      desk.label("result").contains("ridge (added)"),
      "{}",
      desk.label("result")
   );
   desk.set("hidden", "true");
   assert_eq!(desk.label("result"), "Habitat: hidden");
   desk.undo();
   desk.edit("areas", "meadow", 2, "-");

   desk.set("views", "view.map");
   assert!(desk.window.is_moving(), "the maps are drawn while they show");

   while desk.window.is_moving() {
      desk.window.tick(0);
   }

   let id = format!("bestiary{TAB_MARK}habitat_map");
   let canvas = desk
      .window
      .page_mut()
      .and_then(|page| page.canvas(&id))
      .expect("the maps");
   let (w, h) = canvas.size(300.0);
   assert_eq!(w, 224.0);
   assert!(canvas.draw(Rect::new(0.0, 0.0, w, h)).len() > 8);
   canvas.pointer(Pointer::Move(20.0, 20.0));
   assert!(
      desk.label("hovered").contains(": tier "),
      "{}",
      desk.label("hovered")
   );

   desk.set("views", "view.tiers");
   desk.edit("tiers", "rare", 0, "scarce");
   desk.edit("tiers", "uncommon", 1, "1/4");
   assert_eq!(desk.cells("tiers", 1), ["uncommon", "1/4"]);
   desk.edit("tiers", "uncommon", 1, "much");
   assert!(desk.window.take_ask().is_some());
   desk.press("tier_clear");
   assert_eq!(
      desk.label("tiers_state"),
      "No tiers: the habitat's records carry none (Add tier...)."
   );
   desk.press("tier_add");
   desk.answer([("name", "any"), ("least", "0")]);
   assert_eq!(desk.element("tiers").rows.len(), 1);
}

#[test]
fn habitats_are_rolled_up_by_level() {
   let tree = |place: &Place| {
      let path = "apps/sandbox_bestiary/data/world.json";
      let mut world = place.read(path);
      let tree = r#"[{"name": "island", "regions": [{"name": "south", "subregions": [
         {"name": "fields", "maps": ["meadow_east", "meadow_west"]}, {"name": "shore", "maps": ["pond", "house"]}]},
         {"name": "north", "subregions": [{"name": "depths", "maps": ["cave"]}]}]}]"#;
      world.set("worlds", studio_core::json::parse(tree).expect("a tree"));
      place.write(path, &studio_core::json::format(&world));
   };
   let Some(mut desk) = Desk::open_changed("habitat", tree) else {
      return;
   };
   desk.set("habitat_entries", "sproutle");
   desk.set("views", "view.levels");
   assert_eq!(desk.label("levels_note"), "", "{}", desk.label("note"));
   assert_eq!(
      desk.cells("levels", 0),
      ["world", "island", "yes", "meadow, pond, cave"]
   );
}

#[test]
fn reveal_rules_are_edited_and_previewed() {
   let Some(mut desk) = Desk::open("reveal") else {
      return;
   };
   assert_eq!(desk.cells("rules", 0), ["1", "category, habitat", "seen"]);
   desk.input("subjects", Input::CheckRow("height".to_string(), true));
   desk.set("when", "caught, met>=3");
   desk.press("apply");
   assert_eq!(
      desk.cells("rules", 0),
      ["1", "category, height, habitat", "caught, met>=3"]
   );
   desk.set("when", "sometimes");
   desk.press("apply");
   assert!(desk.window.status().starts_with("Reveal rule: "));
   desk.set("state", "caught");
   desk.set("counters", "met=3");
   assert!(desk.label("preview").starts_with("Shows: category, height, "));
   desk.set("counters", "met");
   assert_eq!(desk.label("preview"), "'met': COUNTER=N with a whole number");
   desk.press("down");
   assert_eq!(desk.element("rules").value, "1");
   desk.press("add");
   assert_eq!(desk.element("rules").value, "4");
   desk.press("remove");
   assert_eq!(desk.element("rules").rows.len(), 4);
}

#[test]
fn research_and_held_items_show_what_the_engine_computes() {
   let Some(mut desk) = Desk::open("research") else {
      return;
   };
   assert_eq!(
      desk.cells("tasks", 0),
      ["1", "sightings", "seen", "met", "1, 2, 5", "10", "", ""]
   );
   desk.set("counters", "met=2, defeated=1");
   assert_eq!(
      desk.label("preview"),
      "sightings: met 2, steps 2 of 3, 20 points\ndefeats: defeated 1, steps 1 of 2, 10 points\n30 points: level 1 \
       of 3"
   );
   desk.set("steps", "1, 4");
   desk.set("task_name", "looks");
   desk.press("apply");
   assert_eq!(desk.cells("tasks", 0)[1..5], ["looks", "seen", "met", "1, 4"]);
   desk.press("add");
   assert!(
      desk
         .window
         .status()
         .starts_with("Add task: every counter has a task")
   );
   desk.set("levels", "5, 1");
   desk.press("set_levels");
   assert!(desk.window.take_ask().is_some());

   desk.set("tabs", "part.held_items");
   desk.set("held_entries", "tidepup");
   assert_eq!(desk.element("held").rows.len(), 2);
   desk.set("held_entries", "sproutle");
   assert_eq!(
      desk.label("note"),
      "The entry's species lists no unowned held items (or it has no species)."
   );
}

#[test]
fn a_game_without_a_bestiary_gets_one() {
   let drop = |place: &Place| {
      let mut project = place.read(PROJECT);
      project.remove("bestiary");
      place.write(PROJECT, &studio_core::json::format(&project));
      fs::remove_file(place.file("apps/sandbox_bestiary/data/bestiary.json")).expect("it goes");
   };
   let Some(mut desk) = Desk::open_changed("entries", drop) else {
      return;
   };
   assert_eq!(
      desk.label("heading"),
      "the game names no bestiary (New bestiary... makes one)"
   );
   desk.press("create");
   assert_eq!(
      desk.window.status(),
      "New bestiary bestiary.json (unsaved: Save all writes it and project.json)"
   );
   assert!(desk.element("entries").rows.len() > 8);
   assert!(desk.window.save());
   let project = desk.place.read(PROJECT);
   assert_eq!(project.text("bestiary"), Some("data/bestiary.json"));
   desk.undo();
   assert!(desk.find("entries").is_none(), "undone, the game has none again");
}

/// A plugin with an importer, a check and a tab for the bestiary.
const PROBE: &str = r#"
from capsule_studio.plugins import native
from capsule_studio.plugins.registry import BestiaryImporter, Diagnostic


class Notes(BestiaryImporter):
   """!Adds an area for each line."""
   id = "areas"
   title = "Areas of a list"
   description = "A name per line"
   file_filter = "Lists (*.txt);;All files (*)"

   def run(self, bestiary, data, source, options):
      """!Imports."""
      names = source.read_text().split()
      data.setdefault("areas", []).extend({"name": name, "maps": []} for name in names)
      return [f"{len(names)} area(s)", "done"]


def check(bestiary):
   """!Finds the areas called bad."""
   return [Diagnostic("warning", "a bad area") for area in bestiary.areas() if area["name"] == "bad"]


class Areas(native.NativePanel):
   """!The names of the areas, and a button that removes the last."""

   def form(self):
      """!Called as the page's own elements."""
      names = [area["name"] for area in self.host.bestiary().areas()]
      return native.column("tabs", [native.text("problems", " ".join(names)), native.button("create", "Remove")])

   def handle(self, event):
      """!Removes it."""
      document = self.host.bestiary().doc
      self.host.edit("Remove an area", document, lambda: document.data["areas"].pop())


def register(ctx):
   """!Adds them."""
   ctx.add_bestiary_importer(Notes())
   ctx.add_bestiary_validator(check)
   ctx.add_bestiary_tab("acme-tab", "Acme tab", Areas)
"#;

#[test]
fn plugins_add_importers_checks_and_tabs() {
   if studio_core::plugins::python::check().is_err() {
      return;
   }

   let add = |place: &Place| {
      const PLUGIN: &str = "apps/sandbox_bestiary/plugins/probe";
      fs::create_dir_all(place.file(PLUGIN).join("probe")).expect("the plugin's folder");
      let manifest = r#"{"schema": "capsule.plugin/1", "id": "acme.probe", "version": "2026.11.12.1080", "api": 4,
         "title": "Probe", "extension": {"module": "probe.studio"}}"#;
      place.write(&format!("{PLUGIN}/plugin.json"), manifest);
      place.write(&format!("{PLUGIN}/probe/__init__.py"), "");
      place.write(&format!("{PLUGIN}/probe/studio.py"), PROBE);
      let mut project = place.read(PROJECT);
      project.set("plugins", Json::array(["plugins/probe"]));
      place.write(PROJECT, &studio_core::json::format(&project));
   };
   let Some(mut desk) = Desk::open_changed("areas", add) else {
      return;
   };
   assert_eq!(desk.label("problems"), "The bestiary compiles.");
   let count = desk.bestiary().entries("areas").len();
   let list = desk.place.file("areas.txt");
   fs::write(&list, "good bad").expect("the list");
   let importers = desk.element("import").items;
   assert_eq!(importers[0].label, "Areas of a list");
   desk.set("import", &importers[0].id);
   desk.answer([("path", &list.display().to_string())]);
   assert_eq!(desk.window.status(), "2 area(s); done");
   assert_eq!(desk.bestiary().entries("areas").len(), count + 2);
   assert!(
      desk.label("problems").contains("warning: a bad area"),
      "{}",
      desk.label("problems")
   );
   desk.undo();
   assert_eq!(desk.bestiary().entries("areas").len(), count);
   assert_eq!(desk.label("problems"), "The bestiary compiles.");
   desk.set("tabs", "part.acme-tab");
   let names = |data: &Json| -> Vec<String> {
      let areas = data.entries("areas").iter();
      areas
         .filter_map(|area| area.text("name"))
         .map(str::to_string)
         .collect()
   };
   let before = names(&desk.bestiary());
   assert_eq!(desk.label("added.problems"), before.join(" "));
   desk.press("added.create");
   assert_eq!(names(&desk.bestiary()), before[..count - 1]);
   assert_eq!(desk.label("added.problems"), before[..count - 1].join(" "));
   desk.undo();
   assert_eq!(desk.label("added.problems"), before.join(" "));
}

#[test]
fn typed_settings_stay_when_the_game_is_saved() {
   let Some(mut desk) = Desk::open("parameters") else {
      return;
   };
   desk.set("parameters", "height");
   desk.set("setting:bits", "12");
   desk.press("up");
   desk.set("setting:bits", "12");
   assert!(desk.window.save());
   assert_eq!(desk.element("setting:bits").value, "12", "not applied yet");
   desk.undo();
   assert_eq!(
      desk.element("setting:bits").value,
      "10",
      "read again after a change"
   );
}

#[test]
fn a_research_function_without_a_name_is_still_changed() {
   let nameless = |place: &Place| {
      let path = "apps/sandbox_bestiary/data/bestiary.json";
      let text = fs::read_to_string(place.file(path)).expect("the bestiary");
      let changed = text.replacen("\"name\": \"research\", ", "", 1);
      assert_ne!(changed, text, "the function is named");
      place.write(path, &changed);
   };
   let Some(mut desk) = Desk::open_changed("research", nameless) else {
      return;
   };
   desk.set("tasks", "defeats");
   desk.press("up");
   let functions = desk.bestiary().entries("functions").to_vec();
   let research = functions
      .iter()
      .find(|function| function.text("kind") == Some("research"))
      .expect("the research function");
   assert_eq!(research.entries("tasks")[0].text("name"), Some("defeats"));
}

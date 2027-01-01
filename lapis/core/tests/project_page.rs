//! The Project page: build settings, the GBA's memory, the build's usage and the field's frame.

mod common;

use std::fs;

use common::{Place, has_engine};
use studio_core::json::{self, Json};
use studio_core::studio::{Element, Input, Kind, Page, StudioWindow, accepted};

const TAB_MARK: char = '\u{1D}';

/// A window with a tab of the Project page in front.
struct Desk {
   window: StudioWindow,
   tab: &'static str,
}

impl Desk {
   fn open(place: &Place, tab: &'static str) -> Self {
      let mut window = StudioWindow::new();
      window.open(&place.file("reference/project.json"));
      let at = window.pages().iter().position(|page| page.id() == "project");
      window.show_page(at.expect("a Project page"));
      let mut desk = Self { window, tab };
      desk.page().show_part(tab);
      desk
   }

   fn page(&mut self) -> &mut (dyn Page + 'static) {
      self.window.page_mut().expect("a page")
   }

   fn find(&mut self, id: &str) -> Option<Element> {
      let id = format!("{}{TAB_MARK}{id}", self.tab);
      self.page().form().find(&id).cloned()
   }

   fn element(&mut self, id: &str) -> Element {
      self.find(id).unwrap_or_else(|| panic!("no element {id}"))
   }

   fn input(&mut self, id: &str, input: Input) {
      let element = self.element(id);
      assert!(element.enabled, "{id} is off");
      let id = format!("{}{TAB_MARK}{id}", self.tab);
      self.page().input(&id, input);
   }

   fn set(&mut self, id: &str, value: &str) {
      self.input(id, Input::Value(value.to_string()));
   }

   fn press(&mut self, id: &str) {
      self.input(id, Input::Press);
   }

   fn answer(&mut self, values: [(&str, &str); 1]) {
      let ask = self.window.take_ask().expect("a question");
      self.window.answer(&ask.id, &accepted(values));
   }

   fn told(&mut self) -> String {
      let ask = self.window.take_ask().expect("a message");
      ask.elements[0].label.clone()
   }

   fn project(&self) -> Json {
      let project = self.window.game().and_then(|game| game.project().cloned());
      project.expect("a project").data().clone()
   }

   fn cells(&mut self, id: &str) -> Vec<Vec<String>> {
      self.element(id).rows.into_iter().map(|row| row.cells).collect()
   }
}

fn game(more: &str) -> Place {
   let place = Place::new();
   place.write(
      "reference/project.json",
      &format!(r#"{{"schema": "capsule.project/1", "name": "demo"{more}}}"#),
   );
   place
}

#[test]
fn settings_are_set_and_left_to_the_engine() {
   let place = game("");
   let mut desk = Desk::open(&place, "build");
   assert!(!desk.element("value:vram_streaming_slots").enabled);
   desk.set("use:vram_streaming_slots", "true");
   // The arrows go to the next power of two.
   desk.set("value:vram_streaming_slots", "65");
   assert_eq!(desk.element("value:vram_streaming_slots").value, "128");
   desk.set("value:vram_streaming_slots", "100");
   assert!(desk.told().contains("vram_streaming_slots"));
   desk.set("use:vram_streaming_slots", "false");
   assert_eq!(desk.element("value:vram_streaming_slots").value, "64");
   assert!(!desk.project().has("build"));
   desk.set("use:vram_streaming_slots", "true");
   assert_eq!(desk.element("value:vram_streaming_slots").value, "128");

   assert!(!desk.element("field:ws0_first").enabled);
   desk.set("use:gba_waitcnt", "true");
   desk.set("field:ws0_first", "4");
   assert_eq!(desk.element("value:gba_waitcnt").value, "0x4010");
   assert!(desk.element("problem:0").label.starts_with("warning: ROM wait"));
   desk.page().undo();
   assert_eq!(desk.element("value:gba_waitcnt").value, "0x4014");
   desk.set("value:gba_waitcnt", "0x14");
   assert!(desk.element("problem:0").label.contains("prefetch"));
   assert!(desk.window.save());
   let saved = json::load(&place.file("reference/project.json")).unwrap();
   let build = saved.get("build").unwrap();
   assert_eq!(build.integer("vram_streaming_slots"), Some(128));
}

#[test]
fn a_build_folder_says_what_it_keeps() {
   let place = game("");
   place.write(
      "build-gba/CMakeCache.txt",
      "CAPSULE_PLATFORM:STRING=gba\nCAPSULE_GBA_MEMORY_CHECKS:BOOL=ON\nCAPSULE_GBA_STACK_RESERVE:STRING=2048\n\
       CAPSULE_SCREEN_ARENA_BYTES:STRING=\n",
   );
   place.write(
      "build.log",
      "GBA memory (demo): EWRAM 300000 of 262144 B (-37856 B free); IWRAM code + data 20000 of 32768 B, stack 12768 \
       B (reserve 2048 B) - DOES NOT FIT\n",
   );
   let mut desk = Desk::open(&place, "gba_memory");
   assert!(desk.element("folder").value.ends_with("build-gba"));
   assert_eq!(desk.element("checks").value, "true");
   desk.set("checks", "false");
   desk.set("reserve", "4096");
   desk.set("override", "true");
   let arena: i64 = desk.element("arena").value.parse().unwrap();
   desk.set("arena", &(arena + 1).to_string());
   let changed: i64 = desk.element("arena").value.parse().unwrap();
   assert!(changed > arena + 1, "{changed}");
   let cache = fs::read_to_string(place.file("build-gba/CMakeCache.txt")).unwrap();
   assert!(cache.contains("CAPSULE_GBA_MEMORY_CHECKS:BOOL=OFF"));
   assert!(cache.contains("CAPSULE_GBA_STACK_RESERVE:STRING=4096"));
   assert!(cache.contains(&format!("CAPSULE_SCREEN_ARENA_BYTES:STRING={changed}")));
   desk.set("override", "false");
   assert!(!desk.element("arena").enabled);

   desk.press("open_log");
   let log = place.file("build.log");
   desk.answer([("path", log.to_str().unwrap())]);
   assert_eq!(desk.cells("report")[0][6], "NO");
   assert!(desk.element("notes").label.contains("EWRAM is 37856 B over"));
   desk.press("read");
   assert!(desk.element("notes").label.contains("no linked GBA program"));
   desk.set("folder", "/nowhere");
   assert!(!desk.element("checks").enabled);
   assert!(desk.find("folder_problem").is_some());
}

#[test]
fn a_build_offers_what_to_leave_out() {
   if !has_engine() {
      return;
   }

   let place = game("");
   place.write("build-gba/CMakeCache.txt", "CAPSULE_PLATFORM:STRING=gba\n");
   place.write(
      "build-gba/usage/demo.json",
      r#"{"schema": "capsule.usage-report/1", "game": "demo", "sources": [], "used": {"script.op": {"End": 2}},
          "modules": {"script": {"used": true, "by": ["script.op"]}, "seq": {"used": false, "by": []}}}"#,
   );
   place.write(
      "build-gba/usage/demo.exclude.json",
      r#"{"schema": "capsule.exclude/1", "game": "demo", "generated_from": "x",
          "modules": [{"name": "seq", "reason": "unused"}], "script_ops": [{"name": "Shop", "reason": "never"}],
          "effect_ops": [], "effect_refs": [], "effect_hooks": []}"#,
   );
   let mut desk = Desk::open(&place, "build_usage");
   assert!(desk.find("problem").is_none(), "{:?}", desk.find("problem"));
   // The Excluded column of each table.
   let (module, op) = (4, 2);
   let excluded = |desk: &mut Desk, table: &str, key: &str, column: usize| {
      let rows = desk.element(table).rows;
      let row = rows.into_iter().find(|row| row.key == key).expect("a row");
      row.cells[column].clone()
   };
   assert_eq!(excluded(&mut desk, "modules", "script", module), "");
   assert_eq!(excluded(&mut desk, "modules", "seq", module), "false");
   assert_eq!(excluded(&mut desk, "ops", "End", op), "");
   desk.press("suggested");
   assert_eq!(excluded(&mut desk, "modules", "seq", module), "true");
   desk.input(
      "ops",
      Input::EditCell("Shop".to_string(), op, "false".to_string()),
   );
   desk.input(
      "ops",
      Input::EditCell("Message".to_string(), op, "true".to_string()),
   );
   desk.press("save");
   assert!(
      desk
         .window
         .status()
         .starts_with("Wrote exclude.json: 1 modules, 1 script ops, 0 effect")
   );
   let manifest = json::load(&place.file("reference/exclude.json")).unwrap();
   assert_eq!(manifest.entries("modules")[0].text("reason"), Some("unused"));
   assert_eq!(manifest.entries("script_ops")[0].text("name"), Some("Message"));
   assert_eq!(desk.project().text("exclude"), Some("reference/exclude.json"));
   desk.press("clear");
   assert_eq!(excluded(&mut desk, "modules", "seq", module), "false");
   desk.press("read");
   assert_eq!(excluded(&mut desk, "modules", "seq", module), "true");
}

#[test]
fn effect_items_are_filtered_and_put_in_order() {
   if !has_engine() {
      return;
   }

   let place = game("");
   place.write("build-gba/CMakeCache.txt", "CAPSULE_PLATFORM:STRING=gba\n");
   place.write(
      "build-gba/usage/demo.json",
      r#"{"schema": "capsule.usage-report/1", "game": "demo", "sources": [], "modules": {},
          "used": {"effect.op": {"RecruitRate": 1, "Push8": 4}, "effect.ref": {"hp": 7}, "effect.hook": {"recruited": 1}}}"#,
   );
   place.write(
      "build-gba/usage/demo.exclude.json",
      r#"{"schema": "capsule.exclude/1", "game": "demo", "generated_from": "x", "modules": [], "script_ops": [],
          "effect_ops": [{"name": "KeepItem", "reason": "unused"}], "effect_refs": [{"name": "caught", "reason": "unused"}],
          "effect_hooks": []}"#,
   );
   let mut desk = Desk::open(&place, "build_usage");
   let names = |desk: &mut Desk| -> Vec<String> {
      let rows = desk.element("effects").rows;
      rows.into_iter().map(|row| row.cells[0].clone()).collect()
   };
   let every = names(&mut desk);
   // All of the effect machine's commands, reads and hooks.
   assert!(every.len() > 200, "{}", every.len());
   assert_eq!(every[0], "End");
   assert!(every.contains(&"map_kind".to_string()) && every.contains(&"switch_in".to_string()));

   desk.press("suggested");
   desk.set("effect_find", " RECRUIT");
   let shown = names(&mut desk);
   assert!(shown.iter().all(|name| name.to_lowercase().contains("recruit")));
   assert_eq!(
      desk.element("effect_count").label,
      format!("{} of {}", shown.len(), every.len())
   );
   desk.set("effect_find", "");
   desk.set("effect_state", "used");
   assert_eq!(names(&mut desk), ["Push8", "RecruitRate", "hp", "recruited"]);
   desk.set("effect_order", "Uses");
   assert_eq!(names(&mut desk), ["hp", "Push8", "RecruitRate", "recruited"]);
   desk.set("effect_kind", "read");
   assert_eq!(names(&mut desk), ["hp"]);
   desk.set("effect_state", "suggested");
   assert_eq!(names(&mut desk), ["caught"]);
   desk.set("effect_kind", "");
   desk.set("effect_state", "");
   desk.set("effect_order", "Excluded");
   assert_eq!(&names(&mut desk)[..2], ["KeepItem", "caught"]);
   desk.set("effect_order", "Core");
   assert_eq!(desk.element("effects").rows[0].cells[3], "core");

   // What the filter hides is saved too, in the engine's order.
   desk.set("effect_find", "nothing such");
   assert!(names(&mut desk).is_empty());
   desk.press("save");
   let manifest = json::load(&place.file("reference/exclude.json")).unwrap();
   assert_eq!(manifest.entries("effect_ops")[0].text("name"), Some("KeepItem"));
   assert_eq!(manifest.entries("effect_refs")[0].text("name"), Some("caught"));
}

#[test]
fn a_game_gets_a_field_profile() {
   if !has_engine() {
      return;
   }

   let place = game("");
   let mut desk = Desk::open(&place, "field_frame");
   assert!(!desk.element("add_stage").enabled);
   assert!(!desk.element("tree").rows.is_empty());
   desk.press("own");
   assert!(desk.find("own").is_none(), "{}", desk.window.status());
   assert_eq!(desk.element("header").label, "field.json");
   assert_eq!(desk.project().text("field"), Some("reference/field.json"));
   let count = desk.element("tree").rows.len();

   desk.set("hook", "mine");
   desk.set("tree", "0");
   desk.press("add_hook");
   let tree = desk.element("tree");
   assert_eq!(tree.rows.len(), count + 1);
   assert_eq!(tree.value, "1");
   assert!(
      tree
         .rows
         .iter()
         .any(|row| row.key == "1" && row.cells[0] == "hook mine")
   );
   desk.press("up");
   assert_eq!(desk.element("tree").value, "0");
   desk.set("condition", "nonsense");
   desk.press("add_choice");
   assert!(
      desk
         .element("check")
         .label
         .starts_with("The build refuses it: profile: frame[1]")
   );
   assert_eq!(desk.element("check").kind, Kind::Problem);
   desk.set("tree", "1.0");
   desk.set("condition", "!field_locked");
   desk.press("set_condition");
   assert_eq!(desk.element("check").label, "The build accepts it.");
   desk.press("add_else");
   desk.press("add_else");
   assert_eq!(desk.told(), "the choice has an else branch already");

   desk.set("new_part", "deep");
   desk.press("add_part");
   assert_eq!(desk.element("list").value, "deep");
   desk.press("add_stage");
   desk.set("list", "");
   desk.press("run_part");
   desk.set("list", "deep");
   desk.press("remove_part");
   assert!(desk.told().starts_with("the frame runs the part 'deep'"));
   desk.page().undo();
   desk.press("remove_part");
   assert_eq!(desk.element("list").value, "");
   desk.set("intent", "walk");
   assert!(desk.window.save());
   let saved = json::load(&place.file("reference/field.json")).unwrap();
   assert_eq!(saved.text("intent"), Some("hook_intent:walk"));
}

#[test]
fn the_fade_the_warp_and_the_steps_are_edited() {
   if !has_engine() {
      return;
   }

   let place = game("");
   let mut desk = Desk::open(&place, "field_frame");
   desk.press("own");
   let page = |desk: &mut Desk, page: &str| {
      let value = format!("field_frame{TAB_MARK}page.{page}");
      desk.set("pages", &value);
   };
   page(&mut desk, "fade");
   assert!(!desk.element("fade.value:delta").enabled);
   desk.set("fade.style", "stepped");
   desk.set("fade.value:delta", "4");
   desk.set("fade.value:from_shown", "true");

   page(&mut desk, "warp");
   desk.set("warp.choice:door_enter", "walk_up");
   desk.set("warp.list:leave", "one, two");
   desk.set("warp.load_frames", "2");
   desk.input(
      "warp.frame_hooks",
      Input::EditCell("2".to_string(), 1, "load_it".to_string()),
   );
   desk.set("warp.load_frames", "1");
   assert!(desk.told().contains("covered frame 2 has a hook"));
   desk.set("warp.fade_when", "slow");
   desk.set("warp.fade_step", "3");
   desk.set("warp.hook:starting", "went");

   page(&mut desk, "steps");
   desk.set("steps.added", "check");
   desk.set("steps.added_hook", "roll");
   desk.press("steps.add");
   desk.press("steps.up");
   desk.set("steps.kind:ledge", "true");
   desk.set("steps.script:release", "closes");
   desk.set("steps.cell:metatile", "tile");
   desk.set("steps.cell:movement", "moves");
   desk.set("steps.cell:movement", "");
   desk.set("steps.script:end", "done");
   let order = desk.cells("steps.order");
   assert_eq!(order[order.len() - 2][0], "check: roll");
   desk.set("steps.order", "0");
   desk.press("steps.remove");
   assert!(desk.told().contains("exactly once"));
   assert_eq!(desk.element("check").label, "The build accepts it.");

   assert!(desk.window.save());
   let saved = json::load(&place.file("reference/field.json")).unwrap();
   assert_eq!(saved.get("fade").unwrap().integer("delta"), Some(4));
   let warp = saved.get("warp").unwrap();
   assert_eq!(warp.entries("leave").len(), 2);
   assert_eq!(warp.get("fade_in").unwrap().integer("step"), Some(3));
   assert_eq!(warp.text("starting"), Some("hook_warp:went"));
   let scripts = saved.get("scripts").unwrap();
   assert_eq!(scripts.text("release"), Some("hook:closes"));
   assert_eq!(
      saved.get("field_cells"),
      Some(&Json::object([("metatile", "hook_metatile:tile".into())]))
   );
   desk.page().undo();
   assert_eq!(desk.element("steps.script:end").value, "");
}

#[test]
fn a_wrong_setting_leaves_the_others_as_they_are() {
   let place = game(r#", "build": {"vram_must_land_slots": 48, "vram_budget_cycles": 67392}"#);
   let mut desk = Desk::open(&place, "build");
   assert_eq!(desk.element("use:vram_budget_cycles").value, "true");
   assert_eq!(desk.element("value:vram_budget_cycles").value, "67392");
   assert!(
      desk
         .element("use:vram_must_land_slots")
         .tip
         .contains("power of two")
   );
   assert!(!desk.window.is_dirty());
   desk.set("value:vram_must_land_slots", "64");
   let build = desk.project().get("build").cloned().expect("the settings");
   assert_eq!(build.integer("vram_must_land_slots"), Some(64));
}

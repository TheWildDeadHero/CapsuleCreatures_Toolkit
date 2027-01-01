//! What the Assets page's tabs say of the engine's own samples: extensions, the scenes' viewer, exits of a screen,
//! the storage of a text box, a menu with a key held down.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, asset_game, engine_game};
use common::{Place, has_engine};

const EMPTY: &str = r#"{"schema": "capsule.assets/1", "assets": []}"#;

/// A manifest the engine refuses: a native without a reason.
const BAD_EXTENSION: &str = r#"{"schema": "capsule.vm-ext/1", "vm": "battle", "ops": [
   {"id": 0, "name": "x", "kind": "native", "symbol": "cmd_x", "reason": ""}]}"#;

/// Stands in for the engine's viewer: a black picture for each frame asked for.
#[cfg(unix)]
const VIEWER: &str = r#"#!/bin/sh
if [ "$1" = "--check" ]; then
   echo "scripts ended 2, player errors 0"
   exit 0
fi
count=$(echo "$2" | tr ',' '\n' | wc -l)
head -c $((count * 76800)) /dev/zero > "$4"
"#;

#[test]
fn the_sample_extensions_are_listed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = AssetsDesk::open(&asset_game(&place, EMPTY), "vm_ext");
   desk.press("sample");
   let progress = desk.element("progress").rows;
   assert_eq!(progress.len(), 1);
   assert_eq!(progress[0].cells[3], "6 (75%)");
   assert_eq!(desk.rows("commands").len(), 8);
   assert!(desk.said("checks").contains("no errors"));
   desk.set("kinds", "1");
   assert_eq!(desk.rows("commands").len(), 2);
   assert!(desk.said("details").contains("Reason:"));
   desk.set("kinds", "0");
   desk.set("search", "jumpif");
   assert_eq!(desk.rows("commands").len(), 1);
   assert!(desk.said("details").contains("jump_if width 1"));
   desk.press("report");
   let report = desk.page().take_copied().expect("the report is copied");
   assert!(report.contains("2 natives"));
   desk.set("search", "");

   desk.press("script_sample");
   desk.set("kinds", "1");
   let natives = desk.element("commands").rows;
   assert_eq!(natives.len(), 3);
   assert_eq!(natives[0].cells[9..], ["yes", "M2"]);
   assert!(desk.said("details").contains("Implemented by the game: yes"));
   desk.set("kinds", "3");
   assert!(desk.rows("commands").len() > natives.len());

   place.write("bad.json", BAD_EXTENSION);
   desk.press("open");
   desk.answer([("path", place.file("bad.json").to_str().expect("a path"))]);
   assert!(!desk.window.status().is_empty());
   assert!(
      desk.rows("commands").len() > natives.len(),
      "the view stays as it was"
   );
}

#[cfg(unix)]
#[test]
fn a_viewer_shows_the_scenes() {
   use std::os::unix::fs::PermissionsExt;

   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = AssetsDesk::open(&asset_game(&place, EMPTY), "anim_scene");
   let program = place.file("capsule_anim_view");
   place.write("capsule_anim_view", VIEWER);
   std::fs::set_permissions(&program, PermissionsExt::from_mode(0o755)).expect("it may run");
   desk.set("viewer", program.to_str().expect("a path"));
   assert_eq!(desk.size("picture"), (480.0, 320.0), "{}", desk.window.status());
   let scene = desk.element("scenes").rows[2].key.clone();
   desk.set("scenes", &scene);
   assert_eq!(desk.element("frames.number").value, "361");
   assert!(desk.said("where").contains("blend"));
   desk.press("check");
   assert!(desk.said("verdict").starts_with("Passed: scripts ended 2"));
}

#[test]
fn a_plan_tells_how_its_screen_leaves() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, "apps/sandbox_screen/data");
   let mut desk = AssetsDesk::open(&game, "screen_plans");
   desk.press("new");
   desk.answer([("name", "menu")]);
   desk.set("tree", "windows");
   desk.press("add");

   for (name, value) in [("name", "title"), ("w", "20"), ("h", "2")] {
      desk.set(&format!("field.{name}"), value);
   }

   assert!(
      desk
         .said("storage")
         .contains("Window buffers: 1 window(s), 40 tiles, 1280 bytes")
   );
   assert!(
      desk
         .rows("tree")
         .iter()
         .any(|row| row.contains("40 tiles 1280 B"))
   );
   assert!(desk.said("exit_frames").contains("frame 23: the screen leaves"));
   assert!(!desk.element("exit_next").enabled);
   desk.set("exit_call", "close_now");
   assert!(desk.said("exit_frames").starts_with("frame 0: close_now()"));
   let problems = desk.rows("problems");
   assert!(
      problems
         .iter()
         .any(|problem| problem.contains("never plays the out fade")),
      "{problems:?}"
   );

   desk.edit(
      "transitions",
      "open",
      1,
      r##"{"mask": "bg", "from": 0, "to": 16, "color": "#f8f8f8"}"##,
   );
   desk.set("fade", "open");
   assert_eq!(desk.element("calls.slider").highest, 22);
   desk.set("calls.slider", "22");
   assert!(desk.said("call_text").contains("call 23 of 23"));
   assert!(desk.said("call_text").contains("BG 16"));

   desk.set("tree", "layers");
   desk.press("add");
   desk.set("field.tiles", "tiles:SANDBOX_SCREEN_PATTERN");
   desk.set("field.tilemap", "tilemap:SANDBOX_SCREEN_PATTERN");
   desk.set("field.screen_block", "0");
   let problems = desk.rows("problems");
   assert!(
      problems.iter().any(|problem| problem.contains("is written over")),
      "{problems:?}"
   );
   desk.page().save().expect("everything is saved");
   let desk = AssetsDesk::open(&game, "screen_plans");
   assert!(desk.element("plan").value.ends_with("menu.screen.json"));
}

#[test]
fn a_text_box_tells_its_storage() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = AssetsDesk::open(&engine_game(&place, "tests/data/ui"), "text_boxes");
   desk.set("styles", "text_box:UI_MESSAGE");
   assert_eq!(desk.element("stored").value, "true");
   assert!(desk.said("checks").contains("Window storage: "));
   desk.set("stored", "false");
   assert!(!desk.asset("text_box:UI_MESSAGE").has("palette"));
   assert!(desk.said("checks").contains("draws this box"));
}

#[test]
fn a_held_key_moves_through_a_list() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = AssetsDesk::open(&engine_game(&place, "tests/data/ui"), "menu_styles");
   assert_eq!(desk.element("styles").value, "text_box:UI_COLUMN");
   assert!(desk.said("summary").contains("chose option"));
   desk.set("styles", "text_box:UI_LIST");
   desk.set("try.kind", "list");
   desk.set("try.shown", "3");
   desk.set("try.repeat_start", "40");
   desk.set("try.repeat_every", "5");
   desk.set("try.script", "down*46");
   desk.press("press.a");
   assert!(
      desk.said("summary").contains("chose option 3"),
      "{}",
      desk.said("summary")
   );
}

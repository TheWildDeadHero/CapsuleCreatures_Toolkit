//! The Assets page's tabs for animation scripts, affine animations and effects per line.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, asset_game};
use common::{Place, has_engine};
use studio_core::json;

const EMPTY: &str = r#"{"schema": "capsule.assets/1", "assets": []}"#;

#[test]
fn a_script_runs_frame_by_frame() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, EMPTY);
   let mut desk = AssetsDesk::open(&game, "anim_script");
   assert_eq!(desk.said("bank"), "shapes.canim");
   assert_eq!(desk.said("state.mode"), "Mode: run mode");
   let first = desk.element("listing");
   assert!(first.rows[0].cells[0].starts_with("▶ "));
   assert_eq!(first.reveal.line, 1);
   desk.press("frames.next");
   assert!(
      desk
         .element("listing")
         .rows
         .iter()
         .any(|row| !row.shades.is_empty())
   );
   let end = desk.element("frames.slider").highest;
   desk.set("default_lifetime", "200");
   desk.edit("lifetimes", "ball", 2, "300");
   desk.edit("lifetimes", "ball", 3, "");
   assert_ne!(desk.element("frames.slider").highest, end);
   desk.edit("lifetimes", "ball", 3, "9");
   assert_eq!(
      desk.window.status(),
      "Lifetime of ball: argument 9 is outside 0 to 7"
   );
   desk.edit("lifetimes", "ball", 2, "long");
   assert!(desk.window.status().contains("invalid literal"));
   desk.press("sample");
   assert_eq!(desk.element("frames.slider").highest, end);
   desk.click("timeline", 72.0 + 6.0 * 5.0 + 1.0, 30.0);
   assert_eq!(desk.element("frames.number").value, "5");
   desk.press("frames.play");
   desk.wait(|desk| desk.element("frames.play").label == "Play");
   assert_eq!(desk.element("frames.number").value, end.to_string());
   assert_eq!(desk.said("state.mode"), "Mode: stopped");

   let bank = place.file("own/own.canim");
   place.write(
      "own/own.canim",
      ".manifest more.json\n.script show\n   delay 3\n   end\n",
   );
   desk.press("open");
   desk.answer([("path", bank.to_str().expect("a path"))]);
   assert!(desk.window.status().starts_with("Open bank: own.canim: "));
   place.write("own/own.canim", ".script show\n   delay 3\n   end\n");
   desk.press("open");
   desk.answer([("path", bank.to_str().expect("a path"))]);
   assert!(desk.window.status().starts_with("show ends on frame "));
}

#[test]
fn an_affine_file_is_made_and_exported() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, EMPTY);
   let mut desk = AssetsDesk::open(&game, "anim_affine");
   assert_eq!(desk.said("file"), "New file (not saved yet)");
   let count = desk.rows("animations").len();
   desk.press("add_animation");
   assert_eq!(desk.rows("animations")[1], "anim");
   desk.press("add_command");
   assert_eq!(desk.element("commands").rows.len(), 2);
   desk.edit("commands", "1", 2, "0x40");
   desk.edit("commands", "1", 5, "10");
   assert_eq!(desk.element("commands").rows[1].cells[2], "64");
   desk.edit("commands", "1", 5, "999");
   assert!(
      desk
         .told()
         .expect("a message")
         .contains("frame duration 999 is outside")
   );
   desk.edit("commands", "1", 3, "x");
   assert_eq!(desk.window.status(), "y_scale: 'x' is not a number");
   desk.press("command_up");
   assert_eq!(desk.element("commands").value, "0");
   desk.set("name", "grow");
   desk.press("add_animation");
   desk.set("name", "grow");
   assert!(desk.told().expect("a message").contains("'grow' already"));
   desk.press("remove_animation");
   desk.set("animations", "1");
   desk.set("states", "5");
   assert_eq!(desk.element("steps.number").value, "5");

   let file = place.file("own.affine.json");
   desk.press("save_as");
   desk.answer([("path", file.to_str().expect("a path"))]);
   assert_eq!(desk.window.status(), "Saved own.affine.json");
   assert_eq!(desk.said("file"), "own.affine.json");
   desk.press("remove_command");
   desk.page().undo();
   desk.page().undo();
   desk.page().redo();
   assert_eq!(desk.element("commands").rows.len(), 2);
   desk.set("name", "small");
   desk.page().save().expect("the page is saved");
   let saved = json::load(&file).expect("the file is there");
   assert_eq!(saved.entries("anims").len(), count + 1);
   assert_eq!(saved.entries("anims")[1].text("name"), Some("small"));

   let header = place.file("anims.h");
   desk.press("export");
   desk.answer([("path", header.to_str().expect("a path"))]);
   assert_eq!(desk.window.status(), "Wrote anims.h");
   desk.press("export");
   desk.answer([("path", header.to_str().expect("a path"))]);
   assert_eq!(desk.window.status(), "anims.h is up to date");
}

#[test]
fn a_line_effect_is_shown() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, EMPTY);
   let mut desk = AssetsDesk::open(&game, "anim_scanline");
   assert_eq!(desk.size("picture"), (480.0, 320.0));
   assert!(desk.element("values").rows[0].cells[2].starts_with("scroll "));
   desk.set("register", "win0_h");
   assert_eq!(desk.element("source").value, "diamond");
   assert!(!desk.element("frequency").enabled && desk.element("radius").enabled);
   desk.set("frame_count", "10");
   assert_eq!(desk.element("frames.slider").highest, 9);
   desk.press("frames.play");
   desk.wait(|desk| desk.element("frames.number").value == "9");
   desk.set("register", "bg_y");
   desk.set("start_line", "100");
   desk.set("end_line", "50");
   assert!(desk.has("problems"));
}

#[test]
fn the_scenes_wait_for_their_viewer() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, EMPTY);
   let mut desk = AssetsDesk::open(&game, "anim_scene");
   desk.set("viewer", "nothing/there");
   assert!(desk.window.status().starts_with("Viewer: "));
   assert!(desk.said("no_viewer").starts_with("No viewer yet"));
   desk.set("scenes", "1");
   assert_ne!(desk.element("frames.number").value, "1");
   desk.press("check");
   assert_eq!(desk.window.status(), "Check: no viewer is chosen");
   desk.show("vm_ext");
   assert!(desk.element("open").enabled);
}

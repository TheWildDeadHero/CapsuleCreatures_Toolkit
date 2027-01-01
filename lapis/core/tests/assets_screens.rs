//! The Assets page's tabs for screen graphics and screen plans.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, asset_game, engine_game};
use common::{Place, has_engine};

#[test]
fn graphics_are_made_and_painted() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, r#"{"schema": "capsule.assets/1", "assets": []}"#);
   let mut desk = AssetsDesk::open(&game, "screen_graphics");

   for (kind, name) in [("palette", "GRAY"), ("tiles", "DOTS"), ("tilemap", "BACK")] {
      desk.press(&format!("new.{kind}"));
      desk.answer([("name", name)]);
      assert_eq!(desk.element("graphics").value, format!("{kind}:{name}"));
   }

   assert_eq!(desk.size("preview"), (768.0, 768.0));
   desk.set("paint.tile", "2");
   desk.set("paint.h_flip", "true");
   desk.set("paint.w", "2");
   desk.click("preview", 30.0, 1.0);
   let cells = desk.asset("tilemap:BACK").entries("cells").to_vec();
   assert_eq!(cells[1].as_integer(), Some(0x402));
   assert_eq!(cells[2].as_integer(), Some(0x402));
   desk.click("strip", 17.0, 1.0);
   assert_eq!(desk.element("paint.tile").value, "1");
   desk.set("rows", "4");
   assert_eq!(desk.asset("tilemap:BACK").entries("cells").len(), 128);

   desk.set("graphics", "tiles:DOTS");
   desk.set("shapes.text", "[{\"shape\": \"rect\"");
   desk.press("shapes.apply");
   assert!(desk.said("shapes.status").starts_with("JSON error"));
   desk.set(
      "shapes.text",
      r#"[{"shape": "rect", "x": 0, "y": 0, "w": 8, "h": 8, "color": 3}]"#,
   );
   desk.press("shapes.apply");
   assert_eq!(desk.asset("tiles:DOTS").entries("shapes").len(), 1);
   desk.set("use_block", "true");
   desk.set("block_w", "2");
   let block = desk.asset("tiles:DOTS").entries("block").to_vec();
   assert_eq!(block[0].as_integer(), Some(2));
   desk.set("use_block", "false");
   desk.press("export");
   let file = place.file("dots.png");
   desk.answer([("path", file.to_str().expect("a plain path"))]);
   assert!(file.exists(), "{}", desk.window.status());

   desk.press("import");
   desk.answer([("path", file.to_str().expect("a plain path"))]);
   desk.answer([("way", "sprites"), ("name", "AGAIN")]);
   assert_eq!(desk.element("graphics").value, "tiles:AGAIN");

   desk.set("graphics", "palette:GRAY");
   desk.click("preview", 40.0, 1.0);
   desk.set("color_text", "#ff0000");
   assert_eq!(desk.said("color_label"), "entry 1: #f80000");
   desk.set("color_text", "red");
   assert!(desk.window.status().contains("a colour is #rrggbb"));
   desk.press("rename");
   desk.answer([("key", "palette:RED")]);
   desk.press("delete");
   assert!(!desk.keys().contains(&"palette:RED".to_string()));
}

#[test]
fn an_engine_screen_is_shown() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, "apps/sandbox_screen/data");
   let mut desk = AssetsDesk::open(&game, "screen_graphics");

   for key in desk.rows("graphics") {
      desk.set("graphics", &key);
      assert!(!desk.has("problem"), "{key}: {}", desk.said("problem"));
      assert_ne!(desk.size("preview"), (64.0, 64.0), "{key}");
   }
}

#[test]
fn a_plan_is_made_and_played() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, "apps/sandbox_screen/data");
   let mut desk = AssetsDesk::open(&game, "screen_plans");
   desk.press("new");
   desk.answer([("name", "Not Good")]);
   assert!(desk.window.status().contains("snake_case"));
   desk.press("new");
   desk.answer([("name", "menu")]);
   let path = place.file("data/screens/menu.screen.json");
   assert!(path.exists(), "{}", desk.window.status());

   desk.press("add");
   assert_eq!(desk.element("tree").value, "layers:0");
   desk.press("add");
   assert_eq!(desk.rows("tree")[2], "BG1: char 0, screen 30");
   let tiles = desk.element("field.tiles").choices[1].key.clone();
   desk.set("field.tiles", &tiles);
   assert!(desk.rows("tree")[2].ends_with(&tiles));
   desk.press("up");
   assert_eq!(desk.element("tree").value, "layers:0");
   desk.press("remove");
   assert_eq!(desk.said("item_title"), "Layers: choose an item, or Add one");
   desk.page().undo();
   assert_eq!(desk.element("tree").rows.len(), 7);

   desk.set("tree", "windows");
   desk.press("add");
   assert!(desk.said("storage").starts_with("Window buffers: 1 window(s)"));
   desk.edit("transitions", "in", 1, "{\"mask\": ");
   assert!(desk.window.status().starts_with("in: "));
   desk.set("exit_call", "replace");
   desk.set("exit_next", "bag");
   assert!(desk.element("exit_next").enabled);
   assert!(desk.said("exit_frames").contains("bag"));
   desk.set("steps", "nonsense");
   assert!(desk.told().expect("a message").contains("unknown steps nonsense"));

   desk.set("fade", "in");
   assert!(desk.said("call_text").starts_with("in: call 1 of "));
   desk.press("calls.play");
   assert!(desk.page().is_moving());
   desk.wait(|desk| !desk.window.page().expect("a page").is_moving());
   assert!(
      desk.said("call_text").contains("BG 0 / OBJ 0"),
      "{}",
      desk.said("call_text")
   );

   desk.press("export");
   let header = place.file("menu_screen.h");
   desk.answer([("path", header.to_str().expect("a plain path"))]);
   assert!(
      desk.window.status().starts_with("Wrote "),
      "{}",
      desk.window.status()
   );
   desk.page().save().expect("everything is saved");
   let saved = std::fs::read_to_string(path).expect("the plan is there");
   assert!(saved.contains("\"next\": \"bag\""));
}

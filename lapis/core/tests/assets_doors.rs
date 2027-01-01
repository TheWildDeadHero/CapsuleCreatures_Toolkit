//! The Doors tab of the Assets page.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, asset_game};
use common::{Place, has_engine};

const EMPTY: &str = r#"{"schema": "capsule.assets/1", "assets": []}"#;

fn desk(place: &Place) -> AssetsDesk {
   let game = asset_game(place, EMPTY);
   let mut desk = AssetsDesk::open(&game, "doors");
   desk.press("new");
   desk.answer([("key", "door:FRONT")]);
   desk
}

#[test]
fn a_door_is_made_and_edited() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place);
   assert_eq!(desk.rows("keys"), ["door:FRONT"]);
   assert_eq!(desk.element("frame").choices.len(), 4);

   desk.set("cells_h", "2");
   assert_eq!(desk.element("entries").rows.len(), 2);
   desk.set("layers", "2");
   assert_eq!(desk.element("entries").rows[3].cells[0], "cell 1 (0,1) layer 1");
   desk.edit("entries", "0", 1, "t1 h");
   assert_eq!(desk.element("entries").rows[0].cells[1], "t1 h");
   desk.edit("entries", "0", 1, "what");
   assert!(!desk.window.status().is_empty());
   assert_eq!(desk.element("entries").rows[0].cells[1], "t1 h");

   desk.set("exit", "left");
   desk.set("sound_open", " sound:DOOR ");
   let door = desk.asset("door:FRONT");
   assert_eq!(door.text("exit"), Some("left"));
   assert_eq!(
      door.get("sounds").and_then(|sounds| sounds.text("open")),
      Some("sound:DOOR")
   );
   assert!(desk.said("sound_problems").contains("sound:DOOR"));
   desk.set("sound_open", "");
   assert!(!desk.asset("door:FRONT").has("sounds"));
}

#[test]
fn a_door_plays_its_steps() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place);
   let steps = desk.element("open.steps").rows.len();
   desk.press("open.add");
   assert_eq!(desk.element("open.steps").rows.len(), steps + 1);
   desk.edit("open.steps", "1", 1, "9");
   desk.edit("open.steps", "1", 0, "closed");
   assert_eq!(desk.element("open.steps").rows[1].cells, ["closed", "9"]);
   desk.edit("open.steps", "1", 0, "shut");
   assert!(desk.window.status().contains("its ticks a number"));
   desk.set("open.steps", "1");
   desk.press("open.remove");
   assert_eq!(desk.element("open.steps").rows.len(), steps);

   let is_reverse = desk.element("reverse").value == "true";
   desk.set("reverse", if is_reverse { "false" } else { "true" });
   assert_eq!(desk.element("close.steps").enabled, is_reverse);

   desk.press("open.play");
   desk.now = 1000;
   let mut looks = 0;
   desk.wait(|desk| {
      looks += 1;
      looks > 60 && !desk.window.page().expect("a page").is_moving()
   });
   desk.press("delete");
   assert!(desk.rows("keys").is_empty());
}

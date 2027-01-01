//! The Battle page's panel of the resources.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::{Json, format};

/// A file of the battle as it is now, saved or not.
fn file(desk: &BattleDesk, name: &str) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data").join(name);
   let document = game.workspace().find(&path).expect("the file is open");
   document.data().clone()
}

fn resource(desk: &BattleDesk, name: &str) -> Option<Json> {
   let data = file(desk, "structure.json");
   let mut own = data.entries("resources").iter();
   own.find(|own| own.text("name") == Some(name)).cloned()
}

fn first_move(desk: &BattleDesk) -> Json {
   file(desk, "battle.json").entries("moves")[0].clone()
}

#[test]
fn a_move_resource_gives_every_move_its_base() {
   const MOST_STEPS: usize = 20;

   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "resources");
   let before = (file(&desk, "structure.json"), file(&desk, "battle.json"));
   desk.press("add.move");
   desk.answer([("name", "focus")]);
   assert_eq!(desk.element("table").value, "focus");
   assert!(first_move(&desk).has("focus"));
   desk.edit("table", "focus", 5, "calm");
   assert!(first_move(&desk).has("calm") && !first_move(&desk).has("focus"));
   desk.edit("table", "focus", 2, "Focus");
   assert_eq!(
      resource(&desk, "focus").expect("it is there").text("label"),
      Some("Focus")
   );
   desk.edit("table", "focus", 7, "stat_genes");
   assert!(desk.told().is_some());
   desk.press("rename");
   desk.answer([("name", "zeal")]);
   assert!(resource(&desk, "focus").is_none() && resource(&desk, "zeal").is_some());
   desk.press("remove");
   assert!(resource(&desk, "zeal").is_none() && !first_move(&desk).has("calm"));

   for _ in 0..MOST_STEPS {
      if (file(&desk, "structure.json"), file(&desk, "battle.json")) == before {
         return;
      }

      desk.page().undo();
   }

   panic!("the battle is not as before");
}

#[test]
fn hit_points_stay() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "resources");
   desk.set("table", "hp");
   desk.press("remove");
   assert!(desk.told().is_some_and(|told| told.contains("faint resource")));
   desk.edit("table", "hp", 10, "3");
   assert_eq!(
      resource(&desk, "hp").expect("it is there").get("regen"),
      Some(&Json::Integer(3))
   );
   let turn = format(&file(&desk, "structure.json"));
   assert!(turn.contains("regen"));
   desk.edit("table", "hp", 10, "-");
   assert_eq!(desk.told(), None);
   assert!(!resource(&desk, "hp").expect("it is there").has("regen"));
   assert!(desk.said("budget").contains("battler"));
}

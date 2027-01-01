//! The Battle page's panels of the stages and of the type chart's tiers.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::{Button, Canvas, Pointer};

/// The structure as it is now, saved or not.
fn structure(desk: &BattleDesk) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data/structure.json");
   let document = game.workspace().find(&path).expect("the structure is open");
   document.data().clone()
}

fn cells(desk: &BattleDesk, id: &str, key: &str) -> Vec<String> {
   let rows = desk.element(id).rows;
   let row = rows.into_iter().find(|row| row.key == key);
   row.unwrap_or_else(|| panic!("no row {key}")).cells
}

#[test]
fn stages_are_changed_in_their_table() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "stages");
   let before = structure(&desk);
   let first = desk.element("table").rows[0].key.clone();
   assert!(desk.said("budget").starts_with("Stages per target: "));
   let steps = desk.element("entries").rows.len();
   desk.edit("table", &first, 6, "3");
   assert!(desk.element("entries").rows.len() < steps);
   desk.edit("entries", "1", 1, "7/4");
   assert_eq!(cells(&desk, "entries", "1")[1], "7/4");
   assert_eq!(cells(&desk, "entries", "1")[2], "x1.75 (7/4)");
   assert_eq!(cells(&desk, "entries", "1")[3], "175");
   desk.edit("entries", "1", 1, "much");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.contains("a stage multiplier is num/den"))
   );
   desk.edit("table", &first, 2, "Muscle");
   assert_eq!(cells(&desk, "table", &first)[2], "Muscle");
   desk.edit("table", &first, 7, "none");
   assert_eq!(cells(&desk, "entries", "1")[1], "x1");

   for _ in 0..4 {
      desk.page().undo();
   }

   assert_eq!(structure(&desk), before);
}

#[test]
fn a_stage_logic_names_stays_and_a_new_one_is_like_the_others() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "stages");
   let before = structure(&desk);
   let names = |desk: &BattleDesk| -> Vec<String> {
      let rows = desk.element("table").rows;
      rows.into_iter().map(|row| row.key).collect()
   };
   let own = names(&desk);
   let free = own.iter().find(|name| {
      let logic = structure(&desk);
      let stats = logic.entries("stats");
      stats.iter().any(|stat| stat.text("name") == Some(name))
   });
   let free = free.expect("a stat with a stage").clone();
   desk.set("table", &free);
   desk.press("rename");
   desk.answer([("name", "renamed")]);
   assert!(names(&desk).contains(&"renamed".to_string()));
   assert_eq!(desk.element("table").value, "renamed");
   desk.page().undo();
   assert_eq!(structure(&desk), before);
   desk.press("down");
   assert_ne!(names(&desk), own);
   desk.page().undo();
   assert_eq!(names(&desk), own);
}

#[test]
fn tiers_are_added_replaced_and_painted() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "chart");
   let before = structure(&desk);
   let count = desk.element("table").rows.len();
   desk.press("add");
   desk.answer([("name", "third")]);
   assert_eq!(desk.element("table").rows.len(), count + 1);
   assert_eq!(desk.element("table").value, "third");
   desk.edit("table", "third", 3, "512");
   assert_eq!(cells(&desk, "table", "third")[4], "x2");
   desk.edit("table", "third", 3, "a lot");
   assert_eq!(desk.window.status(), "Q8 is a whole number (256 = x1).");
   desk.edit("table", "third", 7, "pink");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.contains("a shade is #rrggbb"))
   );
   desk.set("brush", "third");
   let (width, height) = desk.size("grid");
   desk.click("grid", width - 4.0, height - 4.0);
   assert_eq!(cells(&desk, "table", "third")[8], "1");
   let id = desk.id("grid");
   let canvas: &mut dyn Canvas = desk.page().canvas(&id).expect("the chart");
   canvas.pointer(Pointer::Press(Button::Right, width - 4.0, height - 4.0));
   canvas.pointer(Pointer::Release);
   assert_eq!(cells(&desk, "table", "third")[8], "0");
   desk.page().undo();
   desk.press("remove");
   let other = desk.element("table").rows[0].key.clone();
   desk.answer([("name", &other)]);
   assert_eq!(desk.element("table").rows.len(), count);

   while structure(&desk) != before {
      desk.page().undo();
   }

   desk.set("types_per_species", "9");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.contains("types_per_species is 1 to"))
   );
   assert_eq!(structure(&desk), before);
}

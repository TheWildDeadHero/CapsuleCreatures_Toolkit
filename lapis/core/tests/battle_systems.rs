//! The Battle page's panels of the structure: the battle's context, its words and how battles work.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;

/// The structure as it is now, saved or not.
fn structure(desk: &BattleDesk) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data/structure.json");
   let document = game.workspace().find(&path).expect("the structure is open");
   document.data().clone()
}

#[test]
fn a_name_of_the_context_is_renamed_where_it_is_used() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "battle_context");
   let before = desk.element("list:battle_kinds").value;
   desk.set("list:battle_kinds", &format!("{before}, beta"));
   desk.set("list:battle_kinds", &format!("{before}, gamma"));
   assert_eq!(
      desk.said("report"),
      "Renamed beta to gamma: 0 place(s) naming it followed."
   );
   desk.press("clear:battle_kinds");
   assert!(desk.told().is_some_and(|told| told.contains("is still used by")));
   assert!(desk.element("clear:battle_kinds").enabled);
   desk.press("world");
   desk.answer([("path", "/nothing/world.json")]);
   assert!(desk.said("report").contains("No such file"));

   for _ in 0..2 {
      desk.page().undo();
   }

   assert_eq!(desk.element("list:battle_kinds").value, before);
}

#[test]
fn words_and_plurals_are_the_games() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "terms");
   desk.edit("table", "passive", 1, "talent");
   let words = desk.element("table").rows;
   assert!(words.iter().any(|row| row.cells[1] == "talent"));
   desk.edit("table", "passive", 2, "talenta");
   let given = |desk: &BattleDesk| {
      structure(desk)
         .get("terms")
         .and_then(|terms| terms.get("passive"))
         .cloned()
   };
   assert_eq!(
      given(&desk)
         .and_then(|term| term.text("many").map(str::to_string))
         .as_deref(),
      Some("talenta")
   );
   desk.edit("table", "passive", 1, "  ");
   assert!(desk.window.status().starts_with("A word can't be empty"));
   desk.set("table", "passive");
   desk.press("reset");
   assert!(given(&desk).is_none());
   assert!(!desk.element("reset").enabled);
}

#[test]
fn the_draw_for_unowned_items_and_the_code_page_are_told() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "unowned_roll");
   let before = structure(&desk);
   assert_eq!(desk.element("default").value, "false");
   desk.set("default", "true");
   assert!(!desk.element("outcomes").enabled);
   desk.set("empty", "first");
   assert_eq!(desk.element("empty").value, "first");
   desk.page().undo();
   desk.page().undo();
   assert_eq!(structure(&desk), before);

   desk.show("text");
   assert!(
      desk.said("summary").starts_with("Game: "),
      "{}",
      desk.said("summary")
   );
   desk.press("open");
   desk.window.follow_wishes();
   let front = desk.window.page().map(|page| page.id().to_string());
   assert_eq!(front.as_deref(), Some("project"));
}

//! The Battle page's panels of the delayed hits, field effects, encounter rules and field actions.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::Input;

/// The structure as it is now, saved or not.
fn structure(desk: &BattleDesk) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data/structure.json");
   let document = game.workspace().find(&path).expect("the structure is open");
   document.data().clone()
}

/// A record of a list of the structure.
fn record(desk: &BattleDesk, list: &str, name: &str) -> Json {
   let data = structure(desk);
   let mut records = data.entries(list).iter();
   let own = records.find(|record| record.text("name") == Some(name));
   own.unwrap_or_else(|| panic!("no {name}")).clone()
}

fn undo_all(desk: &mut BattleDesk, before: &Json) {
   const MOST_STEPS: usize = 40;

   for _ in 0..MOST_STEPS {
      if structure(desk) == *before {
         return;
      }

      desk.page().undo();
   }

   panic!("the structure is not as before");
}

/// Renames the chosen record.
fn rename(desk: &mut BattleDesk) {
   desk.press("rename");
   desk.answer([("name", "other")]);
   assert!(desk.rows("records").contains(&"other".to_string()));
   assert_eq!(desk.element("records").value, "other");
}

#[test]
fn a_delayed_hit_is_described() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "delayed_hits");
   let before = structure(&desk);
   desk.press("add");
   desk.answer([("name", "foresight")]);
   assert_eq!(desk.element("records").value, "foresight");
   desk.set("accuracy", "80");
   desk.set("flag.typed", "false");
   let hit = record(&desk, "delayed_hits", "foresight");
   assert_eq!(hit.get("accuracy"), Some(&Json::Integer(80)));
   assert!(desk.said("used_by").ends_with("nothing"));
   rename(&mut desk);
   desk.press("add");
   desk.answer([("name", "other")]);
   assert!(desk.told().is_some());
   desk.press("remove");
   assert!(!desk.rows("records").contains(&"other".to_string()));
   undo_all(&mut desk, &before);
}

#[test]
fn a_field_effect_is_described() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "field_effects");
   let before = structure(&desk);
   desk.press("add");
   desk.answer([("name", "ward")]);
   desk.set("unit", "minutes");
   desk.set("expiry", "It wore off.");
   desk.set("persists", "false");
   let ward = record(&desk, "field_effects", "ward");
   assert_eq!(ward.text("unit"), Some("minutes"));
   assert_eq!(ward.get("persists"), Some(&Json::Bool(false)));
   assert!(desk.said("script_names").contains("expiry script"));
   rename(&mut desk);
   desk.press("add");
   desk.answer([("name", "Not A Name")]);
   assert!(desk.told().is_some());
   undo_all(&mut desk, &before);
}

#[test]
fn a_lead_rule_is_stated_and_cleared() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "encounter_rules");
   let before = structure(&desk);
   desk.set("when", "level >= 5");
   desk.input("when", Input::Enter);
   assert!(desk.said("lead.text").contains("level >= 5"));
   assert_ne!(structure(&desk), before);
   desk.set("when", "nonsense >= 5");
   desk.press("when.apply");
   assert!(desk.told().is_some());
   desk.press("when.clear");
   assert_eq!(desk.element("when").value, "");
   desk.press("add_global");
   desk.answer([("name", "Quiet Grass")]);
   let handlers = desk.element("handlers").rows;
   assert!(handlers.iter().any(|row| row.cells[0].ends_with("Quiet Grass")));
   undo_all(&mut desk, &before);
}

#[test]
fn a_field_action_is_described() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "field_actions");
   let before = structure(&desk);
   desk.press("add");
   desk.answer([("name", "paddle"), ("script", "paddle_out")]);
   assert_eq!(desk.element("records").value, "paddle");
   desk.set("requires", "level >=");
   desk.press("check");
   assert_ne!(desk.said("verdict"), "The engine takes it.");
   desk.press("apply");
   assert!(!record(&desk, "field_actions", "paddle").has("requires"));
   desk.set("requires", "level >= 5");
   desk.press("apply");
   assert_eq!(
      record(&desk, "field_actions", "paddle").text("requires"),
      Some("level >= 5")
   );
   desk.set("ask", "true");
   desk.set("prompt", "Paddle\\nout?");
   assert_eq!(
      record(&desk, "field_actions", "paddle").text("prompt"),
      Some("Paddle\nout?")
   );
   assert_eq!(desk.element("prompt").value, "Paddle\\nout?");
   assert!(
      desk.said("members").contains("\npaddle: member 0 (")
         || desk.said("members").starts_with("paddle: member 0 (")
   );
   rename(&mut desk);
   undo_all(&mut desk, &before);
}

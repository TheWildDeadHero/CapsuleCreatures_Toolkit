//! The Battle page's panel of the species, with its growth tabs.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::Input;

fn open(place: &Place) -> BattleDesk {
   let mut desk = BattleDesk::open(&starter_game(place), "species");
   desk.set("entries", "Emberkit");
   desk
}

fn species(desk: &BattleDesk, name: &str) -> Json {
   desk.entry("species", name)
}

#[test]
fn types_stats_and_passives_are_edited_and_undone() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = open(&place);
   let before = species(&desk, "Emberkit");
   desk.set("type:1", "Wind");
   desk.set("base:0", "99");
   desk.set("passive:1", "(none)");
   desk.set("front", "");
   desk.set("field:kin", "wing");
   desk.set("field:recruit_rate", "7");
   let after = species(&desk, "Emberkit");
   assert_eq!(after.get("types"), Some(&Json::array(["Fire", "Wind"])));
   assert_eq!(after.entries("base")[0], Json::from(99));
   assert_eq!(after.get("passives"), Some(&Json::array(["Blaze Heart"])));
   assert!(!after.has("front"));
   assert_eq!(after.get("fields").and_then(|own| own.text("kin")), Some("wing"));
   assert_eq!(
      after.get("fields").and_then(|own| own.integer("recruit_rate")),
      Some(7)
   );

   for _ in 0..6 {
      desk.page().undo();
   }

   assert_eq!(species(&desk, "Emberkit"), before);
   assert_eq!(desk.page().undo_label(), None);
}

#[test]
fn a_new_name_is_asked_twice_and_followed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = open(&place);
   desk.press("entry.rename");
   desk.answer([("name", "Cinderkit")]);
   assert!(desk.names("species").contains(&"Emberkit".to_string()));
   desk.answer([]);
   assert_eq!(desk.element("entries").value, "Cinderkit");
   assert!(!desk.names("species").contains(&"Emberkit".to_string()));
   desk.press("entry.copy");
   assert_eq!(desk.names("species").len(), 20);
   desk.press("entry.delete");
   assert_eq!(desk.names("species").len(), 19);
   desk.press("entry.new");
   desk.answer([("name", "Newkit")]);
   assert_eq!(desk.element("entries").value, "Newkit");
}

#[test]
fn moves_are_learned_and_items_held() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = open(&place);
   desk.set("learn.level", "3");
   desk.set("learn.move", "Harden");
   desk.press("learn.add");
   assert!(
      species(&desk, "Emberkit")
         .entries("learnset")
         .contains(&Json::array([Json::from(3), "Harden".into()]))
   );
   desk.input("learnset", Input::Value("0\u{1E}1".to_string()));
   desk.press("learn.remove");
   assert_eq!(species(&desk, "Emberkit").entries("learnset").len(), 7);
   desk.press("teach.add");
   assert_eq!(desk.said("teach.moves"), "Harden");
   desk.set("held.item", "Tonic");
   desk.set("held.chance", "5%");
   desk.press("held.set");
   assert!(
      desk.said("held.items").contains("Tonic"),
      "{}",
      desk.said("held.items")
   );
   assert!(
      desk.said("preview.stats").starts_with("HP "),
      "{}",
      desk.said("preview.stats")
   );
}

#[test]
fn rules_forms_and_yields_are_edited() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = open(&place);
   desk.set("growth.rule.table", "0");
   assert_eq!(desk.element("growth.rule.when").value, "level >= 20");
   desk.set("growth.rule.level", "20");
   desk.set("growth.rule.trigger", "level_up");
   assert_eq!(desk.said("growth.rule.result"), "Emberkit becomes Emberbrand");
   desk.set("growth.rule.when", "level >= 30");
   desk.press("growth.rule.apply");
   assert_eq!(desk.said("growth.rule.result"), "Emberkit nothing happens");
   desk.press("growth.rule.add");
   assert_eq!(species(&desk, "Emberkit").entries("transforms").len(), 2);

   desk.set("growth.tabs", "growth.forms");
   desk.set("growth.form.name", "blaze");
   desk.set("growth.form.types", "Fire, Wind");
   desk.press("growth.form.add");
   desk.set("growth.form.table", "blaze");
   assert_eq!(desk.element("growth.form.types").value, "Fire,Wind");
   desk.press("growth.form.remove");
   desk.answer([]);
   assert!(!species(&desk, "Emberkit").has("forms"));

   desk.set("growth.tabs", "growth.yields");
   desk.set("growth.yield.stat.hp", "2");
   assert!(
      desk.said("growth.yield.result").contains("hp +4"),
      "{}",
      desk.said("growth.yield.result")
   );

   desk.set("growth.tabs", "growth.combine");
   desk.set("growth.combine.move", "Harden");
   desk.press("growth.combine.add");
   desk.set("growth.combine.moves", "1");
   desk.press("growth.combine.up");
   assert_eq!(
      species(&desk, "Emberkit").get("combine_moves"),
      Some(&Json::array(["Harden", "Smolder"]))
   );
}

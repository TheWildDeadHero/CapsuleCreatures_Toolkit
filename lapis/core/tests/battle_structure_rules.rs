//! The Battle page's panels of the structure's rules: recruiting, turns, progression, training, step effects and
//! nurseries.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::{Input, Side};

fn desk(place: &Place, panel: &str) -> BattleDesk {
   BattleDesk::open(&starter_game(place), panel)
}

/// A section of the structure.
fn section(desk: &BattleDesk, key: &str) -> Json {
   desk.structure().get(key).cloned().unwrap_or_default()
}

fn undo_all(desk: &mut BattleDesk, steps: usize, before: &Json) {
   for _ in 0..steps {
      desk.page().undo();
   }

   assert_eq!(&desk.structure(), before);
}

#[test]
fn recruiting_shows_its_odds_as_its_rules_change() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "recruit");
   let before = desk.structure();
   let odds = desk.said("odds");
   assert!(odds.contains("a check") || odds.contains("sure"), "{odds}");
   assert!(desk.said("items").starts_with("Items that recruit: "));
   desk.set("preview.hp", "1");
   assert_ne!(desk.said("odds"), "");
   desk.set("checks", "5");
   desk.set("keep.status", "false");
   assert_eq!(section(&desk, "recruit").entries("keep").len(), 1);
   desk.edit("bonuses", "Doze", 1, "30");
   desk.edit("bonuses", "Doze", 1, "");
   assert!(
      !section(&desk, "recruit")
         .get("status_bonus")
         .expect("bonuses")
         .has("Doze")
   );
   desk.set("message.check", "(none)");
   desk.set("break_free", "orb_free, orb_wobble");
   assert_eq!(section(&desk, "recruit").entries("break_free").len(), 2);
   desk.set("break_free", "no_such_message");
   assert!(desk.told().is_some());
   desk.set("rate", "(none)");
   desk.press("disable");
   assert!(desk.told().is_some(), "an item recruits");
   undo_all(&mut desk, 7, &before);
}

#[test]
fn a_turn_reorders_its_effects_and_phases() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "turn");
   let before = desk.structure();
   desk.set("bracket.run", "40");
   desk.set("move_priority", "false");
   assert_eq!(
      section(&desk, "turn")
         .get("brackets")
         .and_then(|own| own.integer("move")),
      Some(0)
   );
   desk.input(
      "order",
      Input::DropBeside("item".to_string(), "status".to_string(), Side::Above),
   );
   assert_eq!(desk.rows("order")[0], "item");
   desk.press("order.down");
   assert_eq!(desk.rows("order")[1], "item");
   desk.set("phases", "1");
   assert!(desk.element("use_order").value == "false");
   desk.input("sources", Input::CheckRow("weather".to_string(), false));
   let phases = section(&desk, "turn").entries("end_of_turn").to_vec();
   assert_eq!(phases[1].entries("sources").len(), 6);
   desk.set("use_order", "true");
   assert!(!section(&desk, "turn").entries("end_of_turn")[1].has("sources"));
   desk.press("phase.down");
   assert_eq!(desk.element("phases").value, "2");
   desk.press("phase.remove");
   assert!(desk.told().is_some(), "a turn has a battlers phase");
   desk.set("setting.tie", "position");
   desk.press("reset.brackets");
   assert!(desk.element("bracket.run").is_default);
   desk.set("allow_eggs", "true");
   undo_all(&mut desk, 10, &before);
}

#[test]
fn a_generation_entry_is_added_derived_and_tried() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "progression");
   let before = desk.structure();
   assert_eq!(desk.element("entries").rows.len(), 4);
   desk.set("learn.on_full", &other(&desk, "learn.on_full"));
   desk.set("new_role", "friendship");
   let role = desk.element("new_role").choices[0].key.clone();
   desk.set("new_role", &role);
   desk.press("add");

   if desk.told().is_some() {
      // The role is filled already: derive one that is there.
      desk.set("entries", "1");
   }

   let steps = if desk.element("entries").rows.len() == 5 {
      2
   } else {
      1
   };
   desk.set("entry.way", "derived");
   desk.set("entry.expression", "1 + 1");
   desk.press("preview.run");
   assert_eq!(desk.said("preview.result"), "= 2");
   desk.set("entry.range", "0");
   assert!(desk.window.status().contains("two whole numbers"));
   desk.set("entry.range", "0 3");
   let at: usize = desk.element("entries").value.parse().expect("a place");
   let entry = section(&desk, "generation").as_array().expect("a list")[at].clone();
   assert_eq!(entry.get("range"), Some(&Json::array([0, 3])));
   undo_all(&mut desk, steps + 3, &before);
}

/// A word a choice does not have now.
fn other(desk: &BattleDesk, id: &str) -> String {
   let element = desk.element(id);
   let choice = element.choices.iter().find(|choice| choice.key != element.value);
   choice.expect("another word").key.clone()
}

#[test]
fn training_and_context_values_change() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "growth_training");
   let before = desk.structure();
   desk.set("cancel.level_up", "false");
   assert_eq!(section(&desk, "transformation").entries("cancel").len(), 1);
   desk.set("learn", "false");
   desk.edit("contexts", "time_of_day", 2, "day, morning, evening, night");
   desk.answer([]);
   let contexts = section(&desk, "transformation")
      .entries("context_values")
      .to_vec();
   assert_eq!(contexts[0].entries("values")[0].as_text(), Some("day"));
   desk.press("context.add");
   desk.answer([("name", "altitude"), ("values", "")]);
   desk.edit("contexts", "altitude", 2, "0,9");
   desk.edit("contexts", "altitude", 3, "4");
   let contexts = section(&desk, "transformation")
      .entries("context_values")
      .to_vec();
   assert_eq!(contexts[1].get("range"), Some(&Json::array([0, 9])));
   assert_eq!(contexts[1].integer("default"), Some(4));
   desk.set("contexts", "altitude");
   desk.press("context.remove");
   desk.set("stat_cap", "20");
   desk.edit("yields", "hp", 1, "(none)");
   assert!(
      !section(&desk, "training")
         .get("yields")
         .expect("yields")
         .has("hp")
   );
   desk.set("training", "false");
   assert!(section(&desk, "training").is_null());
   undo_all(&mut desk, 10, &before);
}

#[test]
fn a_step_effect_is_renamed_with_what_names_it() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "step_effects");
   let before = desk.structure();
   assert_eq!(
      desk.rows("effects"),
      ["blight", "bond", "grove_check", "egg_cycle"]
   );
   assert!(!desk.element("handlers").rows.is_empty());
   desk.set("effects", "grove_check");
   desk.press("rename");
   desk.answer([("name", "garden_check")]);
   assert_eq!(section(&desk, "nursery").text("check"), Some("garden_check"));
   desk.set("every", "90");
   desk.set("message.hurt", "blight_survived");
   desk.set("damage", "survive");
   desk.press("remove");
   assert!(desk.told().is_some(), "the nursery names it");
   desk.press("add");
   desk.answer([("name", "sand")]);
   assert_eq!(desk.element("effects").value, "sand");
   desk.press("remove");
   undo_all(&mut desk, 6, &before);
}

#[test]
fn nurseries_and_eggs_are_switched_and_set() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "nursery");
   let before = desk.structure();
   assert!(desk.said("egg.info").contains("Methods delivering eggs"));
   desk.set("egg.name", "Ovum");
   desk.set("nursery.fee", "true");
   desk.set("nursery.fee.value", "10 * levels_gained");
   assert!(
      desk.said("fees").contains("5 levels gained: 50"),
      "{}",
      desk.said("fees")
   );
   desk.press("add");
   assert_eq!(
      section(&desk, "nurseries").as_array().map(|own| own.len()),
      Some(2)
   );
   desk.press("remove");
   let row = desk.element("refusals").rows[0].key.clone();
   desk.edit("refusals", &row, 2, "true");
   desk.set("transfer", "hatch");
   assert_eq!(desk.structure().text("transfer_eggs"), Some("hatch"));
   desk.set("has_nursery", "false");
   assert!(section(&desk, "nursery").is_null());
   undo_all(&mut desk, 8, &before);
}

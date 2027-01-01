//! The Battle page's panels of the conditions, the move categories, and the move flags and tags.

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

#[test]
fn a_new_volatile_gets_fields_texts_and_logic() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "conditions");
   let before = structure(&desk);
   desk.set("tabs", "volatile");
   desk.press("add");
   desk.answer([("name", "Haze")]);
   assert_eq!(desk.element("records").value, "Haze");
   desk.set("field.duration.word", "range");
   desk.set("field.duration.hi", "3");
   assert_eq!(
      record(&desk, "volatiles", "Haze").get("duration"),
      Some(&Json::array([1, 3]))
   );
   desk.set("field.counts", "end_of_turn");
   desk.set("field.skip", "always");
   desk.set("field.chain.on", "true");
   desk.set("field.chain.den", "3");
   let haze = record(&desk, "volatiles", "Haze");
   assert_eq!(haze.get("skip"), Some(&Json::Bool(true)));
   assert_eq!(haze.text("counts"), Some("end_of_turn"));
   assert_eq!(
      haze.get("chain").and_then(|chain| chain.get("den")),
      Some(&Json::Integer(3))
   );
   desk.set("field.duration.word", "turn");
   assert!(!record(&desk, "volatiles", "Haze").has("counts"));
   desk.set("field.skip", "often");
   assert!(desk.told().is_some());
   desk.press("texts.add");
   desk.answer([("name", "start")]);
   desk.edit("texts.table", "start", 2, "{nobody} is lost");
   assert!(desk.told().is_some_and(|told| told.contains("nobody")));
   desk.edit("texts.table", "start", 2, "");
   assert!(!record(&desk, "volatiles", "Haze").has("texts"));
   assert!(desk.element("handlers.table").rows.is_empty());
   undo_all(&mut desk, &before);
}

#[test]
fn a_status_is_renamed_everywhere_and_stays_while_named() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "conditions");
   let before = structure(&desk);
   let first = desk.element("records").rows[0].key.clone();
   desk.set("records", &first);
   desk.press("rename");
   desk.answer([("name", "Scorched")]);
   assert_eq!(desk.element("records").value, "Scorched");
   desk.press("copy");
   assert_eq!(desk.element("records").value, "Scorched copy");
   desk.press("remove");
   assert_ne!(desk.element("records").value, "Scorched copy");
   undo_all(&mut desk, &before);
   assert_eq!(desk.element("records").rows[0].key, first);
}

#[test]
fn categories_come_from_the_types_and_back() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "categories");
   let before = structure(&desk);
   desk.press("add");
   desk.answer([("name", "odd")]);
   desk.edit("table", "odd", 2, "true");
   let odd = record(&desk, "categories", "odd");
   assert!(odd.has("offense") && odd.has("defense"));
   desk.edit("table", "odd", 2, "false");
   assert!(!record(&desk, "categories", "odd").has("offense"));
   desk.edit("table", "odd", 1, "even");
   assert_eq!(desk.element("table").value, "even");
   desk.press("remove");
   desk.set("hit", "true");
   assert!(!desk.element("hits").rows.is_empty());
   desk.set("mode", "type");
   assert!(!desk.element("types").rows.is_empty());
   let kind = desk.element("types").rows[0].key.clone();
   desk.edit("types", &kind, 1, "nothing");
   assert!(desk.told().is_some());
   undo_all(&mut desk, &before);
}

#[test]
fn a_used_flag_stays_and_its_uses_follow_a_new_name() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "flags");
   let before = structure(&desk);
   let rows = desk.element("flags.table").rows;
   let used = rows.iter().find(|row| row.cells[2] != "0").expect("a used flag");
   let (name, uses) = (used.key.clone(), used.cells[2].clone());
   desk.set("flags.table", &name);
   desk.press("flags.remove");
   assert!(desk.told().is_some());
   desk.edit("flags.table", &name, 1, "renamed");
   let rows = desk.element("flags.table").rows;
   let renamed = rows.iter().find(|row| row.key == "renamed").expect("the flag");
   assert_eq!(renamed.cells[2], uses);
   desk.press("tags.add");
   desk.answer([("name", "calm")]);
   desk.set("tags.suppress", "calm");
   assert_eq!(structure(&desk).text("weather_suppress_tag"), Some("calm"));
   desk.input(
      "tags.table",
      Input::EditCell("calm".into(), 1, "Not lower".into()),
   );
   assert!(desk.told().is_some());
   undo_all(&mut desk, &before);
}

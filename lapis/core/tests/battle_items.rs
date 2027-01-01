//! The Battle page's panels of passives, items and shops, and of the test saves.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::{self, Json};

#[test]
fn items_get_a_pocket_a_price_and_use_logic() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "passives_items");
   desk.set("entries", "Recharge");
   desk.set("announced", "false");
   let passive = desk.element("entries").value;
   assert_eq!(
      desk.entry("passives", &passive).get("announce"),
      Some(&Json::Bool(false))
   );
   desk.page().undo();
   assert!(!desk.entry("passives", &passive).has("announce"));

   desk.set("tabs", "items");
   desk.press("entry.new");
   desk.answer([("name", "Lure Orb")]);
   desk.set("pocket", "orbs");
   desk.set("price", "250");
   desk.set("holdable", "false");
   assert!(desk.element("add:use_battle").enabled);
   desk.press("add:use_battle");
   assert!(
      desk.said("use_text").contains("on use_battle {"),
      "{}",
      desk.said("use_text")
   );
   assert!(!desk.element("add:use_battle").enabled);
   assert_eq!(desk.element("recruit.bonus").value, "10");
   desk.set("recruit.bonus", "15");
   desk.press("recruit.set");
   assert!(desk.said("recruit.info").starts_with("recruits with bonus 15"));
   let item = desk.entry("items", "Lure Orb");
   assert_eq!(item.text("pocket"), Some("orbs"));
   assert_eq!(item.integer("price"), Some(250));
   assert_eq!(item.text("target"), Some("battler"));
   assert_eq!(item.text("use"), Some("battle"));
   desk.set("target", "member");
   assert!(desk.compiled().len() > 1);
}

#[test]
fn shops_sell_items() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "passives_items");
   desk.set("tabs", "shops");
   desk.press("shop.new");
   desk.answer([("name", " Night Market ")]);
   assert_eq!(desk.element("shop.list").value, "Night Market");
   desk.set("sold.item", "Tonic");
   desk.press("sold.add");
   assert!(
      desk.rows("sold.list")[0].starts_with("Tonic  "),
      "{:?}",
      desk.rows("sold.list")
   );
   desk.press("shop.rename");
   desk.answer([("name", "Corner Shop")]);
   assert_eq!(
      desk.told().as_deref(),
      Some("Rename shop: there is already a shop 'Corner Shop'")
   );
   desk.press("sold.remove");
   assert!(desk.rows("sold.list").is_empty());
   desk.press("shop.delete");
   assert!(!desk.names("shops").contains(&"Night Market".to_string()));
}

#[test]
fn a_test_save_is_filled_and_exported() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "test_save");
   assert_eq!(desk.said("problems"), "No test save: New... makes one.");
   desk.press("new");
   desk.answer([("name", "one")]);
   assert_eq!(desk.element("saves").value, "one");
   desk.set("bag.count", "3");
   desk.press("bag.put");
   assert_eq!(desk.element("bag.slots").rows.len(), 1);
   desk.set("bag.count", "1");
   desk.press("bag.take");
   assert_eq!(desk.element("bag.slots").rows[0].cells[1], "2");
   desk.press("box.put");
   assert_eq!(desk.element("box.creatures").rows.len(), 1);
   desk.press("nursery.leave");
   desk.set("nursery.result", "Emberkit");
   desk.set("game.version", "2");
   desk.set("game.size", "8");
   desk.set("game.digits", "0a 0b\n0c");
   desk.press("game.apply");
   assert_eq!(
      desk.said("game.info"),
      "game block: version 2, 8 bytes (3 up to the last non-zero byte)"
   );
   desk.set("game.digits", "0a 0");
   desk.press("game.apply");
   assert_eq!(
      desk.told().as_deref(),
      Some("Game block: the bytes are hex digits, two per byte")
   );
   let file = std::fs::read_to_string(place.file("testsaves/one.json"));
   let saved = json::parse(&file.expect("the test save is written")).expect("JSON");
   assert_eq!(saved.entries("boxes").len(), 1);
   assert!(saved.has("game"));
   let target = place.file("one.sav");
   desk.press("export");
   desk.answer([("path", &target.display().to_string())]);
   assert!(target.is_file(), "{}", desk.window.status());
   desk.press("game.remove");
   desk.press("game.file");
   desk.answer([("path", &target.display().to_string())]);
   assert!(
      desk
         .said("game.info")
         .starts_with("game block: version 2, 8 bytes")
   );
   desk.press("box.take");
   assert!(desk.element("box.creatures").rows.is_empty());
}

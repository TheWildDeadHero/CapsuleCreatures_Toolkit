//! The Battle page's panels of moves, types, parties, presenters and the other data.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;

#[test]
fn a_move_is_edited_and_undone() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "moves");
   let name = desk.element("entries").value;
   let before = desk.entry("moves", &name);
   desk.set("power", "77");
   desk.set("never_misses", "true");
   desk.set("priority", "2");
   let flag = "flag:contact";
   let had_flag = desk.element(flag).value == "true";
   desk.set(flag, if had_flag { "false" } else { "true" });
   let after = desk.entry("moves", &name);
   assert_eq!(after.integer("power"), Some(77));
   assert_eq!(after.get("accuracy"), Some(&Json::Null));
   assert_eq!(after.integer("priority"), Some(2));
   assert_eq!(after.entries("flags").contains(&Json::from("contact")), !had_flag);

   for _ in 0..4 {
      desk.page().undo();
   }

   assert_eq!(desk.entry("moves", &name), before);
}

#[test]
fn a_click_on_the_chart_steps_a_matchup() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "types");
   assert_eq!(desk.page().undo_label(), None);
   let (width, height) = desk.size("chart");
   desk.click("chart", width - 5.0, height - 5.0);
   assert_eq!(desk.page().undo_label().as_deref(), Some("Type chart"));
   desk.page().undo();
   assert_eq!(desk.page().undo_label(), None);
   desk.set("color", "9");
   let name = desk.element("entries").value;
   assert_eq!(desk.entry("types", &name).integer("color"), Some(9));
}

#[test]
fn members_and_presenters_of_a_party_are_edited() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "parties");
   let name = desk.element("entries").value;
   let count = desk.entry("parties", &name).entries("members").len();
   desk.press("member.add");
   desk.set("member.level", "12");
   desk.set("member.item", "Tonic");
   desk.set("member.move:0", "Harden");
   let party = desk.entry("parties", &name);
   let members = party.entries("members");
   assert_eq!(members.len(), count + 1);
   let last = &members[count];
   assert_eq!(last.integer("level"), Some(12));
   assert_eq!(last.text("item"), Some("Tonic"));
   assert_eq!(last.get("moves"), Some(&Json::array(["Harden"])));
   desk.set("member.move:0", "(none)");
   assert!(!desk.entry("parties", &name).entries("members")[count].has("moves"));
   desk.press("member.remove");
   assert_eq!(desk.entry("parties", &name).entries("members").len(), count);

   let shown = desk.element("presenter.list").rows.len();

   if shown == 0 {
      desk.press("presenter.add");
      assert_eq!(desk.element("presenter.list").rows.len(), 1);
   }

   desk.press("presenter.remove");
   assert_eq!(desk.element("presenter.list").rows.len(), shown.saturating_sub(1));
   assert!(!desk.said("intro").is_empty());
}

#[test]
fn a_presenter_is_edited_and_plays() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "presenters");
   assert_eq!(desk.said("preview.problem"), "");
   desk.set("offset.x", "4");
   let name = desk.element("entries").value;
   let at = desk.entry("presenters", &name).entries("at")[0].clone();
   assert_eq!(at, Json::from(4));
   desk.press("preview.play");
   assert!(desk.page().is_moving());
   desk.wait(|desk| !desk.window.page().is_some_and(|page| page.is_moving()));
   desk.press("preview.play");
   desk.press("preview.stop");
   assert!(desk.element("preview.stop").kind == studio_core::studio::Kind::Button);
   desk.set("intro", "{oops} hello");
   assert_ne!(desk.said("intro.note"), "");
}

#[test]
fn other_data_is_edited_as_json() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "data");
   desk.press("new");
   desk.answer([("name", "Bold")]);
   assert_eq!(
      desk.element("list").rows.last().map(|row| row.cells[0].clone()),
      Some("Bold".to_string())
   );
   desk.set("json.text", r#"{"percent": 1}"#);
   desk.press("json.apply");
   assert_eq!(desk.said("problem"), "An entry is an object with a \"name\".");
   desk.set("section", "growth");
   assert!(!desk.element("list").enabled);
   desk.set("json.text", "[");
   desk.press("json.apply");
   assert!(
      desk.said("json.status").starts_with("JSON error"),
      "{}",
      desk.said("json.status")
   );
}

#[test]
fn point_handlers_of_a_passive_are_edited() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "passives_items");
   desk.press("entry.new");
   desk.answer([("name", "Plain Coat")]);
   desk.press("handlers.add");
   assert_eq!(desk.element("handlers.table").rows.len(), 1);
   desk.edit("handlers.table", "0", 1, "{ nonsense }");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.starts_with("Point handler code: "))
   );
   desk.press("handlers.remove");
   assert_eq!(desk.element("handlers.table").rows.len(), 0);
}

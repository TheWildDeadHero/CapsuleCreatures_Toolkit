//! The Battle page's panel of the combination methods.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, engine_folder, engine_game, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;

/// More steps back than a test takes.
const MOST_STEPS: usize = 60;

fn method(desk: &BattleDesk, name: &str) -> Json {
   let structure = desk.structure();
   let methods = structure.entries("combine_methods").iter();
   let mut own = methods.filter(|method| method.text("name") == Some(name));
   own.next().cloned().unwrap_or_default()
}

/// Takes every step back and looks whether the structure is as it was.
fn undo_to(desk: &mut BattleDesk, before: &Json) {
   for _ in 0..MOST_STEPS {
      desk.page().undo();
   }

   assert_eq!(&desk.structure(), before);
}

/// Opens a test game of the engine, with the one most of them read beside it.
fn fixture(place: &Place, name: &str) -> BattleDesk {
   engine_folder(place, "tests/data/combine", "combine");
   BattleDesk::open(&engine_game(place, &format!("tests/data/{name}")), "combination")
}

#[test]
fn a_method_is_made_and_goes() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "combination");
   let before = desk.structure();
   desk.press("add");
   desk.answer([("name", "altar")]);
   assert_eq!(desk.element("records").value, "altar");
   desk.set("label", "Altar");
   desk.set("afterwards", "consumed");
   desk.set("held_items", "bag");
   desk.set("allow_eggs", "true");
   desk.set("from_boxes", "true");
   desk.set("odds", "50 + count");
   desk.set("count.most", "3");
   desk.set("count.least", "1");
   desk.set("level", "nonsense +");
   assert!(desk.told().is_some());
   desk.edit("slots", "0", 1, "lead");
   desk.edit("slots", "1", 2, "level >= 5");
   desk.edit("slots", "2", 5, "kept");
   let own = method(&desk, "altar");
   let inputs = own.get("inputs").expect("it has inputs");
   assert_eq!(inputs.get("count"), Some(&Json::array([1, 3])));
   assert_eq!(inputs.entries("slots")[0].text("role"), Some("lead"));
   assert_eq!(inputs.entries("slots")[2].text("afterwards"), Some("kept"));
   assert_eq!(own.text("held_items"), Some("bag"));
   assert!(own.get("level").is_none());
   assert!(desk.said("users").contains("no effect logic or script"));
   desk.press("rename");
   desk.answer([("name", "shrine")]);
   assert_eq!(method(&desk, "shrine").text("label"), Some("Altar"));
   desk.press("remove");
   assert_eq!(method(&desk, "shrine"), Json::default());
   desk.set("records", "merge_altar");
   desk.press("remove");
   assert!(desk.told().is_some_and(|told| told.contains("is used by")));
   undo_to(&mut desk, &before);
}

#[test]
fn tables_and_rules_name_the_result() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = fixture(&place, "combine");
   let before = desk.structure();
   assert_eq!(desk.element("table.which").value, "races");
   let cells = desk.element("table.cells");
   let place_of = |value: &str| cells.columns.iter().position(|column| column == value);
   let (sprite, beast) = (
      place_of("sprite").expect("a race"),
      place_of("beast").expect("a race"),
   );
   // A symmetric table shows a pair in both places.
   assert_eq!(cells.rows[beast - 1].cells[sprite], "fiend");
   desk.edit("table.cells", "beast", sprite, "wyrm");
   assert_eq!(desk.element("table.cells").rows[sprite - 1].cells[beast], "wyrm");
   desk.press("table.remove");
   assert!(desk.told().is_some_and(|told| told.contains("used by rule")));
   desk.press("table.add");
   desk.answer([("name", "kinds")]);
   assert_eq!(desk.element("table.key").value, "type");
   assert_eq!(desk.rows("rules").len(), 3);
   assert!(!desk.element("rule.weight").enabled);
   desk.set("result_chooser", "random");
   desk.set("rules", "2");
   desk.set("rule.weight", "3");
   desk.set("rule.chance", "40");
   desk.set("rule.out_of", "50");
   desk.set("pick.choose", "every");
   desk.set("pick.where", "");
   desk.press("rule.up");
   assert_eq!(desk.element("rules").value, "1");
   desk.press("rule.add.recipe");
   desk.answer([("name", "Pixlet, race=beast"), ("gives", "Cube")]);
   desk.press("rule.add.table");
   desk.answer([("name", "kinds")]);
   desk.press("rule.add.expression");
   desk.answer([("name", "a.nothing")]);
   assert!(desk.told().is_some());
   let own = method(&desk, "fusion");
   let rules = own.entries("results");
   assert_eq!(rules.len(), 5);
   assert_eq!(rules[1].get("weight"), Some(&Json::Integer(3)));
   let chance = rules[1].get("chance").expect("it has a chance");
   assert_eq!(chance.integer("out_of"), Some(50));
   let pick = rules[1].get("pick").expect("it picks");
   assert_eq!(pick.text("choose"), Some("every"));
   assert_eq!(pick.text("else"), Some("last"));
   assert!(pick.get("where").is_none());
   assert_eq!(rules[2].text("table"), Some("kinds"));
   desk.press("rule.remove");
   assert_eq!(method(&desk, "fusion").entries("results").len(), 4);
   undo_to(&mut desk, &before);
}

#[test]
fn a_result_inherits_moves_and_lists() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = fixture(&place, "combine_lists");
   let before = desk.structure();
   desk.edit("moves.sources", "known", 2, "3");
   desk.edit("moves.sources", "known", 4, "b");
   desk.edit("moves.sources", "combine_moves", 4, "a");
   desk.edit("moves.sources", "combine_moves", 1, "true");
   desk.set("moves.limit", "3");
   desk.set("moves.push", "true");
   let own = method(&desk, "blend");
   let moves = own.get("moves").expect("it has moves");
   let sources = moves.entries("sources");
   assert_eq!(sources.len(), 2);
   assert_eq!(sources[0].integer("limit"), Some(3));
   assert_eq!(sources[0].text("from"), Some("b"));
   assert!(sources[1].get("from").is_none());
   assert_eq!(moves.integer("limit"), Some(3));
   assert_eq!(desk.element("lists").value, "skill");
   assert!(desk.element("list.part.amounts").enabled);
   desk.set("list.part.amounts", "(none)");
   desk.set("list.part.names", "moves");
   desk.set("list.part.from", "b");
   desk.set("list.part.fill", "false");
   desk.press("list.down");
   desk.press("list.add");
   desk.answer([("name", "stat_genes")]);
   assert_eq!(desk.element("lists").value, "stat_genes");
   assert!(!desk.element("list.part.amounts").enabled);
   let own = method(&desk, "blend");
   let lists = own.entries("lists");
   let roles: Vec<_> = lists.iter().map(|list| list.text("role")).collect();
   assert_eq!(roles, [Some("affinity"), Some("skill"), Some("stat_genes")]);
   assert!(lists[1].get("amounts").is_none());
   assert_eq!(lists[1].text("names"), Some("moves"));
   desk.press("list.remove");
   undo_to(&mut desk, &before);
}

#[test]
fn a_preview_says_what_inputs_give() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = fixture(&place, "combine");
   assert_eq!(desk.said("preview"), "(choose the inputs)");
   desk.set("preview.input.0", "Pixlet");
   desk.set("preview.input.1", "Pupkin");
   desk.set("preview.input.2", "Implet");
   assert!(
      desk.said("preview").contains("Owlseer"),
      "{}",
      desk.said("preview")
   );
   desk.set("preview.state", "moon_phase");
   assert_eq!(desk.said("preview"), "(no preview: 'moon_phase': NAME=VALUE)");
   desk.set("preview.state", "moon_phase=full");
   assert!(desk.said("preview").contains("Owlseer"));
   desk.set("records", "echo");
   assert!(!desk.has("preview.input.2"));
}

#[test]
fn a_preview_takes_items_and_boxed_creatures() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let boxed = r#"{"schema": "capsule.testsave/1", "pockets": {}, "boxes": [
      {"slot": 4, "species": "Pupkin", "level": 9}, {"slot": 1, "species": "Pixlet", "level": 3}]}"#;
   place.write("testsaves/mine.json", boxed);
   let mut desk = fixture(&place, "combine_ingredients");
   assert_eq!(desk.element("preview.number.1").value, "99");
   desk.set("preview.save", "mine");
   assert_eq!(desk.element("preview.input.0").value, "slot 1: Pixlet Lv 3");
   assert!(!desk.has("preview.number.0"));
   desk.set("preview.input.1", "Ether");
   assert!(
      desk.said("preview").contains("Owlseer"),
      "{}",
      desk.said("preview")
   );
   desk.set("preview.number.1", "0");
   assert!(
      !desk.said("preview").contains("Owlseer"),
      "{}",
      desk.said("preview")
   );
   // An item's slot has no requirement; taking a creature instead needs other rules first.
   desk.edit("slots", "1", 2, "level > 2");
   assert!(desk.told().is_none());
   desk.edit("slots", "1", 4, "2");
   desk.edit("slots", "1", 3, "");
   assert!(desk.told().is_some());
   let own = method(&desk, "brew");
   let slots = own.get("inputs").expect("inputs").entries("slots");
   assert_eq!(slots[1].integer("quantity"), Some(2));
}

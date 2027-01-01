//! Details of the Battle page's panels: what one panel's edit does to another, tables edited in their cells, and what
//! saving and taking back reach.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;

/// A game with a panel in front.
fn desk(place: &Place, panel: &str) -> BattleDesk {
   BattleDesk::open(&starter_game(place), panel)
}

/// The text of a file of the battle as it was saved.
fn saved(place: &Place, name: &str) -> String {
   let path = place.file(&format!("data/{name}"));
   std::fs::read_to_string(path).expect("the file is there")
}

/// The texts of a row of a table.
fn cells(desk: &BattleDesk, table: &str, key: &str) -> Vec<String> {
   let rows = desk.element(table).rows;
   let row = rows.iter().find(|row| row.key == key);
   row.unwrap_or_else(|| panic!("no row {key}")).cells.clone()
}

#[test]
fn titles_follow_the_words_of_the_game() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "terms");
   assert_eq!(cells(&desk, "table", "party")[3], "game word");
   desk.edit("table", "move", 1, "Ability");
   assert_eq!(
      cells(&desk, "table", "move"),
      ["move", "Ability", "Abilities", "game word, plural derived"]
   );
   desk.show("moves");
   assert_eq!(desk.said("entries_title"), "Ability list");
   desk.show("terms");
   desk.set("table", "move");
   desk.press("reset");
   assert_eq!(
      cells(&desk, "table", "move"),
      ["move", "Move", "Moves", "engine default"]
   );
}

#[test]
fn a_cost_is_typed_in_its_table_and_taken_out_again() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "moves");
   desk.set("entries", "Fireball");
   let before = desk.entry("moves", "Fireball");
   desk.edit("costs.table", "ep", 1, "12");
   assert_eq!(cells(&desk, "costs.table", "ep")[1], "12");
   assert_eq!(cells(&desk, "costs.table", "ep")[2], "this move");
   desk.edit("costs.table", "ep", 1, "12 +");
   assert!(desk.told().is_some(), "a broken formula is refused");
   desk.set("costs.table", "ep");
   desk.press("reset_cost");
   assert_ne!(cells(&desk, "costs.table", "ep")[2], "this move");
   desk.page().undo();
   desk.page().undo();
   assert_eq!(desk.entry("moves", "Fireball"), before);
}

#[test]
fn flags_the_manifest_does_not_declare_stay() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = starter_game(&place);
   let text = saved(&place, "battle.json");
   let (was, odd) = ("    \"contact\",", "    \"odd\",\n    \"contact\",");
   assert!(text.contains(was));
   place.write("data/battle.json", &text.replacen(was, odd, 1));
   let mut desk = BattleDesk::open(&game, "moves");
   let moves = desk.manifest();
   let moves = moves.entries("moves");
   let with_odd = moves
      .iter()
      .find(|entry| entry.entries("flags").contains(&Json::from("odd")));
   let name = with_odd
      .and_then(|entry| entry.text("name"))
      .expect("the move is there");
   desk.set("entries", name);
   desk.set("flag:contact", "false");
   let flags = desk.entry("moves", name).entries("flags").to_vec();
   assert!(flags.contains(&Json::from("odd")), "{flags:?}");
   assert!(!flags.contains(&Json::from("contact")), "{flags:?}");
}

#[test]
fn a_message_is_typed_renamed_and_kept_while_named() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "messages");
   desk.edit("table", "missed", 4, "{user} swings wide!");
   assert_eq!(cells(&desk, "table", "missed")[4], "{user} swings wide!");
   desk.edit("table", "missed", 4, "{nobody} swings wide!");
   assert!(desk.told().is_some() || !cells(&desk, "table", "missed")[5].is_empty());
   desk.press("add");
   desk.answer([("name", "taunt")]);
   desk.edit("table", "taunt", 1, "jeer");
   assert_eq!(cells(&desk, "table", "jeer")[1], "jeer");
}

#[test]
fn a_new_member_is_as_strong_as_the_last() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "parties");
   let name = desk.element("entries").value;
   let level = |desk: &BattleDesk| {
      let party = desk.entry("parties", &name);
      party
         .entries("members")
         .last()
         .and_then(|member| member.integer("level"))
   };
   let last = level(&desk);
   desk.press("member.add");
   assert_eq!(level(&desk), last);
   assert!(last.is_some_and(|last| last > 1));
}

#[test]
fn species_have_as_many_types_as_the_chart_says() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "species");
   assert!(desk.has("type:1") && !desk.has("type:2"));
   desk.show("chart");
   desk.set("added_types", "0");
   desk.set("types_per_species", "3");
   desk.show("species");
   assert!(desk.has("type:2"));
   desk.press("teach.add");
   let name = desk.element("entries").value;
   assert_eq!(desk.entry("species", &name).entries("teachable").len(), 1);
}

#[test]
fn the_other_data_names_the_file_it_edits() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "data");
   assert_eq!(desk.said("file"), "In battle.json");
   desk.set("section", "stats");
   assert_eq!(desk.said("file"), "In structure.json");
   desk.set("json.text", "{broken");
   desk.press("json.apply");
   assert!(
      desk
         .said("json.status")
         .starts_with("JSON error, line 1: Expecting")
   );
   assert_eq!(desk.page().undo_label(), None);
}

#[test]
fn undo_takes_back_edits_of_both_files_in_their_order() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "moves");
   let before = (desk.manifest(), desk.structure());
   let fallback = before
      .0
      .get("rules")
      .and_then(|rules| rules.text("fallback_move"));
   let fallback = fallback.unwrap_or("Struggle").to_string();
   desk.set("entries", &fallback);
   desk.press("entry.rename");
   desk.answer([("name", "Flail")]);
   desk.window.save();
   assert!(saved(&place, "battle.json").contains(r#""name": "Flail""#));
   assert!(!saved(&place, "structure.json").contains(&format!("\"{fallback}\"")));
   desk.page().undo();
   assert_eq!((desk.manifest(), desk.structure()), before);
}

#[test]
fn a_number_typed_after_saving_is_used() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "passives_items");
   desk.set("tabs", "passives_items\u{1D}items");
   desk.set("entries", "Remedy");
   desk.set("price", "60");
   desk.window.save();
   desk.set("field.amount", "40");
   desk.press("field.set");
   assert!(
      desk.said("field.info").starts_with("starts ward for 40"),
      "{}",
      desk.said("field.info")
   );
   assert_eq!(desk.page().undo_label().as_deref(), Some("Item field effect"));
}

#[test]
fn a_categorys_stats_are_chosen_in_its_row() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "categories");
   desk.edit("table", "physical", 3, "agility");
   assert_eq!(cells(&desk, "table", "physical")[3], "agility");
   desk.edit("table", "status", 3, "agility");
   assert_eq!(
      cells(&desk, "table", "status")[3],
      "",
      "a status move has no stats"
   );
   desk.set("hit", "true");
   let hit_types = desk.structure().get("hit_category_by_type").cloned();
   assert_eq!(
      hit_types
         .and_then(|types| types.text("Fire").map(str::to_string))
         .as_deref(),
      Some("physical")
   );
   desk.page().undo();
   assert_eq!(desk.structure().get("hit_category_by_type"), None);
}

#[test]
fn a_tag_suppresses_the_weather_and_flags_change_places() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "flags");
   desk.set("flags.table", "contact");
   desk.press("flags.down");
   assert_eq!(cells(&desk, "flags.table", "contact")[0], "1");
   desk.page().undo();
   assert_eq!(cells(&desk, "flags.table", "contact")[0], "0");
   desk.press("tags.add");
   desk.answer([("name", "calm")]);
   desk.set("tags.suppress", "calm");
   assert_eq!(desk.structure().text("weather_suppress_tag"), Some("calm"));
   desk.press("tags.remove");
   assert!(desk.told().is_some_and(|told| told.contains("still used by")));
}

#[test]
fn a_party_chosen_shows_who_leads() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "encounter_rules");
   assert_eq!(desk.said("preview"), "member 0 (Sproutle) leads");
   desk.set("when", "level > 6");
   desk.press("when.apply");
   assert_eq!(desk.said("preview"), "member 1 (Breezle) leads");
   desk.press("when.clear");
   assert_eq!(desk.said("preview"), "member 0 (Sproutle) leads");
}

#[test]
fn a_scenario_follows_a_partys_new_name() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "bench");
   desk.press("scenario.new");
   desk.answer([("name", "duel")]);
   let names = |desk: &BattleDesk| format!("{:?}", desk.window.page().expect("a page").form());
   assert!(names(&desk).contains("Novice Kit"));
   desk.show("parties");
   desk.set("entries", "Novice Kit");
   desk.press("entry.rename");
   desk.answer([("name", "Ace")]);
   desk.show("bench");
   assert!(!names(&desk).contains("Novice Kit"));
   desk.show("parties");
   desk.page().undo();
   desk.show("bench");
   assert!(names(&desk).contains("Novice Kit"));
}

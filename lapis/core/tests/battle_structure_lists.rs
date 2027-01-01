//! The Battle page's panels of the structure's lists: stats, roles, passive slots, species fields, pockets, storage
//! and formats.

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

/// Undoes so many steps and checks that the structure is the one before.
fn undo_all(desk: &mut BattleDesk, steps: usize, before: &Json) {
   for _ in 0..steps {
      desk.page().undo();
   }

   assert_eq!(&desk.structure(), before);
}

#[test]
fn every_panel_of_the_structure_opens_without_a_problem() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "record");
   let before = desk.structure();
   let panels = [
      ("record", "Record"),
      ("stats", "Stats"),
      ("passive_slots", "Passive slots"),
      ("species_fields", "Species fields"),
      ("pockets", "Pockets"),
      ("recruit", "Recruit"),
      ("storage", "Storage"),
      ("formats", "Formats"),
      ("turn", "Turn"),
      ("progression", "Progression"),
      ("growth_training", "Growth & training"),
      ("step_effects", "Step effects"),
      ("nursery", "Nursery"),
   ];

   for (panel, title) in panels {
      desk.show(panel);
      let errors = desk.element("errors");
      assert!(
         !errors.label.starts_with("Not compiling"),
         "{title}: {}",
         errors.label
      );
      assert_eq!(desk.told(), None, "{title}");
   }

   assert_eq!(desk.structure(), before);
   assert_eq!(desk.compiled(), "battle data compiles");
}

#[test]
fn stats_are_added_renamed_and_removed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "stats");
   let before = desk.structure();
   let own = desk.rows("table").len();
   let names = |desk: &BattleDesk| -> Vec<String> {
      let stats = desk.structure();
      let names = stats.entries("stats").iter().filter_map(|stat| stat.text("name"));
      names.map(str::to_string).collect()
   };
   let first = names(&desk)[0].clone();
   desk.edit("table", &first, 0, "vigor");
   assert_eq!(desk.told(), None);
   assert_eq!(names(&desk)[0], "vigor");
   assert_eq!(desk.rows("table").len(), own);
   desk.set("table", "vigor");
   desk.press("remove");
   assert!(desk.told().is_some(), "a stat in use stays");
   desk.press("add");
   desk.answer([("name", "luck")]);
   assert_eq!(desk.told(), None);
   assert!(names(&desk).contains(&"luck".to_string()));
   desk.edit("table", "luck", 1, "Luck");
   desk.set("table", "luck");
   desk.press("remove");
   undo_all(&mut desk, 4, &before);
}

#[test]
fn passive_slots_follow_their_table() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "passive_slots");
   let before = desk.structure();
   let slots = |desk: &BattleDesk| -> Vec<String> {
      let rows = desk.element("table").rows;
      rows.into_iter().map(|row| row.key).collect()
   };
   assert_eq!(slots(&desk), ["first", "second", "hidden"]);
   desk.edit("table", "second", 1, "other");
   desk.edit("table", "hidden", 2, "true");
   let rolled = desk.structure().entries("passive_slots")[2]
      .get("rolled")
      .cloned();
   assert_ne!(rolled, Some(Json::Bool(false)));
   desk.set("table", "hidden");
   desk.press("up");
   // Saved creatures keep the slot's number, so the user is asked first.
   desk.answer([]);
   assert_eq!(slots(&desk), ["first", "hidden", "other"]);
   assert!(desk.said("used").starts_with("hidden is used by: "));
   undo_all(&mut desk, 3, &before);
}

#[test]
fn species_fields_take_numbers_and_say_who_reads_them() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "species_fields");
   let before = desk.structure();
   assert!(desk.said("budget").starts_with("7/16 species fields"));
   desk.edit("table", "recruit_rate", 3, "90");
   desk.edit("table", "recruit_rate", 2, "nothing");
   assert!(desk.window.status().contains("width: a whole number"));
   desk.edit("table", "recruit_rate", 2, "1");
   assert!(desk.told().is_some(), "the default does not fit one bit");
   desk.set("table", "kin");
   desk.set("new.name", "weight");
   desk.set("new.width", "9");
   desk.press("new.add");
   let fields = desk.structure();
   let added = &fields.entries("species_fields")[6];
   assert_eq!(
      (added.text("name"), added.integer("width")),
      (Some("weight"), Some(9))
   );
   desk.press("remove");
   undo_all(&mut desk, 3, &before);
}

#[test]
fn pockets_and_boxes_are_set_in_their_tables() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "pockets");
   let before = desk.structure();
   desk.edit("table", "orbs", 3, "12");
   desk.edit("table", "orbs", 5, "name");
   desk.edit("table", "orbs", 1, "spheres");
   let pocket = desk.structure().entries("pockets")[1].clone();
   assert_eq!(pocket.text("name"), Some("spheres"));
   assert_eq!(
      (pocket.integer("capacity"), pocket.text("sort")),
      (Some(12), Some("name"))
   );
   desk.set("table", "spheres");
   desk.press("remove");
   assert!(desk.told().is_some(), "a pocket with items stays");
   undo_all(&mut desk, 3, &before);

   desk.show("storage");
   assert_eq!(desk.said("state"), "8 storage boxes.");
   desk.edit("table", "2", 1, "Cave");
   assert_eq!(
      desk
         .structure()
         .get("storage")
         .expect("storage")
         .entries("names")
         .len(),
      8
   );
   desk.set("names", "Crate {n}");
   desk.set("box_count", "3");
   assert_eq!(desk.element("table").rows[2].cells[1], "Crate 3");
   desk.press("disable");
   assert!(desk.said("state").starts_with("No storage boxes"));
   undo_all(&mut desk, 4, &before);
}

#[test]
fn a_format_changes_its_sides_and_places() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "formats");
   let before = desk.structure();
   let format = |desk: &BattleDesk, at: usize| desk.structure().entries("formats")[at].clone();
   desk.set("side.1", "2");
   assert_eq!(
      format(&desk, 0).entries("sides")[1]
         .as_array()
         .map(|own| own.len()),
      Some(2)
   );
   desk.edit("places", "0", 2, "70");
   assert_eq!(format(&desk, 0).entries("layout")[0], Json::array([70, 92]));
   desk.edit("places", "0", 2, "left");
   assert!(desk.window.status().contains("whole numbers"));
   desk.edit("stands", "0", 1, "10");
   assert!(format(&desk, 0).has("stands"));
   desk.press("clear_stands");
   desk.set("party_max", "0");
   assert!(!format(&desk, 0).has("party_max"));
   desk.press("entry.copy");
   assert_eq!(desk.structure().entries("formats").len(), 3);
   desk.press("entry.delete");
   undo_all(&mut desk, 7, &before);
   assert!(desk.size("preview").0 > 0.0);
}

#[test]
fn a_custom_role_joins_the_record_and_leaves_it() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = desk(&place, "record");
   let before = desk.structure();
   desk.set("party_size", "4");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.contains("larger than a party of 4"))
   );
   desk.set("custom.name", "shine");
   desk.set("custom.width", "3");
   desk.press("custom.add");
   assert_eq!(desk.told(), None);
   let role = |desk: &BattleDesk| {
      let layout = desk
         .structure()
         .get("monster_layout")
         .cloned()
         .unwrap_or_default();
      let roles = layout.entries("roles").to_vec();
      let found = roles
         .into_iter()
         .find(|role| role.text("custom") == Some("shine"));
      found.and_then(|role| role.integer("width"))
   };
   assert_eq!(role(&desk), Some(3));
   desk.edit("table", "shine", 3, "5");
   assert_eq!(role(&desk), Some(5));
   desk.set("table", "shine");
   desk.press("remove");

   if role(&desk).is_some() {
      desk.answer([]);
   }

   assert_eq!(role(&desk), None);
   undo_all(&mut desk, 3, &before);
}

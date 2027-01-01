//! The Battle page: its navigator, its menu, and the panel of the messages.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::studio::{Answer, Input};

#[test]
fn the_navigator_lists_the_panels_and_marks_changed_files() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "messages");
   assert_eq!(desk.compiled(), "battle data compiles");
   assert_eq!(desk.said("errors"), "Compiles.");
   assert_eq!(
      desk.element("battle.nav").rows[0].cells,
      ["Content", "battle.json"]
   );

   desk.press("add");
   desk.answer([("name", "hello_there")]);
   assert_eq!(desk.element("table").value, "hello_there");
   assert_eq!(
      desk.element("battle.nav").rows[0].cells,
      ["Content", "battle.json *"]
   );
   desk.edit("table", "hello_there", 4, "Hello!");
   assert_eq!(
      desk
         .manifest()
         .get("messages")
         .and_then(|own| own.text("hello_there")),
      Some("Hello!")
   );
   desk.edit("table", "hello_there", 1, "good_bye");
   assert_eq!(desk.element("table").value, "good_bye");

   for _ in 0..3 {
      desk.page().undo();
   }

   assert!(
      !desk
         .manifest()
         .get("messages")
         .is_some_and(|own| own.has("good_bye") || own.has("hello_there"))
   );
}

#[test]
fn one_file_is_saved_and_a_refusal_is_told() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "messages");
   desk.press("add");
   desk.answer([("name", "Not A Key")]);
   assert!(desk.told().is_some_and(|told| told.starts_with("Add message: ")));
   desk.press("add");
   desk.answer([("name", "hello")]);
   desk.page().command("battle.save_file");
   assert_eq!(desk.page().take_status().as_deref(), Some("Saved battle.json"));
   assert!(
      place
         .read("data/battle.json")
         .get("messages")
         .is_some_and(|own| own.has("hello"))
   );
   desk.page().command("battle.validate");
   assert_eq!(
      desk.page().take_status().as_deref(),
      Some("The battle data compiles.")
   );
}

#[test]
fn new_battle_data_starts_from_a_template() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = place.file("reference/project.json");
   place.write("reference/project.json", r#"{"schema": "capsule.project/1"}"#);
   let mut desk = BattleDesk::open(&game, "messages");
   desk.page().input("battle.new", Input::Press);
   assert!(desk.has("new.templates"));
   desk.page().input("new.folder", Input::Value(String::new()));
   desk.page().input("new.create", Input::Press);
   assert_eq!(desk.said("new.message"), "name the folder");
   let folder = place.file("fresh").display().to_string();
   desk.page().input("new.folder", Input::Value(folder));
   desk.page().input("new.create", Input::Press);
   assert!(desk.has("battle.nav"));
   assert_eq!(desk.compiled(), "battle data compiles");
}

#[test]
fn a_battle_of_the_old_single_form_is_split() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = starter_game(&place);
   let mut merged = place.read("data/battle.json");
   let structure = place.read("data/structure.json");
   merged.remove("structure");

   for (key, value) in structure.as_object().expect("an object") {
      if key != "schema" {
         merged.set(key, value.clone());
      }
   }

   place.write("data/battle.json", &studio_core::json::format(&merged));
   std::fs::remove_file(place.file("data/structure.json")).expect("it was there");
   let mut desk = BattleDesk::open(&game, "messages");
   let ask = desk.page().take_ask().expect("it offers to split");
   assert_eq!(ask.title, "Split battle data");
   desk.page().answer(&ask.id, &Answer::Accept(Default::default()));
   assert!(desk.has("battle.nav"));
   assert_eq!(desk.compiled(), "battle data compiles");
}

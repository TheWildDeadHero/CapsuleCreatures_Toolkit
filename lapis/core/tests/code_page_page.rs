//! The page of a game's code page.

mod common;

use std::rc::Rc;

use common::{Place, has_engine};
use studio_core::json;
use studio_core::studio::assets::CodePagePage;
use studio_core::studio::{Button, Element, Game, GameRef, Input, Page, Pointer, accepted};

fn game(place: &Place) -> GameRef {
   place.write(
      "reference/project.json",
      r#"{"schema": "capsule.project/1", "assets": "data/assets.json"}"#,
   );
   place.write(
      "data/assets.json",
      r#"{"schema": "capsule.assets/1", "assets": [{"key": "text:HI", "kind": "text", "text": "Caf\u00e9"}]}"#,
   );
   Game::open(&place.file("reference/project.json")).expect("the game opens")
}

fn element(page: &CodePagePage, id: &str) -> Element {
   page.form().find(id).expect("an element").clone()
}

fn set(page: &mut CodePagePage, id: &str, value: &str) {
   page.input(id, Input::Value(value.to_string()));
}

#[test]
fn a_game_gets_and_changes_its_own_page() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = game(&place);
   let mut page = CodePagePage::new(&game);
   assert!(element(&page, "header").label.contains("engine's default page"));
   assert!(!element(&page, "character").enabled);
   assert_eq!(element(&page, "missing").rows[0].key, "é");
   page.input("own", Input::Press);
   assert!(page.form().find("own").is_none(), "{:?}", page.take_status());
   assert!(element(&page, "header").label.starts_with("Language "));

   let canvas = page.canvas("grid").expect("the grid");
   let (x, y) = (24.0 + 40.0 * 1.5, 24.0 + 24.0 * 8.5);
   canvas.pointer(Pointer::Press(Button::Left, x, y));
   canvas.pointer(Pointer::Release);
   assert!(element(&page, "character").label.contains("81"));
   page.canvas("grid").expect("the grid").key("Right");
   assert!(element(&page, "character").label.contains("82"));
   page.canvas("grid").expect("the grid").key("Left");
   assert!(element(&page, "character").label.contains("81"));
   set(&mut page, "missing", "é");
   page.input("give", Input::Press);
   assert_eq!(element(&page, "character").value, "é");
   assert_eq!(element(&page, "missing").rows[0].key, "");
   page.undo();
   assert_eq!(element(&page, "missing").rows[0].key, "é");
   set(&mut page, "missing", "é");
   page.input("fold", Input::Press);
   let ask = page.take_ask().expect("what it encodes as");
   page.answer(&ask.id, &accepted([("target", "e")]));
   assert_eq!(element(&page, "aliases").rows[0].cells, ["é", "e"]);
   set(&mut page, "character", "ü");
   page.input("unset", Input::Press);
   assert_eq!(element(&page, "character").value, "");
   set(&mut page, "aliases", "é");
   page.input("remove_alias", Input::Press);
   assert!(element(&page, "aliases").rows.is_empty());

   assert!(page.is_dirty());
   page.save().expect("the page is saved");
   let project = Rc::clone(game.project().expect("a project"));
   assert!(!project.is_dirty());
   let saved = json::load(&place.file("reference/project.json")).expect("the project is there");
   assert!(saved.has("text"));
}

//! The Assets page: its menu, a game without a manifest, and the tabs for texts, credits and the manifest itself.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, asset_game};
use common::{Place, has_engine};
use studio_core::studio::{MarkStyle, Tone};

const TEXTS: &str = r#"{"schema": "capsule.assets/1", "assets": [
   {"key": "text:HELLO", "kind": "text", "text": "Hello"},
   {"key": "text:CREDITS HEAD 1", "kind": "text", "text": "MUSIC"},
   {"key": "text:CREDITS NAMES 1", "kind": "text", "text": "Ada\nBob"}]}"#;

fn text_of(desk: &AssetsDesk, key: &str) -> String {
   desk.asset(key).text("text").unwrap_or_default().to_string()
}

#[test]
fn texts_are_edited_and_checked() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, TEXTS);
   let mut desk = AssetsDesk::open(&game, "text");
   assert_eq!(desk.rows("texts"), ["text:HELLO"]);
   assert_eq!(desk.said("checks"), "Fits.");
   assert_eq!(desk.size("preview"), (480.0, 320.0));

   desk.set("text", "Hi \u{6F22}");
   let marks = desk.element("text").marks;
   assert_eq!(
      (marks[0].start, marks[0].length, marks[0].style),
      (3, 1, MarkStyle::Problem)
   );
   assert!(desk.said("checks").contains("error:"));
   desk.page().undo();
   assert_eq!(text_of(&desk, "text:HELLO"), "Hello");

   desk.press("new");
   desk.answer([("key", "text:HELLO")]);
   let told = desk.told().expect("the key is refused");
   assert!(told.starts_with("New text: "), "{told}");
   desk.press("new");
   desk.answer([("key", "text:BYE")]);
   assert_eq!(desk.element("texts").value, "text:BYE");
   desk.press("rename");
   desk.answer([("key", "text:LATER")]);
   assert_eq!(desk.element("texts").value, "text:LATER");
   desk.press("delete");
   assert_eq!(desk.rows("texts"), ["text:HELLO"]);
}

#[test]
fn every_asset_is_checked_beside_the_window() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, TEXTS);
   let mut desk = AssetsDesk::open(&game, "text");
   desk.wait(|desk| !desk.window.page().expect("a page").is_moving());
   desk.set("text", "\u{6F22}");
   desk.wait(|desk| desk.element("texts").rows[0].tone == Tone::Problem);
   desk.page().command("assets.validate");
   let told = desk.told().expect("the problem is told");
   assert!(told.contains("3 assets · 1 with problems"), "{told}");
}

#[test]
fn credits_are_pages() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, TEXTS);
   let mut desk = AssetsDesk::open(&game, "credits");
   assert_eq!(desk.rows("pages"), ["01  MUSIC"]);
   desk.press("add");
   assert_eq!(desk.rows("pages"), ["01  MUSIC", "02  HEADING"]);
   desk.press("up");
   assert_eq!(desk.rows("pages"), ["01  HEADING", "02  MUSIC"]);
   desk.set("heading", "");
   assert_eq!(desk.rows("pages")[0], "01  (no heading)");
   desk.set("names", "1\n2\n3\n4\n5");
   assert!(desk.said("checks").starts_with("names: "));
   desk.press("remove");
   assert_eq!(text_of(&desk, "text:CREDITS NAMES 01"), "Ada\nBob");

   desk.press("export");
   let file = place.file("credits.txt");
   desk.answer([("path", file.to_str().expect("a plain path"))]);
   assert_eq!(
      std::fs::read_to_string(&file).expect("the file is there"),
      "MUSIC\nAda\nBob\n"
   );
   place.write("more.txt", "ART\nCy\n\nCODE\nDee\n");
   desk.press("import");
   desk.answer([("path", place.file("more.txt").to_str().expect("a plain path"))]);
   assert_eq!(desk.rows("pages"), ["01  ART", "02  CODE"]);
}

#[test]
fn the_manifest_lists_files() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = asset_game(&place, TEXTS);
   place.write(
      "data/more.json",
      r#"{"schema": "capsule.assets/1", "assets": [{"key": "text:MORE", "kind": "text", "text": "more"}]}"#,
   );
   place.write(
      "data/text/texts.en.json",
      r#"{"schema": "capsule.texts/1", "language": "en", "texts": {"text:A": "one"}}"#,
   );
   let mut desk = AssetsDesk::open(&game, "manifest");
   let more = place.file("data/more.json");
   desk.press("includes.add");
   desk.answer([("path", more.to_str().expect("a plain path"))]);
   assert_eq!(desk.rows("includes.list"), ["more.json"]);
   let table = place.file("data/text/texts.en.json");
   desk.press("text_tables.add");
   desk.answer([("path", table.to_str().expect("a plain path"))]);
   assert_eq!(desk.told(), None);
   assert_eq!(desk.rows("text_tables.list"), ["text/texts.en.json"]);
   assert_eq!(desk.said("language_state"), "A build takes en.");
   desk.set("language", "en");
   assert_eq!(desk.manifest().text("language"), Some("en"));
   desk.press("check");
   let result = desk.said("result");
   assert!(result.starts_with("Compiles: 5 assets"), "{result}");
   desk.press("includes.remove");
   assert!(desk.rows("includes.list").is_empty());
}

#[test]
fn a_game_without_a_manifest_gets_one() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   place.write("reference/project.json", r#"{"schema": "capsule.project/1"}"#);
   place.write("other.json", r#"{"schema": "capsule.bestiary/1", "species": []}"#);
   let mut desk = AssetsDesk::open(&place.file("reference/project.json"), "text");
   desk
      .page()
      .input("assets.create", studio_core::studio::Input::Press);
   assert_eq!(
      place.read("reference/project.json").text("assets"),
      Some("data/assets.json")
   );
   desk.show("text");
   assert!(desk.rows("texts").is_empty());

   desk.page().command("assets.open");
   desk.answer([("path", place.file("other.json").to_str().expect("a plain path"))]);
   assert!(desk.has("data.tree"));
   desk.page().input("data.close", studio_core::studio::Input::Press);

   desk.press("new");
   desk.answer([("key", "text:ONE")]);
   desk.page().command("assets.save_as");
   desk.answer([("path", place.file("copy.json").to_str().expect("a plain path"))]);
   assert_eq!(place.read("copy.json").list("assets").map(Vec::len), Some(1));
   assert!(desk.has("texts"));
}

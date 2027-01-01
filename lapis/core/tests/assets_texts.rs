//! The Assets page's tabs for text tables, fonts, text boxes and menus.

#[path = "common/assets_desk.rs"]
mod assets_desk;
mod common;

use assets_desk::{AssetsDesk, engine_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::{MarkStyle, Page};

const OPTIONS: &str = "tests/data/field_options";

/// An English table with a box, which the engine's sample has none of.
const ENGLISH: &str = r#"{"schema": "capsule.texts/1", "language": "en",
   "box": {"font": "box", "width": 40, "lines": 2}, "fonts": {"box": "../box.font.json"},
   "texts": {"text:FIELD_OPTIONS.HELLO": {"text": "AB"}, "text:FIELD_OPTIONS.ONLY_EN": {"text": "A"}}}"#;

fn table(desk: &AssetsDesk, place: &Place, path: &str) -> Json {
   let game = desk.window.game().expect("a game");
   let document = game.workspace().find(&place.file(path));

   document.expect("the file is open").data().clone()
}

#[test]
fn a_table_is_edited_and_measured() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, OPTIONS);
   place.write("data/text/en.json", ENGLISH);
   let mut desk = AssetsDesk::open(&game, "text_tables");
   assert_eq!(
      desk.rows("texts"),
      ["text:FIELD_OPTIONS.HELLO", "text:FIELD_OPTIONS.ONLY_EN"]
   );
   assert_eq!(desk.size("preview"), (480.0, 320.0));
   assert!(desk.said("summary").contains("authored texts checked"));
   assert!(desk.said("missing").contains("fr lacks 1 keys (1 from en)"));

   desk.set("text", "A{NOPE}");
   assert_eq!(desk.element("text").marks[0].style, MarkStyle::Problem);
   assert!(desk.said("verdict").starts_with("Does not compile: "));
   assert_eq!(desk.rows("texts")[0], "! text:FIELD_OPTIONS.HELLO");
   assert_eq!(
      desk.window.page().and_then(Page::undo_label),
      Some("Edit text".to_string())
   );
   desk.page().undo();

   let id = desk.id("text");
   desk.page().cursor_moved(&id, 1);
   desk.page().command("insert:{PAUSE}");
   assert_eq!(desk.element("text").value, "A{PAUSE}B");
   desk.set("wrap", "original");
   desk.set("box_width", "5");
   assert!(!desk.said("verdict").is_empty());

   desk.press("new");
   desk.answer([("key", "text:MORE")]);
   assert_eq!(desk.element("texts").value, "text:MORE");
   desk.set("missing_only", "true");
   assert!(desk.rows("language_grid").contains(&"text:MORE".to_string()));
   desk.press("rename");
   desk.answer([("key", "text:LESS")]);
   desk.press("remove");
   assert_eq!(desk.rows("texts").len(), 2);
   desk.set("language", "(every language)");
   assert!(!table(&desk, &place, "data/text/en.json").has("language"));
}

#[test]
fn a_text_is_fitted_while_typed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, OPTIONS);
   place.write("data/text/en.json", ENGLISH);
   let mut desk = AssetsDesk::open(&game, "text_tables");
   let fits = desk.said("summary");
   assert!(fits.contains("0 lines wider"), "{fits}");
   desk.set("wrap", "original");
   desk.set("text", &format!("AB\n{}", "AB".repeat(40)));
   assert!(
      desk.said("verdict").contains("wider than the box"),
      "{}",
      desk.said("verdict")
   );
   assert_eq!(desk.element("lines").rows.len(), 2);
   assert!(desk.said("summary").contains("1 lines wider"));
   desk.set("text", "AB\nA");
   assert_eq!(desk.said("verdict"), "Fits the box.");
   desk.page().save().expect("the table is saved");
   let saved = std::fs::read_to_string(place.file("data/text/en.json")).expect("the table");
   assert!(saved.contains("AB\\nA"));
}

#[test]
fn a_glyph_is_painted() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, "tests/data/ui");
   let mut desk = AssetsDesk::open(&game, "fonts");
   let count = desk.rows("glyph_list").len();
   assert!(count > 0);
   assert!(desk.said("verdict").starts_with("Compiles for the code page"));
   let file = "data/ui.font.json";
   let key = desk.element("glyph_list").value;
   let rows = |desk: &AssetsDesk| -> String {
      let font = table(desk, &place, file);
      let glyph = font.get("glyphs").and_then(|glyphs| glyphs.get(&key));
      let rows = glyph.expect("the glyph").entries("rows");
      rows.iter().filter_map(Json::as_text).collect()
   };
   desk.set("value", "2");
   desk.drag("glyph", (1.0, 1.0), (40.0, 1.0));
   assert!(rows(&desk).starts_with('2'));
   assert_eq!(rows(&desk).chars().nth(2), Some('2'));
   desk.page().undo();
   assert!(!rows(&desk).starts_with('2'));

   desk.set("width", "3");
   assert_eq!(desk.element("glyph_list").rows[0].cells[2], "3");
   desk.set("glyph_height", "4");
   desk.set("letter_spacing", "2");
   assert_eq!(table(&desk, &place, file).integer("letter_spacing"), Some(2));
   desk.press("remove");
   assert_eq!(desk.rows("glyph_list").len(), count - 1);
   desk.press("add");
   desk.answer([("key", &key)]);
   assert_eq!(desk.element("glyph_list").value, key);
}

#[test]
fn a_text_box_is_styled_and_typed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, OPTIONS);
   let mut desk = AssetsDesk::open(&game, "text_boxes");
   let key = "text_box:FIELD_OPTIONS_MESSAGE";
   assert_eq!(desk.element("styles").value, key);
   assert_eq!(desk.size("preview"), (480.0, 320.0));
   desk.set("text", "text:FIELD_OPTIONS.HELLO");
   assert!(desk.said("summary").contains("frame"), "{}", desk.said("summary"));

   let window = |desk: &AssetsDesk, name: &str| {
      let style = desk.asset(key);
      style.get("window").and_then(|window| window.integer(name))
   };
   desk.set("window.width", "9");
   assert_eq!(window(&desk, "width"), Some(9));
   desk.set("window.speedup", "none");
   desk.page().undo();
   desk.set("bank.2", "#102030");
   desk.set("stored", "true");
   let palette = desk.asset(key).entries("palette").to_vec();
   assert_eq!(palette[1].as_text(), Some("#102030"));
   desk.set("frame_own", "true");
   desk.set("frame_bank.1", "#ff0000");
   desk.set("line.1", "7");
   desk.set("arrow.steps", "1, x");
   assert!(desk.window.status().starts_with("arrow steps are numbers"));

   desk.set("controls", "3");
   desk.press("control_remove");
   assert!(desk.element("controls").rows.is_empty());
   desk.set("control_number", "5");
   desk.press("control_set");
   assert_eq!(desk.rows("controls"), ["5"]);
   desk.press("apply");
   let table = table(&desk, &place, "data/text/en.json");
   assert!(table.has("box"));

   desk.press("copy");
   desk.answer([("key", "text_box:OTHER")]);
   assert_eq!(desk.element("styles").value, "text_box:OTHER");
   desk.press("remove");
   assert_eq!(desk.rows("styles"), [key]);
   desk.press("bar.play");
   desk.wait(|desk| !desk.window.page().expect("a page").is_moving());
}

#[test]
fn a_menu_is_tried() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let game = engine_game(&place, "apps/sandbox_menu/data");
   let mut desk = AssetsDesk::open(&game, "menu_styles");
   let styles = desk.rows("styles");
   assert!(styles.iter().any(|style| style.ends_with("  (menu)")));
   let before = desk.said("summary");
   assert!(!before.is_empty());
   desk.set("try.items", "One\n Two \n\nThree");
   desk.press("clear");
   desk.press("press.down");
   desk.press("press.a");
   assert_eq!(desk.element("try.script").value, "down a");
   desk.set("try.script", "wait 3 down a");
   assert!(
      desk.said("cursor_text").starts_with("cursor 1"),
      "{}; {}",
      desk.said("cursor_text"),
      desk.said("summary")
   );
   desk.set("field.row_height", "20");
   desk.set("cancel_key.START", "true");
   let key = desk.element("styles").value;
   let menu = desk.asset(&key).get("menu").cloned().expect("a menu");
   assert_eq!(menu.integer("row_height"), Some(20));
   assert_eq!(
      menu.entries("cancel_keys").last().and_then(Json::as_text),
      Some("START")
   );
   desk.press("take");
   assert!(!desk.asset(&key).has("menu"));
   assert!(desk.said("checks").contains("has no menu"));
}

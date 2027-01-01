//! The Scripts page: typing, tools, settings, placeholders, and what Undo and saving do.

mod common;

use std::collections::BTreeMap;

use common::{Place, has_engine};
use studio_core::studio::scripts::{ExtensionsPage, ScriptPage};
use studio_core::studio::{Answer, Element, Game, Input, MarkStyle, Page};

const SOURCE: &str =
   "flag met;\nvar coins : u8;\n// a comment\nscript greet {\n   set flag(met);\n   msg \"Hello\";\n}\n";

/// A game with scripts, a battle structure that names one of their flags, and nothing else.
fn game() -> Place {
   let place = Place::new();
   place.write(
      "reference/project.json",
      r#"{"schema": "capsule.project/1", "scripts": "scripts/scripts.json"}"#,
   );
   place.write(
      "scripts/scripts.json",
      r#"{"schema": "capsule.scripts/1", "sources": ["main.cscript"]}"#,
   );
   place.write("scripts/main.cscript", SOURCE);
   place
}

fn page(place: &Place) -> ScriptPage {
   let game = Game::open(&place.file("reference/project.json")).expect("the game opens");
   ScriptPage::new(&game)
}

fn element(page: &dyn Page, id: &str) -> Element {
   page
      .form()
      .find(id)
      .cloned()
      .unwrap_or_else(|| panic!("there is a {id}"))
}

fn accept(values: &[(&str, &str)]) -> Answer {
   let values = values
      .iter()
      .map(|(id, value)| (id.to_string(), value.to_string()));
   Answer::Accept(values.collect::<BTreeMap<_, _>>())
}

fn row_names(table: &Element) -> Vec<&str> {
   table.rows.iter().map(|row| row.cells[0].as_str()).collect()
}

#[test]
fn typing_is_checked_undone_and_saved() {
   if !has_engine() {
      return;
   }

   let place = game();
   let mut page = page(&place);
   let status = page.take_status().unwrap_or_default();
   assert!(
      status.starts_with("Compiles: 1 scripts, 1 flags, 1 variables"),
      "{status}"
   );

   let code = element(&page, "source:main.cscript");
   assert_eq!(code.value, SOURCE);
   let comment = code.marks.iter().find(|mark| mark.style == MarkStyle::Comment);
   assert_eq!(comment.map(|mark| (mark.start, mark.length)), Some((26, 12)));

   let broken = SOURCE.replace("flag(met)", "flag(nobody)");
   page.input("source:main.cscript", Input::Value(broken.clone()));
   assert!(page.is_dirty());
   assert!(!element(&page, "problems").rows.is_empty());
   let code = element(&page, "source:main.cscript");
   assert_eq!(code.label, "main.cscript *");
   let problem = code.marks.iter().find(|mark| mark.style == MarkStyle::Problem);
   assert!(problem.is_some_and(|mark| mark.tip.contains("nobody")));

   page.input("problems", Input::ActivateRow("0".to_string()));
   assert_eq!(element(&page, "source:main.cscript").reveal.line, 5);

   page.undo();
   assert!(!page.is_dirty());
   assert!(page.undo_label().is_none());
   page.redo();
   page.save().expect("it is saved");
   assert!(!page.is_dirty());
   let written = std::fs::read_to_string(place.file("scripts/main.cscript")).expect("the source is there");
   assert_eq!(written, broken);
}

#[test]
fn declarations_are_added_and_renamed() {
   if !has_engine() {
      return;
   }

   let place = game();
   let mut page = page(&place);
   page.input("declare", Input::Press);
   assert_eq!(
      page.take_ask().map(|ask| ask.id).as_deref(),
      Some("scripts.declare")
   );
   page.answer(
      "scripts.declare",
      &accept(&[
         ("kind", "var"),
         ("name", "steps_left"),
         ("source", "main.cscript"),
         ("lifetime", "map"),
         ("type", "u16"),
         ("ranged", "true"),
         ("lowest", "1"),
         ("highest", "500"),
      ]),
   );
   assert_eq!(
      page.take_status().as_deref(),
      Some("main.cscript: var steps_left : u16 map 1..500;")
   );
   assert!(row_names(&element(&page, "outline")).contains(&"steps_left"));

   page.input("outline", Input::Value("item:flag:met".to_string()));
   page.command("rename");
   let ask = page.take_ask().expect("it asks");
   assert!(ask.elements.iter().any(|shown| shown.value == "met"));
   page.answer("scripts.rename", &accept(&[("new", "greeted")]));
   assert_eq!(
      page.take_status().as_deref(),
      Some("Renamed met to greeted in 2 place(s)")
   );
   assert!(
      element(&page, "source:main.cscript")
         .value
         .contains("set flag(greeted);")
   );

   page.undo();
   page.undo();
   assert_eq!(element(&page, "source:main.cscript").value, SOURCE);

   page.answer("scripts.declare", &accept(&[("kind", "flag"), ("name", "met")]));
   assert_eq!(page.take_ask().map(|ask| ask.title).as_deref(), Some("Declare"));
}

#[test]
fn settings_and_placeholders_are_steps_too() {
   if !has_engine() {
      return;
   }

   let place = game();
   let mut page = page(&place);
   page.input("stack_depth", Input::Value("20".to_string()));
   assert!(!page.is_dirty(), "the usual depth is not written");
   page.input("games", Input::Value("base, gold,,".to_string()));
   page.input("vm:resume", Input::Value("next_frame".to_string()));
   assert_eq!(element(&page, "games").value, "base, gold");
   assert_eq!(element(&page, "vm:resume").value, "next_frame");
   page.input("vm:resume", Input::Value("same_frame".to_string()));
   page.input("object_base", Input::Value("1".to_string()));

   page.input("side", Input::Value("holders".to_string()));
   page.input("add_placeholder", Input::Press);
   assert!(page.take_ask().is_some());
   page.answer("scripts.add_placeholder", &accept(&[("name", "player")]));
   let table = element(&page, "placeholders");
   assert_eq!(
      table.rows[0].cells[..2],
      ["player".to_string(), "name".to_string()]
   );
   page.input(
      "placeholders",
      Input::EditCell("player".to_string(), 1, "var".to_string()),
   );
   page.input(
      "placeholders",
      Input::EditCell("player".to_string(), 2, "coins".to_string()),
   );
   page.answer(
      "scripts.add_term",
      &accept(&[("concept", "item"), ("word", "Item")]),
   );
   page.input(
      "terms",
      Input::EditCell("item".to_string(), 2, "Items".to_string()),
   );
   page.save().expect("it is saved");

   let manifest = place.read("scripts/scripts.json");
   assert!(manifest.get("vm").is_none());
   assert_eq!(manifest.integer("object_base"), Some(1));
   assert_eq!(
      manifest
         .get("terms")
         .and_then(|terms| terms.get("item"))
         .map(studio_core::json::plain)
         .as_deref(),
      Some("{'one': 'Item', 'many': 'Items'}")
   );

   while page.undo_label().is_some() {
      page.undo();
   }

   assert!(page.is_dirty());
   assert_eq!(element(&page, "games").value, "");
}

#[test]
fn words_are_completed_and_statements_inserted() {
   if !has_engine() {
      return;
   }

   let place = game();
   let mut page = page(&place);
   page.command("insert:fade");
   assert!(
      element(&page, "source:main.cscript")
         .value
         .starts_with("fade to_black speed 2;"),
      "without a cursor the statement goes to the start, as in a source just opened"
   );
   page.undo();
   let cursor = SOURCE.find("(met)").map_or(0, |at| at + "(m".len());
   let found = page.complete("source:main.cscript", SOURCE, cursor);
   assert_eq!(found.replaced, 1);
   assert!(found.words.contains(&("met".to_string(), "flag".to_string())));

   page.cursor_moved("source:main.cscript", SOURCE.find("   msg").unwrap_or(0));
   page.command("insert:fade");
   assert!(
      element(&page, "source:main.cscript")
         .value
         .contains("\nfade to_black speed 2;   msg")
   );
}

#[test]
fn changes_from_elsewhere_are_taken_over() {
   if !has_engine() {
      return;
   }

   let place = game();
   let mut page = page(&place);
   page.input(
      "source:main.cscript",
      Input::Value(SOURCE.replace("Hello", "Bye")),
   );
   page.save().expect("it is saved");
   place.write("scripts/main.cscript", SOURCE);
   page.shown();
   assert_eq!(element(&page, "source:main.cscript").value, SOURCE);
   assert!(page.undo_label().is_none());
}

#[test]
fn a_game_without_scripts_gets_some() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   place.write("reference/project.json", r#"{"schema": "capsule.project/1"}"#);
   let mut page = page(&place);
   assert!(element(&page, "create").enabled);
   let path = place.file("scripts/scripts.json");
   page.answer("scripts.create", &accept(&[("path", &path.to_string_lossy())]));
   assert_eq!(
      place.read("reference/project.json").text("scripts"),
      Some("scripts/scripts.json")
   );
   assert!(!element(&page, "source:main.cscript").value.is_empty());
}

#[test]
fn extension_manifests_are_listed_with_their_checks() {
   if !has_engine() {
      return;
   }

   let mut page = ExtensionsPage::default();
   page.input("script_sample", Input::Press);
   assert_eq!(element(&page, "progress").rows.len(), 2);
   assert_eq!(
      row_names(&element(&page, "classes")),
      ["Game-specific rules", "Stand-ins", "Not implemented (M6)"]
   );
   page.input("search", Input::Value("beacon".to_string()));
   assert_eq!(element(&page, "commands").rows.len(), 1);
   assert!(
      element(&page, "details")
         .label
         .contains("Implemented by the game: no (its generic stand-in)")
   );
   page.input("report", Input::Press);
   let report = page.take_copied().expect("the report is copied");
   assert!(report.contains("Stand-ins: 1 natives, 1 uses"));

   page.input("sample", Input::Press);
   page.input("search", Input::Value(String::new()));
   page.input("kinds", Input::Value("1".to_string()));
   assert_eq!(element(&page, "commands").rows.len(), 2);
}

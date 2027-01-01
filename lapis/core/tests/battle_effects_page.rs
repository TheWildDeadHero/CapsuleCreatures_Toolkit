//! The Battle page's panel of the effect logic.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::studio::{Input, Tone};

const MOVES: &str = "effects/moves.ceffect";

/// A source's text as it is now, saved or not.
fn source(desk: &BattleDesk, file: &str) -> String {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data").join(file);
   let document = game.workspace().find(&path).expect("the source is open");
   document.source_text()
}

/// The key of the first row of a tree with a text.
fn row_of(desk: &BattleDesk, id: &str, text: &str) -> String {
   let rows = desk.element(id).rows;
   let row = rows.iter().find(|row| row.cells[0].starts_with(text));
   row.unwrap_or_else(|| panic!("no row {text} in {id}")).key.clone()
}

#[test]
fn blocks_are_put_in_changed_moved_and_taken_out() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "effects");
   let before = source(&desk, MOVES);
   desk.set("owners", "move:Smolder");
   assert_eq!(desk.element("handlers").rows.len(), 1);
   assert_eq!(desk.element("source").label, MOVES);
   let condition = row_of(&desk, "blocks", "if odds(90, 100)");
   desk.set("blocks", &condition);
   assert!(desk.said("fields").starts_with("Statement: if"));

   // A condition that is not right yet stays as typed.
   desk.set("field:cond", "odds(80, ");
   assert_eq!(desk.element("field:cond").value, "odds(80, ");
   assert!(desk.has("field:cond.problem"));
   assert_eq!(source(&desk, MOVES), before);
   desk.set("field:cond", "odds(80, 100)");
   assert!(source(&desk, MOVES).contains("if odds(80, 100) {"));
   assert_eq!(desk.element("blocks").value, condition);

   // A read goes where the cursor is.
   let id = desk.id("field:cond");
   desk.page().cursor_moved(&id, 0);
   desk.press("read.insert");
   assert!(desk.element("field:cond").value.ends_with("odds(80, 100)"));
   desk.set("field:cond", "odds(80, 100)");

   let template = row_of(&desk, "palette", "let");
   desk.input("palette", Input::ActivateRow(template));
   let added = desk.element("blocks").value;
   assert_ne!(added, condition);
   assert!(added.starts_with("stmt:"));
   desk.press("statement.up");
   desk.press("statement.delete");
   let say = row_of(&desk, "blocks", "say failed");
   desk.input("blocks", Input::DropRow(say, condition.clone()));
   let text = source(&desk, MOVES);
   let own = &text[text.find("move \"Smolder\"").expect("the move")..];
   let own = &own[..own.find("\n}").expect("its end")];
   assert!(own.find("say failed") < own.find("else"), "{own}");

   while source(&desk, MOVES) != before {
      desk.page().undo();
   }

   assert!(desk.window.status().is_empty() || !desk.window.status().contains(':'));
}

#[test]
fn handlers_answer_hooks_and_show_what_they_cost() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "effects");
   let before = source(&desk, MOVES);
   desk.set("owners", "move:Fireball");
   assert!(desk.said("budget_text").contains("locals"));
   let hooks = desk.element("hook").choices;
   let other = hooks
      .iter()
      .find(|hook| hook.label != "hit" && !hook.label.contains(' '));
   let other = other.expect("a move has other phases").clone();
   desk.set("hook", &other.key);
   desk.press("handler.add");
   assert_eq!(desk.element("handlers").rows.len(), 2);
   assert_eq!(desk.element("handlers").value, "1");
   desk.press("handler.up");
   assert_eq!(desk.element("handlers").value, "0");
   assert!(desk.rows("handlers")[0].starts_with(&other.label));
   desk.press("handler.remove");
   assert_eq!(desk.element("handlers").rows.len(), 1);

   while source(&desk, MOVES) != before {
      desk.page().undo();
   }
}

#[test]
fn text_is_kept_while_it_is_wrong_and_problems_are_shown() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "effects");
   let before = source(&desk, MOVES);
   desk.set("owners", "move:Smolder");
   let reveal = desk.element("source").reveal;
   let line = before
      .lines()
      .position(|line| line.starts_with("move \"Smolder\""));
   assert_eq!(reveal.line, line.expect("the move") + 1);
   let broken = before.replacen("damage;", "damage", 1);
   desk.set("source", &broken);
   assert_eq!(source(&desk, MOVES), broken);
   assert!(desk.has("banner"));
   assert!(!desk.element("handler.remove").enabled);
   assert!(!desk.element("blocks").rows.is_empty());
   desk.press("go_to");
   assert!(desk.element("source").reveal.request > reveal.request);
   assert_eq!(desk.element("diagnostics").rows[0].tone, Tone::Problem);

   let renamed = before.replacen("move \"Smolder\"", "move \"Unheard Of\"", 1);
   desk.set("source", &renamed);
   assert!(!desk.has("banner"));
   assert!(desk.said("errors").contains("error(s)"));
   assert_eq!(desk.element("owners").value, "move:Flare Claw");

   while source(&desk, MOVES) != before {
      desk.page().undo();
   }

   assert_eq!(desk.said("errors"), "The logic checks.");
   let id = desk.id("source");
   let completion = desk.page().complete(&id, "   infl", 7);
   assert!(completion.words.iter().any(|(word, _)| word == "inflict"));
}

#[test]
fn logic_is_taken_given_and_added_and_other_panels_jump_to_it() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "effects");
   let before = source(&desk, MOVES);
   desk.set("owners", "move:Smolder");
   desk.press("logic.remove");
   assert!(!source(&desk, MOVES).contains("\"Smolder\""));
   assert!(desk.element("logic.add").enabled);
   desk.press("logic.add");
   assert!(source(&desk, MOVES).contains("move \"Smolder\""));
   desk.press("logic.remove");
   desk.set("owners", "move:Fireball");
   desk.press("logic.give");
   desk.answer([("name", "Smolder")]);
   assert_eq!(desk.element("owners").value, "move:Smolder");
   desk.set("has_logic", "false");
   let bare = desk
      .element("owners")
      .rows
      .into_iter()
      .find(|row| row.key == "move:Fireball");
   assert_eq!(bare.expect("it has none now").tone, Tone::Faint);

   while source(&desk, MOVES) != before {
      desk.page().undo();
   }

   desk.show("moves");
   desk.set("entries", "Cyclone");
   desk.press("logic.open");
   desk.panel = "effects".to_string();
   assert_eq!(desk.element("owners").value, "move:Cyclone");
}

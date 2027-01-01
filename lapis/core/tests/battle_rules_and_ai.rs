//! The Battle page's panels of the formulas, the pipelines and the AI's profiles.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::{Input, MarkStyle};

/// The ruleset as it is now, saved or not.
fn ruleset(desk: &BattleDesk) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data/ruleset.json");
   let document = game.workspace().find(&path).expect("the ruleset is open");
   document.data().clone()
}

fn cells(desk: &BattleDesk, id: &str, key: &str) -> Vec<String> {
   let rows = desk.element(id).rows;
   let row = rows.into_iter().find(|row| row.key == key);
   row.unwrap_or_else(|| panic!("no row {key}")).cells
}

#[test]
fn formulas_are_changed_analysed_and_tried() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "rules");
   let before = ruleset(&desk);
   let first = desk.element("table").rows[0].key.clone();
   assert!(cells(&desk, "table", &first)[4].starts_with('['));
   desk.edit("table", &first, 2, "low");
   assert_eq!(desk.window.status(), "Ranges are whole numbers.");
   assert_eq!(ruleset(&desk), before);

   // An expression that is not right yet stays as typed and is not stored.
   desk.set("expression", "7 + ");
   assert_eq!(desk.element("expression").value, "7 + ");
   assert!(desk.has("expression_problem"));
   assert_eq!(ruleset(&desk), before);
   desk.set("expression", "7 + 5");
   assert_eq!(cells(&desk, "table", &first)[1], "7 + 5");
   assert!(!desk.has("expression_problem"));
   desk.edit("table", &first, 2, "0");
   desk.edit("table", &first, 3, "100");
   desk.set("slot", &first);
   desk.press("evaluate");
   assert_eq!(desk.said("result"), "= 12");

   desk.edit("table", &first, 1, "7 / nothing");
   assert_eq!(cells(&desk, "table", &first)[4], "error (see tool tip)");
   assert!(desk.said("errors").starts_with("Ruleset: "));
   let marks = desk.element("expression").marks;
   assert!(marks.iter().any(|mark| mark.style == MarkStyle::Problem));

   while ruleset(&desk) != before {
      desk.page().undo();
   }
}

#[test]
fn steps_of_a_pipeline_are_added_changed_and_moved() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "pipelines");
   let before = ruleset(&desk);
   let steps = desk.rows("steps");
   assert!(steps[0].contains("->"), "{}", steps[0]);
   desk.set("steps", "0");
   desk.press("step.add.let");
   assert_eq!(desk.rows("steps").len(), steps.len() + 1);
   assert_eq!(desk.element("steps").value, "1");
   desk.set("step.expression", "3 * level");
   assert!(desk.rows("steps")[1].contains("= 3 * level"));
   desk.set("step.lowest", "1");
   assert!(!desk.rows("steps")[1].contains("clamp"));
   desk.set("step.highest", "20");
   assert!(desk.rows("steps")[1].contains("clamps"));
   assert!(desk.said("step.clamp").starts_with("The clamp can engage"));
   desk.input("steps", Input::DropRow("1".to_string(), "3".to_string()));
   assert!(desk.rows("steps")[3].contains("= 3 * level"));
   assert_eq!(desk.element("steps").value, "3");
   desk.press("step.up");
   desk.press("step.remove");
   assert_eq!(desk.rows("steps"), steps);

   while ruleset(&desk) != before {
      desk.page().undo();
   }

   let optional = ["effect_odds"];
   desk.set("pipeline", optional[0]);
   let is_left_out = before.get("pipelines").is_some_and(|own| !own.has(optional[0]));
   assert_eq!(desk.element("reset").enabled, !is_left_out);
}

#[test]
fn points_are_added_and_removed_and_a_hit_is_computed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "pipelines");
   let before = ruleset(&desk);
   let damage = desk.said("damage");
   assert!(damage.starts_with("Damage "), "{damage}");
   assert!(!desk.element("trace").rows.is_empty());
   desk.set("level", "100");
   desk.set("defender_level", "5");
   assert_ne!(desk.said("damage"), damage);
   let points = desk.rows("points");
   desk.press("point.add");
   desk.answer([("name", "extra")]);
   assert_eq!(desk.rows("points").len(), points.len() + 1);
   desk.edit("points", "extra", 2, "passive, item");
   assert_eq!(cells(&desk, "points", "extra")[2], "passive, item");
   desk.edit("points", "extra", 4, "");
   assert_eq!(desk.window.status(), "A point's range needs both ends.");
   desk.edit("points", "extra", 1, "target");
   desk.press("point.remove");
   assert_eq!(desk.rows("points"), points);
   desk.set("points", "power");
   desk.press("point.remove");
   assert!(desk.told().is_some_and(|told| told.contains("is still used by")));

   while ruleset(&desk) != before {
      desk.page().undo();
   }
}

#[test]
fn profiles_hold_rules_and_numbers() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "ai");
   let before = desk.manifest();
   desk.press("profile.add");
   desk.answer([("name", "careful")]);
   assert_eq!(desk.element("profiles").value, "careful");
   let count = desk.element("rules.table").rows.len();
   desk.press("rules.add");
   assert_eq!(desk.element("rules.table").rows.len(), count + 1);
   desk.set("rules.table", "0");
   let number = desk
      .element("rules.box")
      .children
      .iter()
      .flat_map(|child| &child.children)
      .find(|child| child.id.contains("number:"))
      .cloned();

   if let Some(number) = number {
      let id = number.id.rsplit('\u{1D}').next().expect("a name").to_string();
      desk.set(&id, &number.highest.to_string());
      assert_eq!(desk.element(&id).value, number.highest.to_string());
   }

   desk.press("profile.default");
   assert!(desk.rows("profiles").contains(&"careful (default)".to_string()));
   desk.press("profile.rename");
   desk.answer([("name", "wary")]);
   assert_eq!(desk.element("profiles").value, "wary");
   assert_eq!(desk.said("users"), "wary is used by: no party");

   while desk.manifest() != before {
      desk.page().undo();
   }
}

//! The Battle page's panel of the test bench.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;
use studio_core::studio::{Input, Kind};

/// The bench's panel with a new scenario in front.
fn bench(place: &Place) -> BattleDesk {
   let mut desk = BattleDesk::open(&starter_game(place), "bench");
   desk.press("scenario.new");
   desk.answer([("name", "duel")]);
   desk
}

/// The scenario as it is now, saved or not.
fn scenario(desk: &BattleDesk) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("bench/duel.json");
   let document = game.workspace().find(&path).expect("the scenario is open");
   document.data().clone()
}

#[test]
fn a_scenario_is_made_and_changed() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = bench(&place);
   assert_eq!(desk.rows("scenarios").len(), 1);
   assert!(desk.rows("scenarios")[0].starts_with("bench/duel.json"));
   let before = scenario(&desk);
   desk.set("form.seed", "77");
   assert_eq!(scenario(&desk).integer("seed"), Some(77));
   assert!(desk.rows("scenarios")[0].ends_with(" *"));

   desk.set("form.choices", "move 1\nrun");
   assert_eq!(scenario(&desk).list("choices").map(|own| own.len()), Some(2));

   // What is not right yet stays as typed.
   desk.set("form.choices", "dance");
   assert!(desk.has("form.problem"));
   assert_eq!(desk.element("form.choices").value, "dance");
   assert_eq!(scenario(&desk).list("choices").map(|own| own.len()), Some(2));
   desk.set("form.choices", "first");
   assert!(!desk.has("form.problem"));

   desk.press("form.parties.add");
   let count = desk.element("form.parties").rows.len();
   desk.press("form.members.add");
   assert_eq!(desk.element("form.members").rows.len(), 2);
   desk.edit("form.members", "1", 1, "33");
   let parties = scenario(&desk);
   let party = &parties.list("parties").expect("parties")[count - 1];
   assert_eq!(
      party.list("members").expect("members")[1].integer("level"),
      Some(33)
   );

   desk.press("form.pokes.add");
   assert_eq!(desk.element("form.pokes").rows.len(), 1);
   desk.press("form.pokes.remove");
   assert!(desk.element("form.pokes").rows.is_empty());

   while scenario(&desk) != before {
      desk.page().undo();
   }

   assert_eq!(desk.element("form.parties").rows.len(), count - 1);
}

#[test]
fn a_build_is_cancelled_while_another_panel_is_in_front() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = bench(&place);

   if desk.has("banner") {
      assert!(!desk.element("run").enabled);
      return;
   }

   desk.press("run");
   assert!(!desk.element("run").enabled);
   desk.press("cancel");
   desk.show("effects");
   desk.wait(|desk| !desk.window.page().is_some_and(|page| page.is_moving()));
   desk.show("bench");
   assert_eq!(desk.said("progress"), "Cancelled.");
   assert!(desk.element("run").enabled);
}

/// Waits for the bench as long as the build takes.
fn wait_for_run(desk: &mut BattleDesk) {
   const LOOKS: u64 = 6000;
   const FRAME: u64 = 100;

   for _ in 0..LOOKS {
      desk.now += FRAME;
      let now = desk.now;
      desk.page().tick(now);

      if !desk.element("cancel").enabled {
         return;
      }

      std::thread::sleep(std::time::Duration::from_millis(FRAME));
   }

   panic!("the bench did not end: {}", desk.said("progress"));
}

#[test]
#[ignore = "builds the engine's bench, which takes a minute"]
fn a_run_shows_its_events_and_is_expected() {
   let place = Place::new();
   let mut desk = bench(&place);
   desk.press("run");
   wait_for_run(&mut desk);
   let said = desk.said("progress");
   assert!(said.starts_with("Ran with the default generator: "), "{said}");
   let all = desk.element("events").rows;
   desk.set("filter.VM", "false");
   let fewer = desk.element("events").rows.len();
   assert!(fewer > 0 && fewer < all.len());
   desk.press("expect");
   assert!(
      desk.said("verdict").starts_with("PASS"),
      "{}",
      desk.said("verdict")
   );
   desk.press("check");
   wait_for_run(&mut desk);
   assert!(desk.said("verdict").starts_with("PASS"));

   // Another seed gives another battle.
   desk.set("form.seed", "991");
   desk.set("run_on_save", "true");
   desk.press("scenario.save");
   desk.wait(|desk| desk.element("cancel").enabled);
   wait_for_run(&mut desk);
   let verdict = desk.element("verdict");
   assert_eq!(verdict.kind, Kind::Problem);
   assert!(verdict.label.starts_with("FAIL: "), "{}", verdict.label);

   // A step of an effect leads to its line.
   let step = all
      .iter()
      .find(|row| {
         let mut tips = row.cell_tips.iter();
         tips.any(|(_, tip)| tip.contains("open the source line"))
      })
      .expect("an effect ran");
   desk.set("filter.VM", "true");
   desk.input("events", Input::ActivateRow(step.key.clone()));
   desk.panel = "effects".to_string();
   let source = desk.element("source");
   assert!(source.label.ends_with(".ceffect"));
   assert!(source.reveal.line > 0 && source.reveal.column > 0);
}

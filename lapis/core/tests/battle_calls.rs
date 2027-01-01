//! The Battle page's panel of the contact lists and the call methods.

#[path = "common/battle_desk.rs"]
mod battle_desk;
mod common;

use battle_desk::{BattleDesk, starter_game};
use common::{Place, has_engine};
use studio_core::json::Json;

/// The structure as it is now, saved or not.
fn structure(desk: &BattleDesk) -> Json {
   let game = desk.window.game().expect("a game is open");
   let path = game.folder().expect("a folder").join("data/structure.json");
   let document = game.workspace().find(&path).expect("the structure is open");
   document.data().clone()
}

fn calls(desk: &BattleDesk) -> Json {
   structure(desk).get("calls").cloned().unwrap_or_default()
}

#[test]
fn a_list_and_a_method_are_made_and_go() {
   const MOST_STEPS: usize = 40;

   if !has_engine() {
      return;
   }

   let place = Place::new();
   let mut desk = BattleDesk::open(&starter_game(&place), "calls");
   let before = structure(&desk);
   assert!(!desk.element("methods.add").enabled);
   desk.press("lists.add");
   desk.set("lists.name", "book");
   desk.set("lists.field.capacity", "7");
   desk.set("lists.field.accepts", "alike < 2");
   desk.press("methods.add");
   desk.set("methods.name", "ask");
   desk.set("methods.field.odds", "50 + calls");
   desk.set("methods.field.fee", "callee.level * 10");
   desk.set("methods.field.rest", "nonsense +");
   assert!(desk.told().is_some());
   assert!(desk.said("preview").contains("odds 50 in 100; fee 100"));
   desk.set("preview.level", "20");
   assert!(desk.said("preview").contains("fee 200"));
   desk.set("methods.field.arrives", "true");
   desk.set("methods.field.after", "200");
   let own = calls(&desk);
   assert_eq!(own.entries("lists")[0].get("capacity"), Some(&Json::Integer(7)));
   let method = &own.entries("methods")[0];
   assert_eq!(method.text("list"), Some("book"));
   let arrives = method.get("arrives").expect("it arrives");
   assert_eq!(arrives.get("after"), Some(&Json::Integer(200)));
   desk.press("lists.remove");
   assert!(
      desk
         .told()
         .is_some_and(|told| told.contains("is used by call method 'ask'"))
   );
   desk.press("methods.remove");
   desk.press("lists.remove");
   assert!(calls(&desk).is_null());

   for _ in 0..MOST_STEPS {
      if structure(&desk) == before {
         return;
      }

      desk.page().undo();
   }

   panic!("the structure is not as before");
}

//! The statements that read a creature's record and the game's statistics, and the record layout of a game without
//! battle data.

mod common;

use std::collections::HashMap;

use common::{Place, has_engine};
use studio_core::compilers::script::{CompiledScripts, compile_file};
use studio_core::compilers::text_encoder::default_page;

/// A record layout with a party of three.
const LAYOUT: &str = r#"{"schema": "capsule.record-layout/1", "stats": ["hp", "speed"],
   "monster_layout": {"party_size": 3, "move_slots": 2, "roles": ["species_key", {"custom": "ribbons", "width": 27}]}}"#;

/// Compiles one statement with a manifest's further keys.
fn compile(place: &Place, keys: &str, statement: &str) -> CompiledScripts {
   let manifest = format!(r#"{{"schema": "capsule.scripts/1", "sources": ["a.cscript"]{keys}}}"#);
   place.write("scripts.json", &manifest);
   place.write(
      "a.cscript",
      &format!("var v : u8;\nvar w : u16;\nscript s {{ {statement} }}"),
   );
   let page = default_page().expect("the code page");
   compile_file(&place.file("scripts.json"), &HashMap::new(), page, None).expect("a result")
}

/// The errors of a compile, one under the other.
fn errors(compiled: &CompiledScripts) -> String {
   compiled
      .errors()
      .map(|error| error.message.clone())
      .collect::<Vec<_>>()
      .join("\n")
}

/// The bytes of a statement that compiles, as the engine's compiler makes them.
fn code_of(compiled: &CompiledScripts) -> String {
   assert_eq!(errors(compiled), "");
   let code = &compiled.bank.as_ref().expect("a bank").code;
   code.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn records_and_statistics_are_read() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   let stats = r#", "stats": {"held": {}, "seen": {"var": "w"}}"#;
   let cases = [
      ("role_get(1, seed) bits 16 8 -> var(v);", "7200000001010000100800"),
      ("role_get(1, level) -> var(v);", "2d0000000105000000"),
      ("party forget 2 1;", "5f0b0002000100"),
      ("boxes find move 33 -> var(v);", "6b030000002100"),
      ("boxes free -> var(v);", "6b01000000"),
      ("member 1 owner -> var(v);", "68050000000100"),
      ("stat get held -> var(v);", "7300000000"),
      ("stat get seen -> var(w);", "0a010003010000"),
   ];

   for (statement, code) in cases {
      assert_eq!(code_of(&compile(&place, stats, statement)), code, "{statement}");
   }

   let wrong = [
      (
         "role_get(0, level) bits 4 5 -> var(v);",
         "role_get: bits 4 5 do not fit the role (8 bits, at most 31 at once)",
      ),
      (
         "stat get none -> var(v);",
         "stat: 'none' is no statistic of the manifest's stats",
      ),
      (
         "stat get 5 -> var(v);",
         "stat get: expected a game statistic's name, found '5'",
      ),
      ("boxes find 33 -> var(v);", "expected 'move', found '33'"),
   ];

   for (statement, message) in wrong {
      assert_eq!(errors(&compile(&place, stats, statement)), message);
   }
}

#[test]
fn a_record_layout_gives_the_roles_of_a_game_without_a_battle() {
   if !has_engine() {
      return;
   }

   let place = Place::new();
   place.write("layout.json", LAYOUT);
   let named = r#", "record_layout": "layout.json""#;
   let statement = "role_get(2, ribbons) bits 19 1 -> var(v);";
   assert!(errors(&compile(&place, "", statement)).contains("'ribbons' is not a record role"));
   let compiled = compile(&place, named, statement);
   assert_eq!(code_of(&compiled), "7200000002800000130100");
   assert_eq!(compiled.field.expect("the placeholders").records.party_size, 3);

   let past_the_party = compile(&place, named, "role_get(3, ribbons) bits 0 1 -> var(v);");
   assert!(errors(&past_the_party).contains("party slot 3 does not exist (0-2)"));
   let unknown = compile(&place, named, "role_get(0, 0x9F) -> var(v);");
   assert!(errors(&unknown).contains("role 159 is not a record role of the layout"));

   let beside_a_battle = format!(r#"{named}, "battle": "battle.json""#);
   assert!(errors(&compile(&place, &beside_a_battle, statement)).contains("without battle data"));
   let not_a_name = compile(&place, r#", "record_layout": 3"#, statement);
   assert!(errors(&not_a_name).contains("must name the game's record layout file"));
   place.write("layout.json", r#"{"schema": "capsule.battle/1"}"#);
   assert!(errors(&compile(&place, named, statement)).contains("schema must be capsule.record-layout/1"));
}

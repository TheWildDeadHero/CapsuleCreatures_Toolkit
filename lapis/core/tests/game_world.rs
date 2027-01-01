//! Giving games their worlds.

mod common;

use common::Place;
use studio_core::studio::Game;
use studio_core::worlds::game_world::{self, AddAction};

/// The project manifest, in a game folder.
const PROJECT: &str = "reference/project.json";

#[test]
fn makes_a_starter_world_that_compiles() {
   let place = Place::new();
   place.write(
      PROJECT,
      r#"{"schema": "capsule.project/1", "name": "demo", "scripts": "data/scripts.json"}"#,
   );
   let game = Game::open(&place.file(PROJECT)).expect("a game");
   let project = game.project().expect("its manifest");
   let made = game_world::create(project, game.workspace(), true).expect("a world");

   assert_eq!(
      made.lines,
      [
         "new world data/world.json",
         "tileset basic: 3 simple-shape metatiles (ground, path, wall)",
         "map start: 16 x 16, start at 8,8 facing down",
         "maps: data/world.json",
      ]
   );
   assert!(!made.world.is_dirty());
   made.world.compiled_map("start").expect("a map that compiles");

   // The world is named before the game's other files.
   let manifest = place.read(PROJECT);
   let keys: Vec<&String> = manifest.as_object().expect("an object").keys().collect();
   assert_eq!(keys, ["schema", "name", "maps", "scripts"]);

   let again = game_world::create(project, game.workspace(), false).map(drop);
   assert_eq!(
      again.expect_err("one world is enough").message(),
      "the game has a world already (data/world.json)"
   );
}

#[test]
fn imports_a_world_from_elsewhere() {
   let elsewhere = common::small_world();
   let source = elsewhere.file("world.json");
   let place = Place::new();
   place.write(PROJECT, r#"{"schema": "capsule.project/1", "name": "demo"}"#);
   let game = Game::open(&place.file(PROJECT)).expect("a game");
   let project = game.project().expect("its manifest");

   let plan = game_world::plan(project, &source).expect("a plan");
   assert_eq!(
      (plan.action, plan.relative.as_str(), plan.creates),
      (AddAction::Import, "data/world.json", true)
   );

   let added = game_world::add(project, game.workspace(), &source, None, &[]).expect("a world");
   assert_eq!(
      added.lines.last().map(String::as_str),
      Some("maps: data/world.json")
   );
   assert!(place.read(PROJECT).text("maps") == Some("data/world.json"));

   let plan = game_world::plan(project, &place.file("data/world.json")).expect("a plan");
   assert_eq!(plan.action, AddAction::Linked);
}

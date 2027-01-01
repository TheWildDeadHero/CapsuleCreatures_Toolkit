//! Where plugins' data may attach.

/// A place plugins' data can have in a game.
#[derive(Debug, PartialEq, Eq)]
pub struct AttachPoint {
   /// Its name.
   pub name: &'static str,
   /// Where the blocks are, for people.
   pub place: &'static str,
   /// The list of the battle data its records are in.
   pub battle_list: Option<&'static str>,
}

const fn at(name: &'static str, place: &'static str) -> AttachPoint {
   AttachPoint {
      name,
      place,
      battle_list: None,
   }
}

const fn in_battle(name: &'static str, place: &'static str, list: &'static str) -> AttachPoint {
   AttachPoint {
      name,
      place,
      battle_list: Some(list),
   }
}

/// Every attach point.
pub static POINTS: [AttachPoint; 14] = [
   at("project", "reference/project.json: \"ext\""),
   at("world", "world.json: \"ext\""),
   at("map", "a map file: \"ext\""),
   at(
      CELL,
      "a map file: \"cell_ext\": {plugin: [{\"at\": [x, y], ...}]}",
   ),
   at("layer", "a map file: an entry of \"layers\": \"ext\""),
   at(
      "battle",
      "battle.json: \"ext\" (the battle data as a whole: game-wide settings)",
   ),
   in_battle(
      "species",
      "battle.json: an entry of \"species\": \"ext\"",
      "species",
   ),
   in_battle("move", "battle.json: an entry of \"moves\": \"ext\"", "moves"),
   in_battle("item", "battle.json: an entry of \"items\": \"ext\"", "items"),
   in_battle(
      "party",
      "battle.json: an entry of \"parties\" (an opponent's battle): \"ext\"",
      "parties",
   ),
   in_battle(
      "presenter",
      "battle.json: an entry of \"presenters\": \"ext\"",
      "presenters",
   ),
   at("asset", "assets.json: an entry of \"assets\": \"ext\""),
   at(
      "bestiary",
      "the bestiary (project.json \"bestiary\"): \"ext\" (the bestiary as a whole)",
   ),
   at("area", "the bestiary: an entry of \"areas\": \"ext\""),
];

/// The attach point of single cells of a map.
pub const CELL: &str = "cell";

/// What a field may refer to.
pub const REFERENCE_KINDS: [&str; 7] = ["species", "move", "item", "party", "presenter", "map", "asset"];

/// The attach point with a name.
pub fn point(name: &str) -> Option<&'static AttachPoint> {
   POINTS.iter().find(|point| point.name == name)
}

/// The names of the attach points, with commas between them.
pub fn point_names() -> String {
   let names: Vec<&str> = POINTS.iter().map(|point| point.name).collect();
   names.join(", ")
}

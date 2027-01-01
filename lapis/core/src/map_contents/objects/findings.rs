//! What is wrong with maps' objects, and what they see.

use std::collections::{HashMap, HashSet};

use super::objects;
use crate::error::Outcome;
use crate::json::{self, Json};
use crate::map_contents::events::{self, Kind, cell_of};
use crate::map_contents::shown_plainly;
use crate::python_text;
use crate::worlds::{AttributeField, Cell, Diagnostic, Severity, World, game_file, map_cells};

/// What the references of sprites start with.
const SPRITE_PREFIX: &str = "sprite:";

/// The cells a spotter looks at.
pub fn sight_cells(object: &Json) -> Vec<Cell> {
   let sight = object.get("spotter").and_then(|spotter| spotter.integer("sight"));
   let (Some(sight), Some(at)) = (sight, cell_of(object)) else {
      return Vec::new();
   };
   let (dx, dy) = match object.text("facing") {
      Some("up") => (0, -1),
      Some("left") => (-1, 0),
      Some("right") => (1, 0),
      _ => (0, 1),
   };
   (1..=sight as i32)
      .map(|far| Cell::new(at.x + dx * far, at.y + dy * far))
      .collect()
}

/// A reference as the asset manifests' compile reads it: its name in capitals, with single spaces.
fn canonical(reference: &str) -> String {
   let (area, name) = reference.split_once(':').unwrap_or((reference, ""));
   format!("{area}:{}", python_text::words(&name.to_uppercase()).join(" "))
}

/// The sprites the game's assets have; nothing when the world is no game's.
pub fn game_sprites(world: &World) -> Option<HashSet<String>> {
   let (game, folder) = game_file::game_of(world.file().path())?;
   let named = game.text("assets").filter(|path| !path.is_empty())?;
   let assets = json::load(&folder.join(named)).ok()?;
   let keys = assets
      .entries("assets")
      .iter()
      .filter_map(|asset| asset.text("key"));
   Some(
      keys
         .filter(|key| key.to_lowercase().starts_with(SPRITE_PREFIX))
         .map(canonical)
         .collect(),
   )
}

/// Whether a refusal of the compile is about objects; the events tell of the others.
fn is_about_objects(message: &str) -> bool {
   const WORDS: [&str; 5] = ["objects;", "object pages", "move routes", "self switches", "OBJ_"];
   let mut after = message
      .match_indices("object ")
      .map(|(at, word)| &message[at + word.len()..]);
   WORDS.iter().any(|word| message.contains(word))
      || after.any(|after| after.starts_with(|c: char| c == '\'' || c.is_numeric()))
}

/// What is wrong with a map's objects, or with all maps': what the compiler refuses, and objects that are invisible or
/// stand where they should not.
pub fn diagnostics(world: &World, map: Option<&str>) -> Outcome<Vec<Diagnostic>> {
   let mut found = Vec::new();

   if let Err(refused) = events::check(world)
      && is_about_objects(refused.message())
   {
      found.push(Diagnostic {
         map: map.map(str::to_string),
         ..Diagnostic::new(Severity::Error, refused.message())
      });
   }

   let sprites = game_sprites(world);
   let maps = map.map_or_else(|| world.map_names(), |map| vec![map.to_string()]);

   for name in &maps {
      let document = world.map(name)?;
      check_map(&document.data(), name, sprites.as_ref(), &mut found);
   }

   Ok(found)
}

fn check_map(map: &Json, name: &str, sprites: Option<&HashSet<String>>, found: &mut Vec<Diagnostic>) {
   let warps: HashSet<Cell> = events::events(map, Kind::Warp)
      .iter()
      .filter_map(cell_of)
      .collect();
   let is_stacked = map.get("stacked_objects").and_then(Json::as_bool) == Some(true);
   let mut seen: HashMap<Cell, String> = HashMap::new();

   for (index, object) in objects(map).iter().enumerate() {
      let Some(at) = cell_of(object) else {
         continue;
      };
      let own = shown_plainly(object.get("name"));
      let label = format!("map {name}: object {index} ({own})");
      let mut tell = |severity: Severity, text: String| {
         found.push(Diagnostic::on_map(
            severity,
            format!("{label}{text}"),
            name,
            Some(at),
         ));
      };

      if let Some(first) = seen.get(&at).filter(|_| is_stacked) {
         let text = format!(
            " shares its cell with {first} (stacked objects: the game's flags keep one there at a time)"
         );
         tell(Severity::Info, text);
      }

      seen.entry(at).or_insert(own);
      let attributes = map_cells::get_attribute(map, at);

      if attributes.is_some_and(|cell| AttributeField::Collision.get(cell) != 0) {
         tell(Severity::Warning, " stands on a cell with collision".to_string());
      }

      // One the player walks through is not solid while it is invisible, and hides no warp.
      let options = object.get("options");
      let is_through = options.and_then(|options| options.get("through")?.as_bool()) == Some(true);

      if let (Some(sprites), Some(sprite)) = (sprites, object.text("sprite"))
         && !sprites.contains(&canonical(sprite))
      {
         let solid = match is_through {
            true => "the walker passes through it",
            false => "but still solid",
         };
         let text = format!(": the game's assets have no {sprite}; it would be invisible ({solid})");
         tell(Severity::Warning, text);
      }

      if warps.contains(&at) && !is_through {
         let text = " stands on a warp, which the walker cannot reach while it is there";
         tell(Severity::Info, text.to_string());
      }
   }
}

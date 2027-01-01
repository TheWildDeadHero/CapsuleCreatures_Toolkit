//! What field actions can name of the game around the battle: targets of the world, scripts, and the words of a
//! requirement.

use super::{MENU_TARGET, target_of};
use crate::battle::game_files::existing_file;
use crate::battle::project::BattleProject;
use crate::battle::script_names::GameScriptNames;
use crate::compilers::battle::field::{
   FIELD_ACTIONS_KEY, GAME_REFERENCE_KINDS, PASSIVE_INPUT, move_word, passive_word,
};
use crate::compilers::script::world_data::WorldData;
use crate::json::Json;

/// The project's key of the world.
const WORLD_KEY: &str = "maps";

impl BattleProject {
   /// What a target of a kind can name: what the game's world has, and what the actions name already.
   pub fn target_choices(&self, kind: &str) -> Vec<String> {
      if kind == MENU_TARGET {
         return Vec::new();
      }

      let world = existing_file(self.battle().path(), WORLD_KEY);
      let world = world
         .and_then(|path| WorldData::load(&path).ok())
         .unwrap_or_default();
      let mut names = match kind {
         "behavior" => world.behaviors,
         "object" => world.object_kinds,
         "tag" => world.map_tags,
         _ => Vec::new(),
      };

      for action in self.list(FIELD_ACTIONS_KEY).iter() {
         let (own, name) = target_of(action);

         if own == kind && action.text("name").is_some() && !names.contains(&name) {
            names.push(name);
         }
      }

      names
   }

   /// The words a requirement can read: what a member is and knows, and the game's flags and variables.
   pub fn requirement_words(&self, names: &GameScriptNames) -> Vec<String> {
      let mut words: Vec<String> = Vec::new();

      if let Ok(battle) = self.compile(None) {
         let is_state = |word: &str| {
            let kind = word.split_once('.').map(|(kind, _)| kind);
            kind.is_some_and(|kind| GAME_REFERENCE_KINDS.contains(&kind))
         };
         let inputs = battle.transform.scope.ranges.keys();
         words = inputs.filter(|word| !is_state(word)).cloned().collect();
         words.sort();
         let moves = battle
            .names
            .entries("moves")
            .iter()
            .filter_map(Json::as_text)
            .map(move_word);
         let mut moves: Vec<String> = moves.filter(|word| !words.contains(word)).collect();
         moves.sort();
         words.extend(moves);
         let mut passives: Vec<String> = battle
            .names
            .entries("passives")
            .iter()
            .filter_map(Json::as_text)
            .map(passive_word)
            .collect();
         passives.sort();
         words.extend(passives);

         if !words.iter().any(|word| word == PASSIVE_INPUT) {
            words.push(PASSIVE_INPUT.to_string());
         }
      }

      let [flag, variable] = GAME_REFERENCE_KINDS;
      words.extend(names.flags.iter().map(|name| format!("{flag}.{name}")));
      words.extend(names.variables.iter().map(|name| format!("{variable}.{name}")));
      words
   }
}

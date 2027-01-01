//! The declarations the battle and the world add to the scripts, written as sources: the variables timed effects and
//! step effects count in, the questions of field actions, the flags of flight points and more.

use super::battle_data::{BattleData, FieldEffect, StepEffect};
use super::language::DEFAULT_LIFETIME;
use super::world_data::WorldData;

/// The variable the party slot of a field action's member is in.
pub const ACTION_MEMBER: &str = "field_action_member";

/// The variable of the answer to a field action's question.
pub const ACTION_ANSWER: &str = "field_action_answer";

/// The variable of the member a step effect's script is about.
pub const STEP_MEMBER: &str = "step_effect_member";

/// The variable of what a step effect did to it.
pub const STEP_OUTCOME: &str = "step_effect_outcome";

/// The variable of the party slot an egg hatched in.
pub const EGG_MEMBER: &str = "egg_member";

/// The variable of the call method an event is about.
pub const CALL_METHOD: &str = "call_method";

/// The variable of the contact an event is about.
pub const CALL_CONTACT: &str = "call_contact";

/// The variable that keeps a darkness a script set across a save: the level and one, 0 for the map's own.
pub const DARKNESS: &str = "map_darkness";

/// The variables of the escape point, in the engine's order: the map's key in halves, the cell and the facing.
pub const ESCAPE: [&str; 5] = [
   "escape_map_hi",
   "escape_map_lo",
   "escape_x",
   "escape_y",
   "escape_facing",
];

/// Most darkness levels of a world.
pub const MAX_DARKNESS: i64 = 15;

/// The variable that counts what is left of a timed effect.
pub fn effect_variable(name: &str) -> String {
   format!("field_effect_{name}")
}

/// The script that runs when a timed effect ends.
pub fn effect_end_script(name: &str) -> String {
   format!("field_effect_end_{name}")
}

/// The variable that counts the steps to a step effect's next run.
pub fn step_variable(name: &str) -> String {
   format!("step_effect_{name}")
}

/// The script that asks before a field action.
pub fn question_script(name: &str) -> String {
   format!("field_action_ask_{name}")
}

/// The flag of a visited flight point.
pub fn flight_flag(name: &str) -> String {
   format!("flight_{name}")
}

/// A text as a source writes it in quotes.
fn quoted(text: &str) -> String {
   text
      .replace('\\', "\\\\")
      .replace('"', "\\\"")
      .replace('\n', "\\n")
}

/// The declarations of the timed effects.
pub fn effect_source(effects: &[FieldEffect]) -> String {
   let mut source = String::new();

   for effect in effects {
      let variable = effect_variable(&effect.name);
      source += &format!("var {variable} : u16 {DEFAULT_LIFETIME};\n");

      if let Some(expiry) = &effect.expiry {
         let script = effect_end_script(&effect.name);
         source += &format!(
            "script {script} {{ msgbox \"{}\"; close_msg; }}\n",
            quoted(expiry)
         );
      }
   }

   source
}

/// The declarations of the field actions, the flight points, the escape point and the darkness.
pub fn action_source(battle: &BattleData, world: Option<&WorldData>, is_dark: bool) -> String {
   let mut source = String::new();
   let actions = &battle.field_actions;

   if !actions.is_empty() {
      source += &format!("var {ACTION_MEMBER} : u8 map;\n");
   }

   if actions.iter().any(|action| action.asks) {
      source += &format!("var {ACTION_ANSWER} : u8 map 0..1;\n");
   }

   for action in actions.iter().filter(|action| action.asks) {
      source += &format!(
         "script {} {{ msg \"{}\"; yesno -> var({ACTION_ANSWER}); close_msg; if var({ACTION_ANSWER}) == 1 {{ call \
          {}; }} }}\n",
         question_script(&action.name),
         quoted(&action.question()),
         action.script
      );
   }

   if let Some(world) = world {
      for point in &world.flight_points {
         source += &format!("flag {} : {DEFAULT_LIFETIME};\n", flight_flag(&point.name));
      }

      if world.has_escape {
         for name in ESCAPE {
            source += &format!("var {name} : u16 {DEFAULT_LIFETIME};\n");
         }
      }
   }

   if is_dark {
      source += &format!("var {DARKNESS} : u8 map 0..{};\n", MAX_DARKNESS + 1);
   }

   source
}

/// The declarations of the step effects.
pub fn step_source(effects: &[StepEffect]) -> String {
   let mut source = String::new();

   for effect in effects {
      let variable = step_variable(&effect.name);
      source += &format!(
         "var {variable} : u16 {DEFAULT_LIFETIME} 0..{};\n",
         effect.every - 1
      );
   }

   if effects.iter().any(|effect| effect.script.is_some()) {
      let last = super::battle_data::LAST_OUTCOME;
      source += &format!("var {STEP_MEMBER} : u8 map;\nvar {STEP_OUTCOME} : u8 map 0..{last};\n");
   }

   source
}

/// The declaration of the eggs.
pub fn egg_source() -> String {
   format!("var {EGG_MEMBER} : u8 map;\n")
}

/// The declarations of the contacts.
pub fn call_source() -> String {
   format!("var {CALL_METHOD} : u8 map;\nvar {CALL_CONTACT} : u8 map;\n")
}

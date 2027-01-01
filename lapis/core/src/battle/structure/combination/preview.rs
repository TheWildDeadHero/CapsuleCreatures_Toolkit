//! What a combination would give for some inputs.

use crate::battle::Kind;
use crate::battle::project::BattleProject;
use crate::compilers::battle::combine::{ANY_MATCHER, CombineInput, CombinePreview, InputValues};
use crate::compilers::battle::growth::as_whole;
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// What the names of the game's flags and variables start with in expressions.
const GAME_PREFIXES: [&str; 2] = ["flag.", "var."];

/// What a preview reads besides the inputs.
#[derive(Clone, Debug)]
pub struct PreviewState {
   /// The values of the context.
   pub context: Json,
   /// The flags and variables of the game.
   pub game: InputValues,
}

/// What a preview reads besides the inputs, from `NAME=VALUE` pairs between commas.
pub fn parse_state(text: &str) -> Outcome<PreviewState> {
   let mut state = PreviewState {
      context: Json::object([]),
      game: InputValues::new(),
   };

   for pair in text.split(',').map(str::trim).filter(|pair| !pair.is_empty()) {
      let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
      let (name, value) = (name.trim(), value.trim());

      if name.is_empty() || value.is_empty() {
         refuse!("{}: NAME=VALUE", repr_text(pair));
      }

      let number = as_whole(&value.into()).ok();

      if GAME_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
         let Some(number) = number else {
            refuse!("{name}: a number");
         };
         state.game.insert(name.to_string(), number);
      } else {
         state
            .context
            .set(name, number.map_or_else(|| value.into(), Json::from));
      }
   }

   Ok(state)
}

impl BattleProject {
   /// The items a slot takes, by name; none for a slot that takes a creature.
   pub fn combine_item_choices(&self, slot: &Json) -> Vec<String> {
      let items = super::texts::slot_items(slot);

      if items == [ANY_MATCHER] {
         self.names(Kind::Items)
      } else {
         items
      }
   }

   /// What a combination would give, without its random parts.
   pub fn preview_combination(
      &self,
      name: &str,
      inputs: &[CombineInput],
      state: &PreviewState,
   ) -> Outcome<CombinePreview> {
      let battle = self.compiled_for_preview()?;
      battle.combine_preview(name, inputs, &state.context, &state.game)
   }
}

//! What new battle data and new entries hold.

use super::kinds::Kind;
use crate::json::{self, Json};

/// The key of the editors' own data in a manifest.
const EDITOR_KEY: &str = "editor";

/// The Blank template's id.
const TEMPLATE_ID: &str = "blank";

/// The Blank template's version.
const TEMPLATE_VERSION: i64 = 1;

/// Uses a move has when a battle's resource asks for a number.
pub const NEW_RESOURCE_BASE: i64 = 10;

/// Every stat of a new species.
pub const NEW_BASE_STAT: i64 = 50;

/// Power of a new move.
pub const NEW_POWER: i64 = 50;

/// A manifest of the Blank template, with a note of where it is from.
fn blank(text: &str) -> Json {
   let mut data = json::parse(text).expect("the template is JSON");
   let template = Json::object([("id", TEMPLATE_ID.into()), ("version", TEMPLATE_VERSION.into())]);
   data.set(EDITOR_KEY, Json::object([("template", template)]));
   data
}

/// A new battle manifest.
pub fn new_battle() -> Json {
   blank(include_str!("blank/battle.json"))
}

/// A new structure manifest.
pub fn new_structure() -> Json {
   blank(include_str!("blank/structure.json"))
}

/// A new ruleset.
pub fn new_ruleset() -> Json {
   blank(include_str!("blank/ruleset.json"))
}

/// What a new entry holds besides its name and what it takes over from the battle.
pub fn new_entry(kind: Kind) -> Json {
   let text = match kind {
      Kind::Types => r#"{"color": 0}"#,
      Kind::Moves => r#"{"type": null, "category": null, "power": 50}"#,
      Kind::Species => {
         r#"{"types": [null], "base": null, "passives": [], "growth": null, "exp_yield": 50, "learnset": []}"#
      }
      Kind::Parties => r#"{"presenters": [], "reward": 0, "members": []}"#,
      Kind::Presenters => r#"{"intro": "{party} challenges you!"}"#,
      Kind::Statuses => {
         r#"{"texts": {"inflicted": "{user} was afflicted!", "cured": "{user} recovered.",
                       "already": "{user} is already afflicted!"}}"#
      }
      Kind::Weathers => {
         r#"{"turns": 5, "texts": {"started": "The weather changed!", "continues": "The weather continues.",
                                   "ended": "The weather cleared."}}"#
      }
      Kind::Formats => r#"{"sides": [[0], [1]], "range": "all", "layout": [[64, 92], [176, 52]]}"#,
      Kind::Categories | Kind::Passives | Kind::Items | Kind::Traits => "{}",
   };
   json::parse(text).expect("the entry is JSON")
}

//! A game's battle data to edit: the content, its structure, its ruleset and its effect logic, with renames that
//! follow every use.

pub mod ai_profiles;
pub mod bench;
mod bestiary_names;
pub mod blank;
mod categories;
pub mod chart;
mod compiling;
pub mod damage;
pub mod data_templates;
pub mod effect_catalog;
pub mod effect_checks;
pub mod effect_edits;
pub mod effect_handlers;
pub mod effect_lists;
pub mod effect_names;
pub mod effect_owners;
pub mod effect_palette;
pub mod effect_sources;
mod entries;
pub mod expressions;
pub mod formulas;
pub mod game_files;
pub mod holders;
pub mod item_effects;
pub mod items;
mod kinds;
pub mod members;
pub mod messages;
mod migration;
pub mod pipelines;
pub mod points;
pub mod presenters;
mod project;
mod rename_places;
mod renames;
pub mod rules;
mod ruleset_ties;
pub mod scenario_names;
pub mod script_names;
pub mod shops;
pub mod species_growth;
pub mod structure;
pub mod terms;
pub mod test_saves;
pub mod unowned_items;

pub use compiling::errors_for_targets;
pub use entries::with_trait_percents;
pub use kinds::Kind;
pub use project::{
   BattleProject, EFFECT_SUFFIX, EFFECTS_KEY, RULESET_FILE, STRUCTURE_FILE, split, split_needed,
};
pub use renames::{COMBINE_MOVES_KEY, REFERENCES_SHOWN, RenameChange, RenameFollower};

//! The Battle page's panels for the structure: what a creature, a battle and the game's rules are made of.
//!
//! The editor's order: record, stats, resources, passive slots, species fields, pockets, recruiting, battle context,
//! unowned creatures, storage, stages, categories, tiers and chart, flags and tags, conditions, delayed hits,
//! formats, turn, progression, transformation, field effects, encounter rules, field actions, step effects,
//! combination, nursery, calls, terms, code page.

mod battle_context;
mod calls;
mod categories;
mod combination;
mod conditions;
mod delayed_hits;
mod encounter_rules;
mod field_actions;
mod field_effects;
mod flags;
mod formats;
mod named_list;
mod named_table;
mod nursery;
mod passive_slots;
mod pockets;
mod progression;
mod record;
mod record_boxes;
mod recruit;
mod resources;
mod species_fields;
mod stages;
mod stats;
mod step_effects;
mod storage;
mod terms;
mod text;
mod tiers;
mod training;
mod turn;
mod unowned_roll;

use std::rc::Rc;

use super::{BattleSession, Panel};

/// The panels, in the navigator's order. A new one is one line here.
pub fn panels(session: &Rc<BattleSession>) -> Vec<Box<dyn Panel>> {
   vec![
      Box::new(record::RecordPanel::new(session)),
      Box::new(stats::StatsPanel::new(session)),
      Box::new(resources::ResourcesPanel::new(session)),
      Box::new(passive_slots::PassiveSlotsPanel::new(session)),
      Box::new(species_fields::SpeciesFieldsPanel::new(session)),
      Box::new(pockets::PocketsPanel::new(session)),
      Box::new(recruit::RecruitPanel::new(session)),
      Box::new(battle_context::BattleContextPanel::new(session)),
      Box::new(unowned_roll::UnownedRollPanel::new(session)),
      Box::new(storage::StoragePanel::new(session)),
      Box::new(stages::StagesPanel::new(session)),
      Box::new(categories::CategoriesPanel::new(session)),
      Box::new(tiers::TiersPanel::new(session)),
      Box::new(flags::FlagsPanel::new(session)),
      Box::new(conditions::ConditionsPanel::new(session)),
      Box::new(delayed_hits::DelayedHitsPanel::new(session)),
      Box::new(formats::FormatsPanel::new(session)),
      Box::new(turn::TurnPanel::new(session)),
      Box::new(progression::ProgressionPanel::new(session)),
      Box::new(training::TrainingPanel::new(session)),
      Box::new(field_effects::FieldEffectsPanel::new(session)),
      Box::new(encounter_rules::EncounterRulesPanel::new(session)),
      Box::new(field_actions::FieldActionsPanel::new(session)),
      Box::new(step_effects::StepEffectsPanel::new(session)),
      Box::new(combination::CombinationPanel::new(session)),
      Box::new(nursery::NurseryPanel::new(session)),
      Box::new(calls::CallsPanel::new(session)),
      Box::new(terms::TermsPanel::new(session)),
      Box::new(text::TextPanel::new(session)),
   ]
}

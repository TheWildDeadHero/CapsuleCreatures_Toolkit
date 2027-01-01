//! The Battle page's panels for the logic: effects, formulas and rules, pipelines and points, AI profiles, the bench.

mod ai;
mod bench;
mod bench_form;
mod bench_job;
mod blocks;
mod calculator;
mod effect_text;
mod effects;
pub(super) mod expression_code;
mod formulas;
mod owner_tree;
mod pickers;
mod pipelines;
mod points_view;

use std::rc::Rc;

use super::{BattleSession, Panel};

/// The panels, in the navigator's order. A new one is one line here.
pub fn panels(session: &Rc<BattleSession>) -> Vec<Box<dyn Panel>> {
   vec![
      Box::new(effects::EffectsPanel::new(session)),
      Box::new(formulas::RulesPanel::new(session)),
      Box::new(pipelines::PipelinesPointsPanel::new(session)),
      Box::new(ai::AiPanel::new(session)),
      Box::new(bench::BenchPanel::new(session)),
   ]
}

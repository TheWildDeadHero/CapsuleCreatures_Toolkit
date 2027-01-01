//! How creatures come to be, grow, breed and travel.

use super::content::Content;
use super::frame::{Conditions, Frame, pipeline_names};
use super::logic::texts_in;
use super::manifests::Manifests;
use crate::compilers::battle::call::{call_texts, compile_calls};
use crate::compilers::battle::combine::{
   Combinations, CombineSource, WordSource, compile_combine, expression_texts,
};
use crate::compilers::battle::common::number;
use crate::compilers::battle::content::species_numbers;
use crate::compilers::battle::field::{Field, compile_field_actions, compile_hook_lead, compile_lead};
use crate::compilers::battle::growth::{Growth, GrowthSource, MAX_RULES, compile_growth_rules};
use crate::compilers::battle::nursery::{
   NurseryScope, check_egg_transfer, compile_eggs, nursery_texts, transfer_flags,
};
use crate::compilers::battle::progression::{
   Generation, GenerationScope, compile_exp_policy, compile_generation, compile_learn,
};
use crate::compilers::battle::recruit::{RecruitScope, compile_recruit};
use crate::compilers::battle::storage::compile_storage;
use crate::error::Outcome;
use crate::json::Json;
use crate::refuse;

/// How creatures come to be, grow, breed and travel.
pub(super) struct Life {
   pub(super) generation: Generation,
   pub(super) recruit: Json,
   pub(super) storage: Json,
   pub(super) growth: Growth,
   pub(super) field: Field,
   pub(super) combine: Combinations,
   pub(super) calls: Json,
}

impl Life {
   pub(super) fn compile(
      from: &Manifests,
      frame: &mut Frame,
      conditions: &Conditions<'_>,
      content: &Content,
      names: &Json,
      species_fields: &[Json],
   ) -> Outcome<Self> {
      let (at, structure_at) = (from.at.as_str(), from.structure_at.as_str());
      let item_names = texts_in(names, "items");
      let learn = compile_learn(from.section("learn"), structure_at)?;
      let exp = compile_exp_policy(from.section("exp_policy"), &frame.layout, structure_at)?;
      let filled = frame
         .resources
         .iter()
         .filter_map(|resource| resource.text("persist_name"));
      let scope = GenerationScope {
         layout: &frame.layout,
         ruleset: &frame.ruleset,
         rules: &frame.rules,
         traits: content.traits.len() as i64,
         filled: filled.collect(),
         species_fields,
      };
      let generation = compile_generation(from.section("generation"), &scope, structure_at)?;
      frame
         .rules
         .set("progress", Json::object([("learn", learn), ("exp", exp)]));
      let frame = &*frame;
      let scope = RecruitScope {
         statuses: from.list("statuses"),
         species_fields,
         layout: &frame.layout,
         item_count: item_names.len() as i64 + 1,
         messages: &frame.messages,
         pipelines: &pipeline_names(&from.ruleset),
      };
      let recruit = compile_recruit(from.section("recruit"), &scope, structure_at)?;
      let storage = from.section("storage");
      let storage = compile_storage(
         storage,
         frame.layout.box_bytes,
         &frame.limits,
         structure_at,
         &frame.texts,
      )?;
      let source = GrowthSource {
         battle: &from.merged,
         layout: &frame.layout,
         stats: &frame.stats,
         species: &content.species,
         species_fields,
         lookups: &frame.lookups,
         items: &item_names,
         ruleset: &frame.ruleset,
         ruleset_name: &from.ruleset_name,
         rules: &frame.rules,
         passive_slots: &frame.passive_slots,
         types_per_species: number(&frame.chart, "types_per_species"),
         generation: &generation,
      };
      let mut growth = compile_growth_rules(&source, structure_at, at)?;
      let field = field(from, conditions, names, &mut growth)?;
      let numbers = species_numbers(&content.species);
      let (types, moves, passives) = (
         texts_in(names, "types"),
         texts_in(names, "moves"),
         texts_in(names, "passives"),
      );
      let source = CombineSource {
         battle: &from.merged,
         layout: &frame.layout,
         words: WordSource {
            species: &content.species,
            species_fields,
            types: &types,
            moves: &moves,
            passives: &passives,
            references: &field.actions.references,
            item_count: item_names.len() as i64,
            level_max: frame.level_max(),
         },
         species_numbers: &numbers,
         items: &item_names,
         stats: &frame.stats,
         most_inputs: frame.limits.combine_inputs,
         messages: &frame.messages,
         texts: &frame.texts,
      };
      let mut combine = compile_combine(&source, &mut growth, structure_at, at)?;
      combine.eggs = compile_eggs(&source, &field.steps, &combine, structure_at)?;
      check_egg_transfer(&frame.layout, &combine.eggs, structure_at)?;
      combine.transfer_flags = transfer_flags(&from.merged, structure_at)?;
      let nurseries = NurseryScope {
         source: &source,
         growth: &growth,
         steps: &field.steps,
         most_slots: frame.limits.nursery_slots,
         most_nurseries: frame.limits.nurseries,
      };
      nurseries.compile(&mut combine, structure_at)?;
      let limits = &frame.limits;
      let calls = compile_calls(&source, &growth, &field.steps, &mut combine, limits, structure_at)?;

      if growth.rules.len() > MAX_RULES {
         refuse!("{at}: more than {MAX_RULES} growth rules (with the lead rule)");
      }

      Ok(Self {
         generation,
         recruit,
         storage,
         growth,
         field,
         combine,
         calls,
      })
   }
}

/// What battle data does on the field.
pub(super) fn field(
   from: &Manifests,
   conditions: &Conditions<'_>,
   names: &Json,
   growth: &mut Growth,
) -> Outcome<Field> {
   let at = from.structure_at.as_str();
   let lead = from.section("lead");
   let mut texts = expression_texts(from.section("combine_methods"));
   texts.extend(nursery_texts(&from.merged));
   texts.extend(call_texts(&from.merged));
   let (moves, passives) = (texts_in(names, "moves"), texts_in(names, "passives"));
   let lead_rule = compile_lead(lead, growth, at)?;
   let hook_lead_rule = compile_hook_lead(lead, growth, at)?;
   let actions = from.section("field_actions");
   Ok(Field {
      lead_rule,
      hook_lead_rule,
      effects: conditions.field_effects.clone(),
      steps: conditions.step_effects.clone(),
      actions: compile_field_actions(actions, growth, &moves, &passives, &texts, at)?,
   })
}

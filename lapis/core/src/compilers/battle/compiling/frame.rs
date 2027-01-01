//! What the structure's first sections give everything else, and the conditions of battles.

use std::path::PathBuf;

use super::manifests::{Manifests, script_placeholders};
use crate::compilers::battle::CompileOptions;
use crate::compilers::battle::ai::compile_ai_profiles;
use crate::compilers::battle::chart::{compile_chart, compile_types};
use crate::compilers::battle::combine::{MethodRecord, method_records};
use crate::compilers::battle::common::{Lookups, Names, Texts, joined, name_of, number, part};
use crate::compilers::battle::conditions::{
   compile_field_conditions, compile_move_flags, compile_side_conditions, compile_statuses,
   compile_volatiles, compile_weathers,
};
use crate::compilers::battle::content::compile_passive_slots;
use crate::compilers::battle::delayed::compile_delayed_hits;
use crate::compilers::battle::field::{compile_field_effects, compile_step_effects};
use crate::compilers::battle::layout::{Layout, LayoutLimits, compile_layout, require_counts};
use crate::compilers::battle::limits::{PlatformLimits, platform_limits};
use crate::compilers::battle::logic::distinct_list;
use crate::compilers::battle::progression::growth_names;
use crate::compilers::battle::resources::{Formulas, compile_resources};
use crate::compilers::battle::rules::compile_rules;
use crate::compilers::battle::stats::{compile_categories, compile_stages, compile_stats};
use crate::compilers::battle::texts::{MessageNames, compile_terms, declared_messages};
use crate::compilers::battle::transfer::{compile_transfer, stat_transfers};
use crate::compilers::battle::turn::compile_turn;
use crate::compilers::ruleset::{self, Ruleset};
use crate::error::Outcome;
use crate::json::{Json, repr};
use crate::refuse;

/// The most tags of a structure.
pub const MAX_TAGS: usize = 16;

/// The key of the tag that switches the weather off.
pub(super) const SUPPRESS_KEY: &str = "weather_suppress_tag";

/// What the structure's first sections give everything else.
pub(super) struct Frame {
   pub(super) limits: PlatformLimits,
   pub(super) ruleset: Ruleset,
   pub(super) lookups: Lookups,
   pub(super) messages: MessageNames,
   pub(super) texts: Texts,
   pub(super) stats: Vec<Json>,
   pub(super) passive_slots: Vec<Json>,
   pub(super) layout: Layout,
   pub(super) stages: Vec<Json>,
   pub(super) categories: Vec<Json>,
   pub(super) growth_names: Vec<String>,
   pub(super) rules: Json,
   pub(super) resources: Vec<Json>,
   pub(super) types: Vec<Json>,
   pub(super) chart: Json,
   pub(super) move_flags: Vec<String>,
}

impl Frame {
   pub(super) fn compile(
      from: &Manifests,
      options: &CompileOptions<'_>,
      files: &mut Vec<PathBuf>,
   ) -> Outcome<Self> {
      let (at, structure_at) = (&from.at, from.structure_at.as_str());
      let ruleset_name = &from.ruleset_name;
      let ruleset = ruleset::load(&from.ruleset, ruleset_name)?;
      let limits = platform_limits(options.platform)?;
      from.check_lists()?;
      let mut lookups = from.lookups()?;
      let nothing = Json::object([]);
      let terms = from.section("terms").unwrap_or(&nothing);
      let terms = compile_terms(terms, &format!("{structure_at}: terms"))?;
      let messages = declared_messages(from.section("messages").unwrap_or(&nothing));
      let texts = Texts {
         page: options.page.clone(),
         terms: Some(terms),
         field: script_placeholders(options.scripts, &options.page, at, files)?,
      };
      let stats = from.section("stats");
      let mut stats = compile_stats(stats, &ruleset, ruleset_name, limits.stats, structure_at, &texts)?;
      let slots = from.section("passive_slots");
      let passive_slots = compile_passive_slots(slots, limits.passive_slots, structure_at)?;
      let layout_at = format!("{structure_at}: monster_layout");
      let layout = from.section("monster_layout");
      require_counts(layout, &layout_at)?;
      let layout_limits = LayoutLimits {
         record_bytes: limits.record_bytes,
         party_size: limits.party_size,
         stat_count: stats.len() as i64,
         status_count: from.list("statuses").len() as i64,
         is_battle: true,
      };
      let layout = compile_layout(layout, &layout_at, &layout_limits)?;
      compile_transfer(&layout, &stat_transfers(&stats), structure_at)?;
      let stages = compile_stages(
         from.section("stages"),
         &mut stats,
         &ruleset,
         ruleset_name,
         limits.stats,
         structure_at,
         &texts,
      )?;
      lookups.stages = Names::new("stage", &stages, &format!("{structure_at}: stages"), 0)?;
      let category_entries = from.list("categories");
      let categories = compile_categories(category_entries, &stats, structure_at)?;
      let growth_names = growth_names(from.section("growth"), structure_at)?;
      let rules = from.section("rules");
      let mut rules = compile_rules(rules, category_entries, &categories, &lookups, structure_at)?;
      let turn = compile_turn(from.section("turn"), structure_at)?;
      let formulas = Formulas {
         ruleset: &ruleset,
         name: ruleset_name,
      };
      let resources = compile_resources(
         from.section("resources"),
         &stats,
         &layout,
         formulas,
         &turn,
         &limits,
         structure_at,
         &texts,
      )?;
      rules.set("turn", turn);
      let types = compile_types(from.list("types"), at, &texts)?;
      let chart = compile_chart(
         from.section("chart"),
         &lookups,
         types.len(),
         structure_at,
         &messages,
      )?;
      let move_flags = compile_move_flags(&from.merged, structure_at)?;
      Ok(Self {
         limits,
         ruleset,
         lookups,
         messages,
         texts,
         stats,
         passive_slots,
         layout,
         stages,
         categories,
         growth_names,
         rules,
         resources,
         types,
         chart,
         move_flags,
      })
   }

   /// The ruleset's formulas, with the name of its file.
   pub(super) fn formulas<'a>(&'a self, from: &'a Manifests) -> Formulas<'a> {
      Formulas {
         ruleset: &self.ruleset,
         name: &from.ruleset_name,
      }
   }

   pub(super) fn level_max(&self) -> i64 {
      number(&self.rules, "level_max")
   }
}

/// What lasts in a battle, and what comes back to it.
pub(super) struct Conditions<'a> {
   pub(super) statuses: Vec<Json>,
   pub(super) weathers: Vec<Json>,
   pub(super) volatiles: Vec<Json>,
   pub(super) side_conditions: Vec<Json>,
   pub(super) field_conditions: Vec<Json>,
   pub(super) tags: Vec<String>,
   pub(super) suppress_tags: i64,
   pub(super) delayed_hits: Vec<Json>,
   pub(super) field_effects: Vec<Json>,
   pub(super) step_effects: Vec<Json>,
   pub(super) methods: Vec<MethodRecord<'a>>,
   pub(super) ai: Json,
}

impl<'a> Conditions<'a> {
   pub(super) fn compile(from: &'a Manifests, frame: &Frame) -> Outcome<Self> {
      let at = from.structure_at.as_str();
      let Frame {
         lookups,
         texts,
         messages,
         move_flags,
         ..
      } = frame;
      let statuses = compile_statuses(from.list("statuses"), lookups, at, texts, move_flags)?;
      let weathers = compile_weathers(from.list("weathers"), lookups, at, texts)?;
      let volatiles = compile_volatiles(from.section("volatiles"), at, texts, move_flags, messages)?;
      let side_conditions = compile_side_conditions(from.section("side_conditions"), at, texts, messages)?;
      let field_conditions = compile_field_conditions(from.section("field_conditions"), at, texts, messages)?;
      let tags = distinct_list(&from.merged, "tags", MAX_TAGS, at)?;
      let suppress_tags = match from.merged.given(SUPPRESS_KEY) {
         None => 0,
         Some(tag) => match tags.iter().position(|own| Some(own.as_str()) == tag.as_text()) {
            Some(bit) => 1 << bit,
            None => refuse!(
               "{at}: {SUPPRESS_KEY}: one of the structure's tags ({}), got {}",
               joined(&tags, "none"),
               repr(tag)
            ),
         },
      };
      let item_names: Vec<&str> = from.list("items").iter().map(name_of).collect();
      Ok(Self {
         statuses,
         weathers,
         volatiles,
         side_conditions,
         field_conditions,
         tags,
         suppress_tags,
         delayed_hits: compile_delayed_hits(from.section("delayed_hits"), at, messages)?,
         field_effects: compile_field_effects(from.section("field_effects"), at)?,
         step_effects: compile_step_effects(from.section("step_effects"), messages, at)?,
         methods: method_records(from.section("combine_methods"), frame.limits.combine_inputs, at)?,
         ai: compile_ai_profiles(
            from.section("ai_profiles"),
            &from.at,
            &pipeline_names(&from.ruleset),
            &item_names,
         )?,
      })
   }
}

/// The names of a ruleset's pipelines.
pub(super) fn pipeline_names(ruleset: &Json) -> Vec<&str> {
   let pipelines = part(ruleset, "pipelines").as_object();
   pipelines
      .into_iter()
      .flatten()
      .map(|(name, _)| name.as_str())
      .collect()
}

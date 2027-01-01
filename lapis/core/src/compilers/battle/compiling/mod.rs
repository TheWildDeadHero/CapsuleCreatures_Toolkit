//! A whole battle, compiled: every section in the order the engine's compiler takes them, so that the first mistake
//! refused is the same.

mod content;
mod frame;
mod life;
mod logic;
mod manifests;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use self::content::Content;
pub use self::frame::MAX_TAGS;
use self::frame::{Conditions, Frame};
use self::life::Life;
use self::logic::{Logic, Written, battle_names};
use self::manifests::Manifests;
use crate::compilers::battle::combine::{Combinations, fewest_records, message_arguments};
use crate::compilers::battle::common::part;
use crate::compilers::battle::content::{MoveScope, compile_moves, compile_species_fields};
use crate::compilers::battle::context::{CONTEXT_KEY, compile_context};
use crate::compilers::battle::field::Field;
use crate::compilers::battle::growth::{Growth, compile_contexts};
use crate::compilers::battle::layout::Layout;
use crate::compilers::battle::limits::DEFAULT_PLATFORM;
use crate::compilers::battle::logic::{Effects, load_sources, split_points};
use crate::compilers::battle::manifest::Sources;
use crate::compilers::battle::nursery::key_egg_role;
use crate::compilers::battle::pipelines::{HandlerRef, PipelineScope, PointEntry, bind_pipelines};
use crate::compilers::battle::progression::Generation;
use crate::compilers::battle::recruit;
use crate::compilers::battle::resources::formula_names;
use crate::compilers::battle::stats::{
   compile_category_by_type, compile_hit_category_by_type, stage_of_kind,
};
use crate::compilers::battle::texts::compile_messages;
use crate::compilers::effects::Catalog;
use crate::compilers::ruleset::{BoundRuleset, Ruleset};
use crate::compilers::text_encoder::CodePage;
use crate::error::Outcome;
use crate::json::Json;

/// What a battle is compiled with, besides its own files.
pub struct CompileOptions<'a> {
   /// Unsaved data that stands for files.
   pub sources: &'a Sources<'a>,
   /// The game's code page.
   pub page: Rc<CodePage>,
   /// The platform whose limits hold; the usual one without a name.
   pub platform: Option<&'a str>,
   /// The scripts manifest whose placeholders the battle's texts know too.
   pub scripts: Option<&'a Path>,
}

/// A compiled battle.
pub struct CompiledBattle {
   /// The merged manifests, without editor data.
   pub manifest: Json,
   /// The names of the ruleset's file.
   pub ruleset_name: String,
   /// The ruleset.
   pub ruleset: Ruleset,
   /// The record's layout.
   pub layout: Layout,
   /// The stats.
   pub stats: Vec<Json>,
   /// The stages.
   pub stages: Vec<Json>,
   /// The resources.
   pub resources: Vec<Json>,
   /// The names of the formulas resources and costs use.
   pub resource_formulas: Vec<String>,
   /// The passive slots.
   pub passive_slots: Vec<Json>,
   /// The rules, with the turn under `turn` and learning and experience under `progress`.
   pub rules: Json,
   /// How new records get their values.
   pub generation: Generation,
   /// The types.
   pub types: Vec<Json>,
   /// The type chart.
   pub chart: Json,
   /// The move categories.
   pub categories: Vec<Json>,
   /// The category hits of each type count as, when types decide it.
   pub hit_categories: Option<Vec<i64>>,
   /// The statuses.
   pub statuses: Vec<Json>,
   /// The weathers.
   pub weathers: Vec<Json>,
   /// The volatile statuses.
   pub volatiles: Vec<Json>,
   /// The conditions of a side.
   pub side_conditions: Vec<Json>,
   /// The conditions of the field.
   pub field_conditions: Vec<Json>,
   /// The flags of moves.
   pub move_flags: Vec<String>,
   /// The moves.
   pub moves: Vec<Json>,
   /// The passives.
   pub passives: Vec<Json>,
   /// The items; the first is none.
   pub items: Vec<Json>,
   /// The points' handlers as effect owners list them.
   pub handlers: Vec<HandlerRef>,
   /// The points' handlers.
   pub point_handlers: Vec<PointEntry>,
   /// The traits.
   pub traits: Vec<Json>,
   /// The experience of every level, by growth.
   pub growth: Vec<Vec<i64>>,
   /// The names of the growths.
   pub growth_names: Vec<String>,
   /// The species.
   pub species: Vec<Json>,
   /// The game's own fields of species.
   pub species_fields: Vec<Json>,
   /// The formats.
   pub formats: Vec<Json>,
   /// The presenters.
   pub presenters: Vec<Json>,
   /// The parties.
   pub parties: Vec<Json>,
   /// The messages.
   pub messages: Json,
   /// The terms.
   pub terms: Json,
   /// The ruleset's pipelines, analysed against the battle.
   pub pipelines: BoundRuleset,
   /// The effect logic.
   pub effects: Effects,
   /// The codes of the texts effect logic shows, and of the conditions' own.
   pub texts: Vec<Json>,
   /// The names effect logic can use.
   pub effect_catalog: Catalog,
   /// The platform.
   pub platform: String,
   /// Every name of the battle, by list.
   pub names: Json,
   /// The bag, the items' fields and the shops.
   pub inventory: Json,
   /// The computer's ways to play.
   pub ai: Json,
   /// The delayed hits.
   pub delayed_hits: Vec<Json>,
   /// Recruiting.
   pub recruit: Json,
   /// The storage boxes.
   pub storage: Json,
   /// How creatures grow and change.
   pub transform: Growth,
   /// The bit of the tag that switches the weather off.
   pub weather_suppress_tags: i64,
   /// What battle data does on the field.
   pub field: Field,
   /// Combinations, eggs and nurseries.
   pub combine: Combinations,
   /// Calls and contacts.
   pub calls: Json,
   /// The items of creatures nobody owns.
   pub unowned_items: Json,
   /// The names of where a battle takes place.
   pub battle_context: Json,
}

/// Compiles a battle. The files it reads go into a list, also when it is refused.
pub fn compile_battle(
   path: &Path,
   options: &CompileOptions<'_>,
   files: &mut Vec<PathBuf>,
) -> Outcome<CompiledBattle> {
   let from = Manifests::load(path, options.sources, files)?;
   let (at, structure_at) = (from.at.as_str(), from.structure_at.as_str());
   let mut frame = Frame::compile(&from, options, files)?;
   let mut conditions = Conditions::compile(&from, &frame)?;
   let written = load_sources(from.section("effects"), &from.folder, at, files, options.sources)?;
   let (logic, points) = split_points(written)?;
   let written = Written { logic, points };
   let crit = stage_of_kind(&frame.stages, "crit").map(|stage| &frame.stages[stage]);
   let crit_max = crit
      .and_then(|stage| stage.entries("range").get(1)?.as_integer())
      .unwrap_or(0);
   let (types, category_entries) = (from.list("types"), from.list("categories"));
   let type_categories = compile_category_by_type(
      from.section("category_by_type"),
      types,
      category_entries,
      &frame.categories,
      structure_at,
      "category_by_type",
   )?;
   let hit_categories = compile_hit_category_by_type(
      from.section("hit_category_by_type"),
      types,
      category_entries,
      &frame.categories,
      type_categories.as_ref(),
      structure_at,
   )?;
   let scope = MoveScope {
      category_entries,
      categories: &frame.categories,
      type_categories: type_categories.as_deref(),
      lookups: &frame.lookups,
      texts: &frame.texts,
      logic: &written.logic,
      move_flags: &frame.move_flags,
      crit_max,
      resources: &frame.resources,
      formulas: frame.formulas(&from),
   };
   let moves = compile_moves(from.list("moves"), &scope, at)?;
   let species_fields = compile_species_fields(from.section("species_fields"), structure_at)?;
   let transformation = part(&from.merged, "transformation");
   let contexts_at = format!("{structure_at}: transformation.context_values");
   let contexts = compile_contexts(transformation.get("context_values"), &contexts_at)?;
   let battle_context = compile_context(part(&from.merged, CONTEXT_KEY), &contexts, structure_at)?;
   let names = battle_names(&from, &frame, &conditions, &species_fields, &battle_context);
   let logic = Logic::compile(&from, &frame, &mut conditions, &names, moves, &written)?;
   let content = Content::compile(&from, &mut frame, &logic, &conditions.ai, &species_fields, files)?;
   let life = Life::compile(&from, &mut frame, &conditions, &content, &names, &species_fields)?;
   let pipelines = bind_pipelines(
      &frame.ruleset,
      &from.ruleset_name,
      &PipelineScope {
         rules: &frame.rules,
         categories: &frame.categories,
         stats: &frame.stats,
         moves: &logic.moves,
         stages: &frame.stages,
         chart: &frame.chart,
         recruit: &life.recruit,
         fewest_records: fewest_records(&conditions.methods),
      },
   )?;
   let mut arguments = message_arguments(&conditions.methods);

   for (message, more) in recruit::message_arguments(&life.recruit) {
      arguments.entry(message).or_default().extend(more);
   }

   let nothing = Json::object([]);
   let messages = from.section("messages").unwrap_or(&nothing);
   let messages = compile_messages(messages, at, &frame.texts, &arguments)?;
   key_egg_role(&mut frame.layout, &life.combine.eggs);
   let resource_formulas = formula_names(&frame.resources, &logic.moves)?;
   let Conditions {
      statuses,
      weathers,
      volatiles,
      side_conditions,
      field_conditions,
      suppress_tags,
      delayed_hits,
      ai,
      ..
   } = conditions;
   Ok(CompiledBattle {
      ruleset: frame.ruleset,
      layout: frame.layout,
      stats: frame.stats,
      stages: frame.stages,
      resources: frame.resources,
      resource_formulas,
      passive_slots: frame.passive_slots,
      rules: frame.rules,
      generation: life.generation,
      types: frame.types,
      chart: frame.chart,
      categories: frame.categories,
      hit_categories,
      statuses,
      weathers,
      volatiles,
      side_conditions,
      field_conditions,
      move_flags: frame.move_flags,
      moves: logic.moves,
      passives: logic.passives,
      items: logic.items,
      handlers: logic.handlers,
      point_handlers: logic.entries,
      traits: content.traits,
      growth: content.growth,
      growth_names: frame.growth_names,
      species: content.species,
      species_fields,
      formats: content.formats,
      presenters: content.presenters,
      parties: content.parties,
      messages,
      terms: frame.texts.terms.unwrap_or_default(),
      pipelines,
      effects: logic.effects,
      texts: logic.texts,
      effect_catalog: logic.catalog,
      platform: options.platform.unwrap_or(DEFAULT_PLATFORM).to_string(),
      names,
      inventory: content.inventory,
      ai,
      delayed_hits,
      recruit: life.recruit,
      storage: life.storage,
      transform: life.growth,
      weather_suppress_tags: suppress_tags,
      field: life.field,
      combine: life.combine,
      calls: life.calls,
      unowned_items: content.unowned_items,
      battle_context,
      ruleset_name: from.ruleset_name.clone(),
      manifest: from.merged,
   })
}

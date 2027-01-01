//! One hit's damage step by step, as the engine computes it: the type tiers that decide alone, then the damage pipeline
//! with the handlers of its points.

use std::cell::RefCell;

use super::pipelines::{compiled_step_text, pipeline_contract};
use super::project::BattleProject;
use super::rules::StatInput;
use crate::compilers::battle::CompiledBattle;
use crate::compilers::battle::chart::{TypeEffect, type_effect};
use crate::compilers::battle::common::{NONE8, is_true, number, pair_of, part};
use crate::compilers::battle::point_runs::{BattlerView, FIRST_LISTED, Hit};
use crate::compilers::battle::turn::MAX_POSITIONS;
use crate::compilers::ruleset::contract::INPUT_DEFAULTS;
use crate::compilers::ruleset::{Range, Roll, StepKind, clamp, run_pipeline};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// The level of battlers when none is given.
pub const DEFAULT_LEVEL: i64 = 50;

/// All hit points, in percent.
pub const PERCENT: i64 = 100;

/// How many battlers a side has out when that is not given.
const SIDE_ACTIVE: i64 = 1;

/// The pipeline of a hit.
const DAMAGE: &str = "damage";

/// The kind of a type tier that lets no damage through; the other kind that decides alone takes all hit points.
const NO_DAMAGE: &str = "zero";

/// The input that names the stage of the speed.
const SPEED_STAGE_INPUT: &str = "speed_stage_id";

/// A creature of a hit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Battler {
   /// Its species.
   pub species: String,
   /// Its level.
   pub level: i64,
   /// Its trait.
   pub own_trait: Option<String>,
   /// Its passive; without one, that of its species' first slot.
   pub passive: Option<String>,
   /// Its status.
   pub status: Option<String>,
   /// The item it holds.
   pub item: Option<String>,
   /// The volatile statuses on it.
   pub volatiles: Vec<String>,
   /// The conditions of its side.
   pub side_conditions: Vec<String>,
   /// How many battlers its side has out.
   pub side_active: Option<i64>,
}

/// A hit to compute.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamageCase {
   /// Who hits.
   pub attacker: Battler,
   /// Who is hit.
   pub defender: Battler,
   /// The move.
   pub move_name: String,
   /// The number drawn; the highest that can be stands for a higher one.
   pub roll: i64,
   /// Whether it is a critical hit.
   pub is_critical: bool,
   /// Whether it hits several targets.
   pub is_spread: bool,
   /// The weather.
   pub weather: Option<String>,
   /// The gene of every stat of both.
   pub genes: i64,
   /// The training of every stat of both.
   pub training: i64,
   /// The attacker's hit points, in percent.
   pub hp_percent: i64,
   /// The stage of the stat the attacker hits with.
   pub offense_stage: i64,
   /// The stage of the stat the defender takes it with.
   pub defense_stage: i64,
}

impl Default for DamageCase {
   fn default() -> Self {
      Self {
         attacker: Battler::default(),
         defender: Battler::default(),
         move_name: String::new(),
         roll: 0,
         is_critical: false,
         is_spread: false,
         weather: None,
         genes: 0,
         training: 0,
         hp_percent: PERCENT,
         offense_stage: 0,
         defense_stage: 0,
      }
   }
}

/// A step that ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceStep {
   /// Its place in the pipeline.
   pub index: usize,
   /// Its kind.
   pub kind: StepKind,
   /// The variable it set.
   pub variable: String,
   /// A point's value before its handlers.
   pub before: Option<i64>,
   /// The variable's value after it.
   pub value: i64,
   /// The step in words.
   pub text: String,
}

/// What a pipeline gave, and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipelineTrace {
   /// Its outputs.
   pub outputs: Vec<(String, i64)>,
   /// The steps that ran.
   pub steps: Vec<TraceStep>,
}

/// A hit's damage and how it came about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamageTrace {
   /// The damage.
   pub damage: i64,
   /// The kind of the type tier that decided alone.
   pub decisive: Option<String>,
   /// The pipeline's inputs.
   pub inputs: Vec<(&'static str, i64)>,
   /// The steps that ran.
   pub steps: Vec<TraceStep>,
   /// The attacker as handlers read it.
   pub attacker: BattlerView,
   /// The defender as handlers read it.
   pub defender: BattlerView,
   /// The type of the hit.
   pub hit_type: String,
   /// The type of the move.
   pub own_type: String,
}

impl TraceStep {
   /// The step as a line: "[3] point power on power: power = 60 -> 90".
   pub fn line(&self) -> String {
      let before = self
         .before
         .map_or(String::new(), |before| format!("{before} -> "));
      format!(
         "[{}] {}: {} = {before}{}",
         self.index, self.text, self.variable, self.value
      )
   }
}

impl DamageTrace {
   /// The whole computation as lines.
   pub fn lines(&self) -> Vec<String> {
      let mut lines = Vec::new();

      if self.hit_type != self.own_type {
         lines.push(format!(
            "hit type {} (the move_type point; the move's own: {})",
            self.hit_type, self.own_type
         ));
      }

      let inputs = self.inputs.iter().map(|(name, value)| format!("{name} {value}"));
      lines.push(format!("inputs: {}", inputs.collect::<Vec<_>>().join(", ")));

      if let Some(kind) = &self.decisive {
         lines.push(format!("decisive type tier {kind}: no pipeline runs"));
      }

      lines.extend(self.steps.iter().map(|step| format!("  {}", step.line())));
      lines.push(format!("damage {}", self.damage));
      lines
   }
}

/// The number of an entry of a list.
fn index_of(compiled: &CompiledBattle, list: &str, name: &str, what: &str) -> Outcome<usize> {
   let mut names = compiled.names.entries(list).iter();

   match names.position(|own| own.as_text() == Some(name)) {
      Some(index) => Ok(index),
      None => refuse!("no {what} {}", repr_text(name)),
   }
}

/// The number of an entry when one is named.
fn maybe_index(
   compiled: &CompiledBattle,
   list: &str,
   name: Option<&String>,
   what: &str,
) -> Outcome<Option<usize>> {
   name.map(|name| index_of(compiled, list, name, what)).transpose()
}

/// The passive of a species' first slot; when that is empty, that of the first filled slot new creatures draw from.
pub fn first_slot_passive(compiled: &CompiledBattle, species: &Json) -> i64 {
   let own = species.entries("passives").iter().filter_map(Json::as_integer);
   let mut filled = own
      .enumerate()
      .filter(|(slot, passive)| {
         let is_rolled = compiled
            .passive_slots
            .get(*slot)
            .is_some_and(|slot| is_true(slot, "rolled"));
         *passive != NONE8 && (*slot == 0 || is_rolled)
      })
      .map(|(_, passive)| passive);
   filled.next().unwrap_or(NONE8)
}

/// The bits of some entries of a list.
fn bits_of(compiled: &CompiledBattle, list: &str, names: &[String], what: &str) -> Outcome<u64> {
   let mut bits = 0;

   for name in names {
      bits |= 1_u64
         .checked_shl(index_of(compiled, list, name, what)? as u32)
         .unwrap_or(0);
   }

   Ok(bits)
}

/// A creature as handlers read it.
fn battler_view(
   compiled: &CompiledBattle,
   own: &Battler,
   case: &DamageCase,
   hp_percent: i64,
) -> Outcome<BattlerView> {
   let mut species = compiled.species.iter();
   let Some(species) = species.find(|record| record.text("name") == Some(own.species.as_str())) else {
      refuse!("no species {}", repr_text(&own.species));
   };
   maybe_index(compiled, "traits", own.own_trait.as_ref(), "trait")?;
   let count = compiled.stats.len();
   let genes = vec![case.genes; count];
   let stats = compiled.preview_stats(
      &own.species,
      own.level,
      [&genes, &vec![case.training; count], &[]],
      own.own_trait.as_deref(),
   )?;
   let pool = compiled.stats.iter().position(|stat| is_true(stat, "pool"));
   let max_hp = pool.map_or(0, |pool| stats[pool]);
   let status = maybe_index(compiled, "statuses", own.status.as_ref(), "status")?;
   let item = maybe_index(compiled, "items", own.item.as_ref(), "item")?;
   let passive = maybe_index(compiled, "passives", own.passive.as_ref(), "passive")?;
   let listed = |index: Option<usize>| index.map_or(0, |index| index as i64 + FIRST_LISTED);
   let types = species.entries("types").iter().filter_map(Json::as_integer);
   Ok(BattlerView {
      stats,
      max_hp,
      hp: (max_hp * hp_percent).div_euclid(PERCENT),
      level: own.level,
      stages: vec![0; compiled.stages.len()],
      types: types.filter(|own| *own != NONE8).collect(),
      passive: passive.map_or_else(|| first_slot_passive(compiled, species), |index| index as i64),
      status: listed(status),
      item: listed(item),
      genes,
      volatiles: 0,
      side_conditions: 0,
      side_active: SIDE_ACTIVE,
   })
}

/// Puts the conditions of a creature and of its side into its view.
fn add_conditions(compiled: &CompiledBattle, view: &mut BattlerView, own: &Battler) -> Outcome<()> {
   view.volatiles = bits_of(compiled, "volatiles", &own.volatiles, "volatile")?;
   view.side_conditions = bits_of(
      compiled,
      "side_conditions",
      &own.side_conditions,
      "side condition",
   )?;

   if let Some(count) = own.side_active {
      if !(1..=MAX_POSITIONS as i64).contains(&count) {
         refuse!("battlers on a side: 1 to {MAX_POSITIONS}, got {count}");
      }

      view.side_active = count;
   }

   Ok(())
}

/// The stage of a stat of a category, when it has one.
fn stage_of<'a>(compiled: &'a CompiledBattle, category: &Json, key: &str) -> Option<(usize, &'a Json)> {
   let stat = compiled.stats.get(usize::try_from(number(category, key)).ok()?)?;
   let index = usize::try_from(number(stat, "stage")).ok()?;
   Some((index, compiled.stages.get(index)?))
}

/// The values the stage of a category's stat can have.
fn stage_range(compiled: &CompiledBattle, category: &Json, key: &str) -> Range {
   stage_of(compiled, category, key).map_or((0, 0), |(_, stage)| pair_of(part(stage, "range")))
}

/// Sets the stage of a category's stat, within its range. Gives its number and its value, for a stat with one.
fn set_stage(
   compiled: &CompiledBattle,
   view: &mut BattlerView,
   category: &Json,
   key: &str,
   value: i64,
) -> (i64, i64) {
   let Some((index, stage)) = stage_of(compiled, category, key) else {
      return (NONE8, 0);
   };
   view.stages[index] = clamp(value, pair_of(part(stage, "range")));
   (index as i64, view.stages[index])
}

/// The name of a type.
fn type_name(compiled: &CompiledBattle, index: i64) -> String {
   let names = compiled.names.entries("types");
   let name = usize::try_from(index).ok().and_then(|index| names.get(index));
   name.map(crate::json::plain).unwrap_or_default()
}

/// The category of a move, when hits of it do damage.
fn damaging_category<'a>(compiled: &'a CompiledBattle, record: &Json) -> Option<&'a Json> {
   let category = compiled.categories.get(number(record, "category") as usize)?;
   (number(category, "offense") != NONE8).then_some(category)
}

impl BattleProject {
   /// The stages the calculator offers for a move: of the stat it hits with and of the one that takes it; nothing when
   /// the battle does not compile or the move does no damage.
   pub fn move_stage_ranges(&self, move_name: &str) -> Option<(Range, Range)> {
      let compiled = self.compile(None).ok()?;
      let index = index_of(&compiled, "moves", move_name, "move").ok()?;
      let category = damaging_category(&compiled, &compiled.moves[index])?;
      Some((
         stage_range(&compiled, category, "offense"),
         stage_range(&compiled, category, "defense"),
      ))
   }

   /// Computes a hit.
   pub fn damage_trace(&self, case: &DamageCase) -> Outcome<DamageTrace> {
      let compiled = self.compile(None)?;
      let compiled = &*compiled;
      self.check_level(case.attacker.level)?;

      if case.defender.level != case.attacker.level {
         self.check_level_of(case.defender.level, "defender level")?;
      }

      self.check_stat_inputs(&[
         (StatInput::Gene, &[case.genes]),
         (StatInput::Training, &[case.training]),
      ])?;
      let move_index = index_of(compiled, "moves", &case.move_name, "move")?;
      let weather = maybe_index(compiled, "weathers", case.weather.as_ref(), "weather")?;
      let mut user = battler_view(compiled, &case.attacker, case, case.hp_percent)?;
      let mut target = battler_view(compiled, &case.defender, case, PERCENT)?;
      add_conditions(compiled, &mut user, &case.attacker)?;
      add_conditions(compiled, &mut target, &case.defender)?;
      let record = &compiled.moves[move_index];
      let Some(category) = damaging_category(compiled, record) else {
         let names = compiled.names.entries("categories");
         let name = names.get(number(record, "category") as usize);
         refuse!(
            "{}'s category {} is not damaging",
            case.move_name,
            name.map(crate::json::plain).unwrap_or_default()
         );
      };
      let offense = set_stage(compiled, &mut user, category, "offense", case.offense_stage);
      let defense = set_stage(compiled, &mut target, category, "defense", case.defense_stage);

      // The type of the hit comes first: the chart and the handlers read it.
      let hit = Hit {
         battle: compiled,
         user: &user,
         target: &target,
         move_index,
         weather: weather.map_or(NONE8, |index| index as i64),
         is_critical: false,
         move_type: None,
      };
      let typed = hit.typed();
      let effect = type_effect(&compiled.chart, compiled.types.len() as i64, typed, &target.types);
      let stat = |view: &BattlerView, key: &str| view.stats[number(category, key) as usize];
      let inputs = vec![
         ("level", user.level),
         ("move_power", number(record, "power")),
         ("offense_raw", stat(&user, "offense")),
         ("offense_stage", offense.1),
         ("defense_raw", stat(&target, "defense")),
         ("defense_stage", defense.1),
         ("crit", case.is_critical.into()),
         ("spread", case.is_spread.into()),
         ("same_type", user.types.contains(&typed).into()),
         ("type_exp", effect.exponent),
         ("offense_stage_id", offense.0),
         ("defense_stage_id", defense.0),
      ];
      let (damage, steps) = match effect.decisive.as_deref() {
         Some(NO_DAMAGE) => (0, Vec::new()),
         Some(_) => (target.hp, Vec::new()),
         None => {
            let hit = Hit {
               is_critical: case.is_critical,
               move_type: Some(typed),
               ..hit
            };
            run_damage(&hit, &inputs, case.roll, &effect)?
         }
      };
      Ok(DamageTrace {
         damage,
         decisive: effect.decisive,
         inputs,
         steps,
         hit_type: type_name(compiled, typed),
         own_type: type_name(compiled, number(record, "type")),
         attacker: user,
         defender: target,
      })
   }

   /// Runs a pipeline on some inputs, without the handlers of its points.
   pub fn pipeline_trace(&self, name: &str, inputs: &[(String, i64)], roll: i64) -> Outcome<PipelineTrace> {
      let contract = pipeline_contract(name)?;
      let mut inputs: indexmap::IndexMap<String, i64> = inputs.iter().cloned().collect();
      let is_missing = |input: &&&str| {
         !inputs.contains_key(**input) && !INPUT_DEFAULTS.iter().any(|(own, _)| own == *input)
      };
      let missing: Vec<&str> = contract.inputs.iter().filter(is_missing).copied().collect();

      if !missing.is_empty() {
         refuse!("{name} needs {}", missing.join(", "));
      }

      let analysis = self.bound_ruleset();
      let Some(bound) = analysis.ruleset else {
         refuse!("{}", analysis.problem.unwrap_or_default());
      };

      if contract.inputs.contains(&SPEED_STAGE_INPUT)
         && !inputs.contains_key(SPEED_STAGE_INPUT)
         && let Ok(compiled) = self.compile(None)
         && let Some(speed) = compiled.stats.iter().find(|stat| is_true(stat, "order"))
         && number(speed, "stage") != NONE8
      {
         inputs.insert(SPEED_STAGE_INPUT.to_string(), number(speed, "stage"));
      }

      let run = run_pipeline(&bound, name, &inputs, None, Roll::Fixed(roll), None)?;
      let steps = bound.ruleset.pipelines[name].steps.iter().zip(run.trace);
      let steps = steps
         .enumerate()
         .map(|(index, (step, (variable, value)))| TraceStep {
            index,
            kind: step.kind,
            variable,
            before: None,
            value,
            text: compiled_step_text(step),
         });
      Ok(PipelineTrace {
         outputs: run.outputs.into_iter().collect(),
         steps: steps.collect(),
      })
   }
}

/// Runs the damage pipeline. Gives the damage and the steps.
fn run_damage(
   hit: &Hit<'_>,
   inputs: &[(&'static str, i64)],
   roll: i64,
   effect: &TypeEffect,
) -> Outcome<(i64, Vec<TraceStep>)> {
   let bound = &hit.battle.pipelines;
   let inputs = inputs.iter().map(|(name, value)| (name.to_string(), *value));
   let given = RefCell::new(Vec::new());
   let points = |point: &str, value: i64| {
      given.borrow_mut().push(value);
      Ok(hit.run(point, value))
   };
   let run = run_pipeline(
      bound,
      DAMAGE,
      &inputs.collect(),
      Some(&points),
      Roll::Fixed(roll),
      Some(&effect.factors),
   )?;
   let mut given = given.into_inner().into_iter();
   let steps = bound.ruleset.pipelines[DAMAGE].steps.iter().zip(run.trace);
   let steps = steps
      .enumerate()
      .map(|(index, (step, (variable, value)))| TraceStep {
         index,
         kind: step.kind,
         variable,
         before: (step.kind == StepKind::Point).then(|| given.next()).flatten(),
         value,
         text: compiled_step_text(step),
      });
   Ok((run.outputs[DAMAGE], steps.collect()))
}

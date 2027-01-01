//! The handlers of modifier points, and the ruleset's pipelines analysed against the battle.

use indexmap::IndexMap;

use super::chart::battle_chart;
use super::common::{NONE8, check_keys, is_true, joined, name_of, number, pair_of, part, plain};
use super::logic::OwnerTable;
use super::stats::{BattleStages, battle_stages};
use super::templates::quoted;
use crate::compilers::effects::{self, Catalog, PureHandler, SourceError};
use crate::compilers::ruleset::contract::{MAX_COMBINE_COUNT, PAIR_COUNT};
use crate::compilers::ruleset::{self, BattleValues, BoundRuleset, Point, Range, Ranges, Ruleset};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// The number of the first point among the handlers' hooks.
pub const POINT_BASE: i64 = 16;

/// The lists whose entries can handle points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerList {
   /// The passives.
   Passives,
   /// The items.
   Items,
   /// The statuses.
   Statuses,
   /// The weathers.
   Weathers,
   /// The moves.
   Moves,
   /// The volatile statuses.
   Volatiles,
   /// The side conditions.
   SideConditions,
}

impl OwnerList {
   /// Every list.
   pub const ALL: [Self; 7] = [
      Self::Passives,
      Self::Items,
      Self::Statuses,
      Self::Weathers,
      Self::Moves,
      Self::Volatiles,
      Self::SideConditions,
   ];

   /// The lists whose entries hold handlers in the manifests.
   pub const WITH_MANIFEST_HANDLERS: [Self; 4] =
      [Self::Passives, Self::Items, Self::Statuses, Self::Weathers];

   /// The list's key.
   pub fn key(self) -> &'static str {
      match self {
         Self::Passives => "passives",
         Self::Items => "items",
         Self::Statuses => "statuses",
         Self::Weathers => "weathers",
         Self::Moves => "moves",
         Self::Volatiles => "volatiles",
         Self::SideConditions => "side_conditions",
      }
   }

   /// The word a point's sources use.
   pub fn source(self) -> &'static str {
      match self {
         Self::SideConditions => "side",
         other => other.kind(),
      }
   }

   /// The word effect logic uses.
   pub fn kind(self) -> &'static str {
      match self {
         Self::Passives => "passive",
         Self::Items => "item",
         Self::Statuses => "status",
         Self::Weathers => "weather",
         Self::Moves => "move",
         Self::Volatiles => "volatile",
         Self::SideConditions => "side_condition",
      }
   }
}

/// The handlers of points in effect logic, by owner.
pub type PointTable = OwnerTable<Vec<Json>>;

/// A compiled handler of a point.
#[derive(Clone, Debug)]
pub struct PointEntry {
   /// What messages call it.
   pub label: String,
   /// The point.
   pub point: String,
   /// Its source as a tree.
   pub node: Json,
   /// What it computes.
   pub handler: PureHandler,
   /// The list of its owner.
   pub list: OwnerList,
   /// The name of its owner.
   pub owner: String,
}

/// A battle's handler: which hook runs it, and where it is among the points' handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandlerRef {
   /// [`POINT_BASE`] and the point's number.
   pub hook: i64,
   /// The number of the handler.
   pub first: usize,
}

impl HandlerRef {
   /// The handler as a value.
   pub fn to_json(self) -> Json {
      Json::object([
         ("hook", self.hook.into()),
         ("count", 0.into()),
         ("first", self.first.into()),
      ])
   }
}

/// Compiles the handlers of points.
pub struct PointHandlers<'a> {
   points: &'a IndexMap<String, Point>,
   catalog: Catalog,
   /// The handlers so far.
   pub entries: Vec<PointEntry>,
}

/// The names points' handlers can use.
fn point_catalog(names: &Json, stages: &[String]) -> Outcome<Catalog> {
   let mut structure = Json::Object(Default::default());

   for list in [
      "types",
      "categories",
      "statuses",
      "weathers",
      "moves",
      "items",
      "passives",
      "species",
      "stats",
      "move_flags",
      "volatiles",
      "side_conditions",
      "field_conditions",
      "tags",
      "species_fields",
   ] {
      structure.set(list, part(names, list).clone());
   }

   structure.set("stages", Json::array(stages.iter().map(String::as_str)));
   Catalog::new(&structure).map_err(SourceError::into_refusal)
}

impl<'a> PointHandlers<'a> {
   /// Begins with a ruleset's points and a battle's names.
   pub fn new(points: &'a IndexMap<String, Point>, names: &Json, stages: &[String]) -> Outcome<Self> {
      Ok(Self {
         points,
         catalog: point_catalog(names, stages)?,
         entries: Vec::new(),
      })
   }

   /// Adds a handler written as text in a manifest.
   fn add_text(
      &mut self,
      list: OwnerList,
      owner: &str,
      point: &str,
      code: &str,
      at: &str,
   ) -> Outcome<HandlerRef> {
      let text = format!(
         "{} {} {{\n   point {point} {code}\n}}\n",
         list.kind(),
         quoted(owner)
      );
      let tree = effects::parse(&text, at).map_err(|e| StudioError::new(format!("{at}: {e}")))?;
      let owner_node = tree.entries("owners").first();
      let node = owner_node.and_then(|owner| owner.entries("handlers").first());

      match node.filter(|node| node.has("point")) {
         Some(node) => self.add_node(list, owner, node, at),
         None => refuse!("{at}: not a point handler: {}", repr_text(code)),
      }
   }

   /// Adds a handler.
   fn add_node(&mut self, list: OwnerList, owner: &str, node: &Json, at: &str) -> Outcome<HandlerRef> {
      let name = node.text("point").unwrap_or_default();
      let Some(point) = self.points.get(name) else {
         refuse!(
            "{at}: unknown point {} (the ruleset's points: {})",
            repr_text(name),
            joined(self.points.keys(), "none")
         );
      };
      let source = list.source();
      let runs =
         |own: &String| own == source || own.strip_suffix(source).is_some_and(|rest| rest.ends_with('.'));

      if !point.sources.iter().any(runs) {
         refuse!(
            "{at}: point {name} has no {source} source (its sources: {}), so this handler would never run",
            joined(&point.sources, "none")
         );
      }

      let handler =
         PureHandler::read(node, &self.catalog).map_err(|e| StudioError::new(format!("{at}: {e}")))?;
      self.entries.push(PointEntry {
         label: format!("{} {owner}: point {name}", list.kind()),
         point: name.to_string(),
         node: node.clone(),
         handler,
         list,
         owner: owner.to_string(),
      });
      Ok(HandlerRef {
         hook: POINT_BASE + point.id as i64,
         first: self.entries.len() - 1,
      })
   }

   /// Adds a handler of a manifest's list.
   fn add_manifest(&mut self, list: OwnerList, owner: &str, entry: &Json, at: &str) -> Outcome<HandlerRef> {
      if !entry.has("point") {
         refuse!(
            "{at}: a manifest handler is a point handler {{\"point\": name, \"code\": text}} (other logic belongs in \
             the owner's .ceffect source)"
         );
      }

      check_keys(entry, &["point", "code"], at)?;
      let Some(point) = entry.text("point") else {
         refuse!("{at}: a point handler names its point");
      };
      let Some(code) = entry.text("code") else {
         refuse!("{at}.code must be effect-language text (\"[when EXPR] {{ modify by 1.5; }}\")");
      };
      self.add_text(list, owner, point, code, at)
   }

   /// Adds the handlers of a manifest's entry, then those of its effect logic.
   pub fn add_entry(
      &mut self,
      list: OwnerList,
      entry: &Json,
      at: &str,
      handlers: &mut Vec<HandlerRef>,
      logic: &PointTable,
   ) -> Outcome<()> {
      let own: &[Json] = match entry.get("handlers") {
         None => &[],
         Some(Json::Array(own)) => own,
         Some(_) => refuse!("{at}.handlers must be a list"),
      };

      for (index, handler) in own.iter().enumerate() {
         let place = format!("{at}.handlers[{index}]");
         handlers.push(self.add_manifest(list, name_of(entry), handler, &place)?);
      }

      self.add_logic(list, name_of(entry), at, handlers, logic)
   }

   fn add_logic(
      &mut self,
      list: OwnerList,
      owner: &str,
      at: &str,
      handlers: &mut Vec<HandlerRef>,
      logic: &PointTable,
   ) -> Outcome<()> {
      for node in logic.find(list.kind(), owner).into_iter().flatten() {
         let place = format!("{at}: .ceffect point {}", plain(node.get("point")));
         handlers.push(self.add_node(list, owner, node, &place)?);
      }

      Ok(())
   }

   /// Adds the handlers of statuses or weathers.
   pub fn add_conditions(
      &mut self,
      entries: &[Json],
      list: OwnerList,
      records: &mut [Json],
      handlers: &mut Vec<HandlerRef>,
      at: &str,
      logic: &PointTable,
   ) -> Outcome<()> {
      for (index, (entry, record)) in entries.iter().zip(records).enumerate() {
         let place = format!("{at}: {}[{index}] ({})", list.key(), name_of(entry));
         let first = handlers.len();
         self.add_entry(list, entry, &place, handlers, logic)?;
         note_handlers(record, first, handlers);
      }

      Ok(())
   }

   /// Adds the handlers of entries that have them only in effect logic.
   pub fn add_logic_points(
      &mut self,
      names: &[String],
      list: OwnerList,
      records: &mut [Json],
      handlers: &mut Vec<HandlerRef>,
      at: &str,
      logic: &PointTable,
   ) -> Outcome<()> {
      for (name, record) in names.iter().zip(records) {
         let first = handlers.len();
         let place = format!("{at}: {} {name}", list.kind());
         self.add_logic(list, name, &place, handlers, logic)?;
         note_handlers(record, first, handlers);
      }

      Ok(())
   }
}

/// Notes in a record which handlers are its own.
fn note_handlers(record: &mut Json, first: usize, handlers: &[HandlerRef]) {
   let own = &handlers[first..];
   let mask = own
      .iter()
      .fold(0, |mask, handler| mask | 1_i64 << (handler.hook - POINT_BASE));
   record.set("first_handler", if own.is_empty() { 0 } else { first });
   record.set("handler_count", own.len());
   record.set("point_mask", mask);
}

/// The lowest and highest bound of some ranges.
fn hull(ranges: impl IntoIterator<Item = Range>, otherwise: Range) -> Range {
   let found = ranges.into_iter().fold(None, |found: Option<Range>, range| {
      Some(match found {
         Some(hull) => (hull.0.min(range.0), hull.1.max(range.1)),
         None => range,
      })
   });
   found.unwrap_or(otherwise)
}

/// The rest of what the ruleset's pipelines depend on.
pub struct PipelineScope<'a> {
   /// The compiled rules.
   pub rules: &'a Json,
   /// The compiled categories.
   pub categories: &'a [Json],
   /// The compiled stats, with their bounds.
   pub stats: &'a [Json],
   /// The compiled moves.
   pub moves: &'a [Json],
   /// The compiled stages.
   pub stages: &'a [Json],
   /// The compiled chart.
   pub chart: &'a Json,
   /// The compiled recruiting rules, or `null`.
   pub recruit: &'a Json,
   /// The fewest records a combination takes.
   pub fewest_records: i64,
}

impl PipelineScope<'_> {
   fn stat(&self, category: &Json, key: &str) -> Option<&Json> {
      self.stats.get(number(category, key) as usize)
   }

   fn bounds(&self, categories: &[&Json], key: &str) -> Range {
      let stats = categories.iter().filter_map(|category| self.stat(category, key));
      hull(stats.map(|stat| pair_of(part(stat, "bounds"))), (1, 1))
   }

   fn stage_ids(&self, categories: &[&Json], key: &str) -> Range {
      let stats = categories.iter().filter_map(|category| self.stat(category, key));
      let ids = stats.map(|stat| number(stat, "stage"));
      hull(ids.map(|id| (id, id)), (NONE8, NONE8))
   }

   /// The range of every pipeline input the battle narrows.
   fn inputs(&self) -> IndexMap<String, Ranges> {
      let numbers = |key: &'static str, moves: &[&Json], otherwise: Range| {
         hull(
            moves.iter().map(|own| (number(own, key), number(own, key))),
            otherwise,
         )
      };
      let formula_moves: Vec<&Json> = self.moves.iter().filter(|own| is_true(own, "formula")).collect();
      let aimed: Vec<&Json> = self
         .moves
         .iter()
         .filter(|own| number(own, "accuracy") != 0)
         .collect();
      let damaging: Vec<&Json> = self
         .categories
         .iter()
         .filter(|category| number(category, "offense") != NONE8)
         .collect();
      let own_hit = [&self.categories[number(self.rules, "self_hit_category") as usize]];
      let power = number(self.rules, "self_hit_power");
      let hit = |power: Range, categories: &[&Json]| {
         vec![
            ("move_power", power),
            ("offense_raw", self.bounds(categories, "offense")),
            ("defense_raw", self.bounds(categories, "defense")),
            ("offense_stage_id", self.stage_ids(categories, "offense")),
            ("defense_stage_id", self.stage_ids(categories, "defense")),
         ]
      };
      let chosen = |key: &str| self.stats.iter().find(|stat| is_true(stat, key));
      let bounds = |stat: Option<&Json>| stat.map_or((0, 0), |stat| pair_of(part(stat, "bounds")));
      let speed = chosen("order");
      let speed_stage = speed.map_or(NONE8, |stat| number(stat, "stage"));
      let odds_stat = bounds(chosen("odds"));
      let count = vec![("count", (self.fewest_records, MAX_COMBINE_COUNT))];
      let recruit = |key: &str| pair_of(part(self.recruit, key));
      let inputs = [
         ("damage", hit(numbers("power", &formula_moves, (1, 1)), &damaging)),
         ("self_hit", hit((power, power), &own_hit)),
         (
            "speed",
            vec![
               ("speed_raw", bounds(speed)),
               ("speed_stage_id", (speed_stage, speed_stage)),
            ],
         ),
         (
            "accuracy",
            vec![("move_accuracy", numbers("accuracy", &aimed, (1, 1)))],
         ),
         (
            "crit",
            vec![("move_crit_stage", numbers("crit_stage", &formula_moves, (0, 0)))],
         ),
         (
            "effect_odds",
            vec![("user_stat", odds_stat), ("target_stat", odds_stat)],
         ),
         (
            "recruit_odds",
            vec![
               ("recruit_rate", recruit("rate_range")),
               ("status_bonus", recruit("bonus_range")),
            ],
         ),
         ("combine_odds", count.clone()),
         ("combine_fee", count),
      ];
      let named = |(name, ranges): (&str, Vec<(&str, Range)>)| {
         let ranges = ranges
            .into_iter()
            .map(|(input, range)| (input.to_string(), range));
         (name.to_string(), ranges.collect())
      };
      inputs.into_iter().map(named).collect()
   }
}

/// The records a combination takes when the battle has none.
pub const FEWEST_RECORDS: i64 = PAIR_COUNT;

/// Analyses the ruleset's pipelines with the battle's own ranges.
pub fn bind_pipelines(
   ruleset: &Ruleset,
   ruleset_name: &str,
   scope: &PipelineScope<'_>,
) -> Outcome<BoundRuleset> {
   let BattleStages {
      stages,
      stat,
      accuracy,
      evasion,
      crit,
   } = battle_stages(scope.stages);
   let battle = BattleValues {
      stat_cap: number(scope.rules, "stat_cap"),
      level_max: number(scope.rules, "level_max"),
      stages,
      stat_stage: stat,
      accuracy_stage: accuracy,
      evasion_stage: evasion,
      crit_stage: crit,
      chart: battle_chart(scope.chart),
      inputs: scope.inputs(),
   };
   let bound = ruleset::bind(ruleset, Some(battle), ruleset_name)?;
   let pipeline = bound.ruleset.pipelines.get("speed");
   let speed = pipeline.and_then(|pipeline| pipeline.ranges.get("speed"));
   let (low, high) = speed.copied().unwrap_or_default();

   for input in ["speed", "foe_speed"] {
      let have = ruleset.inputs.get(input);

      if have.is_none_or(|have| have.0 > low || have.1 < high) {
         let declared = have.map_or(String::new(), |have| {
            format!("; it declares {}", repr(&Json::array([have.0, have.1])))
         });
         refuse!(
            "{ruleset_name}: input {} must cover [{low}, {high}] (the speed pipeline's output, which escape_odds is \
             given){declared}",
            repr_text(input)
         );
      }
   }

   Ok(bound)
}

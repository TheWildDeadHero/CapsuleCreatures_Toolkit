//! A battle's own numbers, and whether the ruleset's formulas take every value the data gives them.

use super::common::{
   Lookups, NONE16, PERCENT, U8_MAX, U16_MAX, check_keys, integer_or, name_of, number, pair, part,
};
use super::layout::Layout;
use super::progression::{DEFAULT_LEVEL_MAX, DEFAULT_RANK_MAX, MAX_LEVEL_MAX, MAX_REWARD, MIN_LEVEL_MAX};
use super::stats::is_damaging;
use super::turn::{ESCAPE_ATTEMPTS_MAX, MAX_BATTLERS};
use crate::compilers::ruleset::{Range, Ranges, Ruleset, interval};
use crate::error::Outcome;
use crate::json::{Json, repr_text};
use crate::refuse;

/// Rules that moved to the stages, with where.
const MOVED_TO_STAGES: [(&str, &str); 3] = [
   ("stat_stages", "each stat stage's \"table\""),
   ("accuracy_stages", "the accuracy stage's \"table\""),
   ("crit_odds", "the crit stage's \"table\" (odds)"),
];

/// Rules that are volatile statuses now.
const NOW_VOLATILES: [&str; 2] = ["confusion", "protect_chain"];

/// The formula inputs that are roles of a record.
pub const STAT_INPUT_ROLES: [(&str, &str); 3] = [
   ("gene", "stat_genes"),
   ("training", "stat_training"),
   ("awaken", "stat_awaken"),
];

/// The power of the hit a confused creature gives itself when the rules give none.
pub const DEFAULT_SELF_HIT_POWER: i64 = 1;

/// The keys of the rules.
const RULE_KEYS: [&str; 6] = [
   "stat_cap",
   "level_max",
   "rank_max",
   "self_hit",
   "fallback_move",
   "allow_eggs",
];

/// The keys of the self-hit.
const SELF_HIT_KEYS: [&str; 2] = ["power", "category"];

/// Compiles the rules.
pub fn compile_rules(
   source: Option<&Json>,
   category_entries: &[Json],
   categories: &[Json],
   lookups: &Lookups,
   at: &str,
) -> Outcome<Json> {
   let empty = Json::Object(Default::default());
   let source = source.unwrap_or(&empty);

   if let Some(old) = NOW_VOLATILES.into_iter().find(|key| source.has(key)) {
      refuse!(
         "{at}: rules.{old} is gone: confusion and protection are volatile records (\"volatiles\": duration, chain \
          {{den, cap}}, ...) and rules.self_hit {{power, category}} is the self-hit's"
      );
   }

   if let Some((old, now)) = MOVED_TO_STAGES.iter().find(|(key, _)| source.has(key)) {
      refuse!(
         "{at}: rules.{old} is gone: the stages hold their tables (\"stages\": {now}, with the stage's \"range\")"
      );
   }

   let at = format!("{at}: rules");
   check_keys(source, &RULE_KEYS, &at)?;
   let hit = source.get("self_hit").unwrap_or(&empty);
   check_keys(hit, &SELF_HIT_KEYS, &format!("{at}.self_hit"))?;
   let place = format!("{at}.self_hit.category");
   let usual = (0..)
      .zip(category_entries)
      .find(|(index, _)| is_damaging(categories, *index))
      .map(|(_, entry)| part(entry, "name"));
   let category = match hit
      .get("category")
      .or(usual)
      .filter(|category| !category.is_null())
   {
      Some(category) => Some(lookups.categories.find(category, &place)?),
      None => None,
   };
   let Some(category) = category.filter(|&category| is_damaging(categories, category)) else {
      refuse!("{place} must name a damaging category");
   };
   let of = |key: &str, missing: i64, range: (i64, i64)| {
      integer_or(source, key, missing, range, &format!("{at}.{key}"))
   };
   let level_max = of("level_max", DEFAULT_LEVEL_MAX, (MIN_LEVEL_MAX, MAX_LEVEL_MAX))?;
   let stat_cap = of("stat_cap", U16_MAX, (1, U16_MAX))?;
   let rank_max = of("rank_max", DEFAULT_RANK_MAX, (0, U8_MAX))?;
   let power = integer_or(
      hit,
      "power",
      DEFAULT_SELF_HIT_POWER,
      (1, U8_MAX),
      &format!("{at}.self_hit.power"),
   )?;
   let fallback = match source.given("fallback_move") {
      Some(name) => lookups.moves.find(name, &format!("{at}.fallback_move"))?,
      None => NONE16,
   };
   Ok(Json::object([
      ("stat_cap", stat_cap.into()),
      ("level_max", level_max.into()),
      ("rank_max", rank_max.into()),
      ("self_hit_power", power.into()),
      ("self_hit_category", category.into()),
      ("fallback_move", fallback.into()),
   ]))
}

/// The lowest and highest of some numbers.
fn span(numbers: impl IntoIterator<Item = i64>, otherwise: i64) -> Range {
   let found = numbers.into_iter().fold(None, |found: Option<Range>, number| {
      let (low, high) = found.unwrap_or((number, number));
      Some((low.min(number), high.max(number)))
   });
   found.unwrap_or((otherwise, otherwise))
}

/// A number of a list of a record.
fn listed(record: &Json, key: &str, index: usize) -> Option<i64> {
   record.entries(key).get(index).and_then(Json::as_integer)
}

/// Checks that the ruleset's inputs cover every value of the data, and notes in each stat what it can be.
#[allow(clippy::too_many_arguments)]
pub fn check_formula_ranges(
   ruleset: &Ruleset,
   ruleset_name: &str,
   rules: &Json,
   species: &[Json],
   parties: &[Json],
   layout: &Layout,
   stats: &mut [Json],
   traits: &[Json],
) -> Outcome<()> {
   let level_max = number(rules, "level_max");
   let bases = species
      .iter()
      .flat_map(|own| own.entries("base"))
      .filter_map(Json::as_integer);
   let per_stat = STAT_INPUT_ROLES.map(|(input, role)| (input, (0, layout.highest_value(role))));
   let mut given: Vec<(&str, Range)> = vec![("base", span(bases, 1))];
   given.extend(per_stat);
   given.extend([
      ("level", (1, level_max)),
      (
         "yield",
         span(species.iter().map(|own| number(own, "exp_yield")), 0),
      ),
      ("victor_level", (1, level_max)),
      ("participants", (1, MAX_BATTLERS)),
      ("foe_rank", (0, number(rules, "rank_max"))),
      ("outsider", (0, 1)),
      ("attempts", (0, ESCAPE_ATTEMPTS_MAX)),
      (
         "reward_base",
         span(parties.iter().map(|party| number(party, "reward")), 0),
      ),
   ]);

   for (input, (low, high)) in given {
      let have = ruleset.inputs.get(input);

      if have.is_none_or(|have| have.0 > low || have.1 < high) {
         let declared = have.map_or(String::new(), |have| {
            format!("; it declares [{}, {}]", have.0, have.1)
         });
         refuse!(
            "{ruleset_name}: input {} must cover [{low}, {high}] (the engine passes values in that range){declared}",
            repr_text(input)
         );
      }
   }

   if let Some(reward) = ruleset.formulas.get("reward")
      && (reward.range.0 < 0 || reward.range.1 > MAX_REWARD)
   {
      refuse!(
         "{ruleset_name}: reward.range must lie within [0, {MAX_REWARD}] (rewards are not negative and six of them \
          add up inside int32)"
      );
   }

   for (index, stat) in stats.iter_mut().enumerate() {
      let formula_name = stat.text("formula").unwrap_or_default();
      let Some(formula) = ruleset.stat_formulas.get(formula_name) else {
         continue;
      };

      if formula.range.0 < 1 || formula.range.1 > U16_MAX {
         refuse!(
            "{ruleset_name}: stat_formulas.{formula_name}.range must lie within [1, {U16_MAX}] (stats are stored in \
             16 bits and must be at least 1; stat {})",
            repr_text(name_of(stat))
         );
      }

      let mut ranges: Ranges = ruleset.inputs.clone();
      ranges.extend(per_stat.map(|(input, range)| (input.to_string(), range)));
      let own = species.iter().filter_map(|own| listed(own, "base", index));
      ranges.insert("base".to_string(), span(own, 1));
      ranges.insert("level".to_string(), (1, level_max));
      let percents = traits.iter().filter_map(|own| listed(own, "pct", index));
      ranges.insert("trait_pct".to_string(), span(percents.chain([PERCENT]), PERCENT));
      let place = format!("{ruleset_name}: stat {}", name_of(stat));
      let (low, high) = interval(&formula.tree, &ranges, &ruleset.constants, &place, None)?;
      stat.set(
         "bounds",
         pair((low.max(formula.range.0), high.min(formula.range.1))),
      );
   }

   Ok(())
}

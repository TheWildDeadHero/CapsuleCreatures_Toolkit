//! A battle's types and the chart of what they do to each other.

use super::common::{
   Lookups, NONE8, Texts, U8_MAX, U16_MAX, check_keys, integer, integer_or, name_of, number, part, position,
};
use super::texts::{MessageNames, message_list, message_position};
use crate::compilers::ruleset::contract::{COMBINE_MODES, MAX_TYPES_PER, POW2_MAX_UP, Q8_ONE, Q8_SHIFT};
use crate::compilers::ruleset::{ChartValues, power_of_two};
use crate::error::{Outcome, StudioError};
use crate::json::{Json, repr};
use crate::refuse;

/// Most tiers of a chart.
pub const MAX_TIERS: usize = 8;

/// The types of a species in a battle whose chart does not say.
pub const DEFAULT_TYPES_PER: i64 = 1;

/// The kinds of tiers.
pub const TIER_KINDS: [&str; 3] = ["scale", "zero", "ko"];

/// The kind of a tier that multiplies damage.
const SCALE: &str = TIER_KINDS[0];

/// The mode that adds exponents instead of multiplying factors.
const EXPONENT_MODE: &str = COMBINE_MODES[0];

/// How tiers combine when the chart does not say.
pub const DEFAULT_MODE: &str = COMBINE_MODES[1];

/// The keys of a type.
const TYPE_KEYS: [&str; 2] = ["name", "color"];

/// The keys of a chart.
const CHART_KEYS: [&str; 7] = [
   "tiers",
   "combine",
   "messages",
   "types_per_species",
   "added_types",
   "default",
   "matchups",
];

/// The keys of a tier.
const TIER_KEYS: [&str; 4] = ["name", "q8", "decisive", "message"];

/// The messages of a chart: above and below the usual damage.
const MESSAGE_KEYS: [&str; 2] = ["above", "below"];

/// Checks a list of type names.
pub fn check_types(names: &[String], lookups: &Lookups, at: &str) -> Outcome<()> {
   for name in names {
      lookups.types.find(&name.as_str().into(), at)?;
   }

   Ok(())
}

/// Compiles the types.
pub fn compile_types(entries: &[Json], at: &str, texts: &Texts) -> Outcome<Vec<Json>> {
   let mut types = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      check_keys(entry, &TYPE_KEYS, &format!("{at}: types[{index}]"))?;
      let place = format!("types[{index}]");
      types.push(Json::object([
         ("name", texts.text(part(entry, "name"), &format!("{place}.name"))?),
         (
            "color",
            integer_or(entry, "color", 0, (0, U8_MAX), &format!("{place}.color"))?.into(),
         ),
      ]));
   }

   Ok(types)
}

/// The id of a chart's or tier's message.
fn message_code(name: Option<&Json>, messages: &MessageNames, at: &str) -> Outcome<i64> {
   if name.is_none_or(Json::is_null) {
      return Ok(NONE8);
   }

   message_position(messages, name).ok_or_else(|| {
      StudioError::new(format!(
         "{at}: an engine message key the manifest gives ({}) or null",
         message_list(messages)
      ))
   })
}

/// The power of two a factor is.
pub fn exponent_of(factor: i64) -> Option<i64> {
   (-Q8_SHIFT..=POW2_MAX_UP).find(|&exponent| {
      let power = if exponent >= 0 {
         Q8_ONE << exponent
      } else {
         Q8_ONE >> -exponent
      };
      power == factor
   })
}

fn compile_tier(
   entry: &Json,
   before: &[Json],
   mode: &str,
   messages: &MessageNames,
   at: &str,
) -> Outcome<Json> {
   check_keys(entry, &TIER_KEYS, at)?;
   let is_free = |name: &&str| !name.is_empty() && before.iter().all(|tier| name_of(tier) != *name);
   let Some(name) = entry.text("name").filter(is_free) else {
      refuse!("{at}.name: a name no other tier uses");
   };
   let tier = |kind: usize, factor: i64, exponent: i64, message: i64| {
      Json::object([
         ("name", name.into()),
         ("kind", TIER_KINDS[kind].into()),
         ("kind_id", kind.into()),
         ("q8", factor.into()),
         ("exp", exponent.into()),
         ("message", message.into()),
      ])
   };

   if let Some(decisive) = entry.given("decisive") {
      let kind = position(&TIER_KINDS, Some(decisive)).filter(|&kind| kind > 0 && !entry.has("q8"));
      let Some(kind) = kind else {
         refuse!("{at} ({name}): decisive is \"zero\" or \"ko\", without q8");
      };
      let message = message_code(entry.get("message"), messages, &format!("{at}.message"))?;
      return Ok(tier(kind, 0, 0, message));
   }

   if entry.has("message") {
      refuse!(
         "{at} ({name}): only a decisive tier has a message (a scaling result says chart.messages.above / below)"
      );
   }

   let place = format!("{at}.q8 ({name}: a scaling tier's Q8 factor, 256 = x1)");
   let factor = integer(part(entry, "q8"), 0, U16_MAX, &place)?;

   if mode != EXPONENT_MODE {
      return Ok(tier(0, factor, 0, NONE8));
   }

   match exponent_of(factor) {
      Some(exponent) => Ok(tier(0, factor, exponent, NONE8)),
      None => refuse!(
         "{at}.q8 ({name}): combine \"exponent\" needs a power of two times 256 (2^{} to 2^{POW2_MAX_UP}), got \
          {factor}",
         -Q8_SHIFT
      ),
   }
}

/// Whether a tier multiplies by a factor.
fn is_scale(tier: &Json) -> bool {
   tier.text("kind") == Some(SCALE)
}

/// The tier a matchup names, or whose multiplier it gives.
fn tier_of(value: &Json, tiers: &[Json], at: &str) -> Outcome<i64> {
   if let Some(tier) = tiers
      .iter()
      .position(|tier| Some(name_of(tier)) == value.as_text())
   {
      return Ok(tier as i64);
   }

   let multiplier = match value {
      Json::Integer(number) => Some(*number as f64),
      Json::Decimal(number) => Some(*number),
      _ => None,
   };
   let found: Vec<usize> = tiers
      .iter()
      .enumerate()
      .filter(|(_, tier)| match multiplier {
         None => false,
         Some(0.0) => tier.text("kind") == Some("zero"),
         Some(multiplier) => is_scale(tier) && number(tier, "q8") as f64 == multiplier * Q8_ONE as f64,
      })
      .map(|(index, _)| index)
      .collect();

   match found.as_slice() {
      [tier] => Ok(*tier as i64),
      _ => {
         let names: Vec<&str> = tiers.iter().map(name_of).collect();
         refuse!(
            "{at}: a tier ({}) or the multiplier of exactly one tier, got {}",
            names.join(", "),
            repr(value)
         )
      }
   }
}

/// Compiles the chart.
pub fn compile_chart(
   source: Option<&Json>,
   lookups: &Lookups,
   type_count: usize,
   at: &str,
   messages: &MessageNames,
) -> Outcome<Json> {
   let Some(source) = source.filter(|source| source.has("tiers")) else {
      refuse!(
         "{at}: chart is {{tiers, combine, messages, types_per_species, added_types, default, matchups}}: declare \
          chart.tiers and move the attacker rows under chart.matchups"
      );
   };
   check_keys(source, &CHART_KEYS, &format!("{at}: chart"))?;
   let mode = match source.get("combine") {
      Some(mode) => position(&COMBINE_MODES, Some(mode)),
      None => COMBINE_MODES.iter().position(|mode| *mode == DEFAULT_MODE),
   };
   let Some(mode) = mode else {
      refuse!("{at}: chart.combine is one of {}", COMBINE_MODES.join(", "));
   };
   let entries = part(source, "tiers").as_array();
   let Some(entries) = entries.filter(|list| (1..=MAX_TIERS).contains(&list.len())) else {
      refuse!("{at}: chart.tiers lists 1 to {MAX_TIERS} tiers");
   };
   let mut tiers = Vec::new();

   for (index, entry) in entries.iter().enumerate() {
      let place = format!("{at}: chart.tiers[{index}]");
      tiers.push(compile_tier(
         entry,
         &tiers,
         COMBINE_MODES[mode],
         messages,
         &place,
      )?);
   }

   let empty = Json::Object(Default::default());
   let said = source.get("messages").unwrap_or(&empty);
   check_keys(said, &MESSAGE_KEYS, &format!("{at}: chart.messages"))?;
   let [above, below] = MESSAGE_KEYS;
   let message = |key: &str| message_code(said.get(key), messages, &format!("{at}: chart.messages.{key}"));
   let (above, below) = (message(above)?, message(below)?);
   let per_species = integer_or(
      source,
      "types_per_species",
      DEFAULT_TYPES_PER,
      (1, MAX_TYPES_PER),
      &format!("{at}: chart.types_per_species"),
   )?;
   let added = integer_or(
      source,
      "added_types",
      0,
      (0, MAX_TYPES_PER - per_species),
      &format!("{at}: chart.added_types (types_per_species + added_types <= {MAX_TYPES_PER})"),
   )?;
   let usual = match source.get("default") {
      Some(tier) => tier_of(tier, &tiers, &format!("{at}: chart.default"))?,
      None => {
         let neutral = tiers
            .iter()
            .position(|tier| is_scale(tier) && number(tier, "q8") == Q8_ONE);
         let Some(neutral) = neutral else {
            refuse!("{at}: chart.default: name the tier of matchups not given (no tier has q8 256)");
         };
         neutral as i64
      }
   };
   let matchups = compile_matchups(source, lookups, &tiers, usual, type_count, at)?;
   Ok(Json::object([
      ("tiers", Json::Array(tiers)),
      ("combine", COMBINE_MODES[mode].into()),
      ("combine_id", mode.into()),
      ("above", above.into()),
      ("below", below.into()),
      ("types_per_species", per_species.into()),
      ("added_types", added.into()),
      ("matchups", Json::array(matchups)),
   ]))
}

/// The tier of every attacking type against every defending one.
fn compile_matchups(
   source: &Json,
   lookups: &Lookups,
   tiers: &[Json],
   usual: i64,
   type_count: usize,
   at: &str,
) -> Outcome<Vec<i64>> {
   let at = format!("{at}: chart.matchups");
   let mut matchups = vec![usual; type_count * type_count];
   let rows = part(source, "matchups").as_object();

   for (attacker, row) in rows.into_iter().flatten() {
      let from = lookups.types.find(&attacker.as_str().into(), &at)? as usize;
      let Some(row) = row.as_object() else {
         refuse!("{at}.{attacker} must map defending types to tiers");
      };

      for (defender, tier) in row {
         let to = lookups
            .types
            .find(&defender.as_str().into(), &format!("{at}.{attacker}"))? as usize;
         matchups[from * type_count + to] = tier_of(tier, tiers, &format!("{at}.{attacker}.{defender}"))?;
      }
   }

   Ok(matchups)
}

/// The chart as the ruleset's pipelines read it.
pub fn battle_chart(chart: &Json) -> ChartValues {
   let of = |key: &str, otherwise: i64| {
      let scales = chart.entries("tiers").iter().filter(|tier| is_scale(tier));
      let found: Vec<i64> = scales.map(|tier| number(tier, key)).collect();
      if found.is_empty() { vec![otherwise] } else { found }
   };
   ChartValues {
      combine: chart.text("combine").unwrap_or_default().to_string(),
      factors: of("q8", Q8_ONE),
      exponents: of("exp", 0),
      types: number(chart, "types_per_species") + number(chart, "added_types"),
   }
}

/// What a move's type does to a defender.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeEffect {
   /// The kind of the decisive tier, when one decides.
   pub decisive: Option<String>,
   /// That tier.
   pub tier: Option<i64>,
   /// The sum of the tiers' exponents.
   pub exponent: i64,
   /// The factor, 256 for x1.
   pub factor: i64,
   /// The factor of each of the defender's types.
   pub factors: Vec<i64>,
}

/// What a move's type does to a defender with some types.
pub fn type_effect(chart: &Json, type_count: i64, move_type: i64, defender: &[i64]) -> TypeEffect {
   let mut effect = TypeEffect {
      decisive: None,
      tier: None,
      exponent: 0,
      factor: Q8_ONE,
      factors: Vec::new(),
   };

   if !(0..type_count).contains(&move_type) {
      return effect;
   }

   let matchups = chart.entries("matchups");
   let tiers = chart.entries("tiers");

   for own in defender.iter().filter(|own| (0..type_count).contains(*own)) {
      let matchup = matchups.get((move_type * type_count + own) as usize);
      let index = matchup.and_then(Json::as_integer).unwrap_or_default();
      let Some(tier) = tiers.get(index as usize) else {
         continue;
      };

      if !is_scale(tier) {
         return TypeEffect {
            decisive: tier.text("kind").map(str::to_string),
            tier: Some(index),
            exponent: 0,
            factor: Q8_ONE,
            factors: Vec::new(),
         };
      }

      let factor = number(tier, "q8");
      effect.exponent += number(tier, "exp");
      effect.factor = U16_MAX.min((effect.factor * factor) >> Q8_SHIFT);
      effect.factors.push(factor);
   }

   if chart.text("combine") == Some(EXPONENT_MODE) {
      effect.factor = power_of_two(Q8_ONE, effect.exponent);
   }

   effect
}

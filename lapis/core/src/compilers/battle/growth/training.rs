//! What creatures gain from the foes they defeat.

use super::GrowthSource;
use crate::compilers::battle::common::{
   NONE8, U16_MAX, check_keys, integer_or, joined, name_of, names_of, number, part,
};
use crate::error::Outcome;
use crate::json::{Json, repr, repr_text};
use crate::refuse;

/// What the formula of a training gain is given.
pub const GAIN_ARGUMENTS: [&str; 4] = ["yield", "value", "total", "level"];

/// Highest training value.
pub const MAX_TRAINING: i64 = 0xFF;

/// The role training values are in.
pub(super) const TRAINING_ROLE: &str = "stat_training";

/// The keys of the training rules.
const TRAINING_KEYS: [&str; 5] = ["gain", "stat_cap", "total_cap", "yields", "point"];

/// The species field each stat's gain comes from, and the highest value of one.
fn compile_yields(source: &Json, stats: &[Json], fields: &[Json], at: &str) -> Outcome<(Vec<i64>, i64)> {
   let mut yields = vec![NONE8; stats.len()];
   let mut highest = 0;
   let empty = Json::Object(Default::default());
   let given = source.get("yields").unwrap_or(&empty);
   let Some(given) = given.as_object() else {
      refuse!("{at}.yields: {{stat: species field}}");
   };

   for (stat, field) in given {
      let Some(index) = stats.iter().position(|own| name_of(own) == stat) else {
         refuse!("{at}.yields.{stat}: not a stat ({})", names_of(stats).join(", "));
      };
      let found = fields
         .iter()
         .position(|own| Some(name_of(own)) == field.as_text());
      let Some(found) = found else {
         refuse!(
            "{at}.yields.{stat}: {} is not a species field ({}; species_fields)",
            repr(field),
            joined(names_of(fields), "none declared")
         );
      };
      yields[index] = found as i64;
      highest = highest.max(number(&fields[found], "max"));
   }

   Ok((yields, highest))
}

/// Compiles the training rules; `null` when there are none.
pub fn compile_training(source: Option<&Json>, scope: &GrowthSource<'_>, at: &str) -> Outcome<Json> {
   let Some(source) = source.filter(|source| !source.is_null()) else {
      return Ok(Json::Null);
   };
   let at = format!("{at}: training");
   check_keys(source, &TRAINING_KEYS, &at)?;
   let (layout, stats, ruleset_at) = (scope.layout, scope.stats, scope.ruleset_name);

   if layout.role(TRAINING_ROLE).is_none() {
      refuse!("{at}: training values live in the stat_training role, which the layout does not hold");
   }

   let highest = layout.highest_value(TRAINING_ROLE).min(MAX_TRAINING);
   let stat_cap = integer_or(
      source,
      "stat_cap",
      highest,
      (0, highest),
      &format!("{at}.stat_cap"),
   )?;
   let all = (stat_cap * stats.len() as i64).min(U16_MAX);
   let total_cap = integer_or(source, "total_cap", all, (0, U16_MAX), &format!("{at}.total_cap"))?;
   let formulas = scope.ruleset.named_formulas();
   let Some(formula) = source.text("gain").and_then(|name| formulas.get(name)) else {
      refuse!(
         "{at}.gain: names a formula of {ruleset_at} with \"args\" ({}); its named formulas: {}",
         GAIN_ARGUMENTS.join(", "),
         joined(formulas.keys(), "none")
      );
   };
   let gain = &formula.name;

   if formula.inputs.len() != GAIN_ARGUMENTS.len() {
      refuse!(
         "{ruleset_at}: {gain} takes {} args; the training gain takes ({})",
         formula.inputs.len(),
         GAIN_ARGUMENTS.join(", ")
      );
   }

   let (yields, highest_yield) = compile_yields(source, stats, scope.species_fields, &at)?;
   let level_max = number(scope.rules, "level_max");
   let needed = [(0, highest_yield), (0, stat_cap), (0, total_cap), (1, level_max)];

   for ((input, argument), (low, high)) in formula.inputs.iter().zip(GAIN_ARGUMENTS).zip(needed) {
      let have = formula.ranges[input];

      if have.0 > low || have.1 < high {
         refuse!(
            "{ruleset_at}: {gain} (training gain): input {} ({argument}) must cover [{low}, {high}] (the engine passes \
             values in that range); it declares [{}, {}]",
            repr_text(input),
            have.0,
            have.1
         );
      }
   }

   if formula.range.0 < -MAX_TRAINING || formula.range.1 > MAX_TRAINING {
      refuse!(
         "{ruleset_at}: {gain} (training gain): range must lie within [{}, {MAX_TRAINING}]",
         -MAX_TRAINING
      );
   }

   let point = part(source, "point");
   let points = &scope.ruleset.points;
   let is_known = point.as_text().is_some_and(|name| points.contains_key(name));

   if !point.is_null() && !is_known {
      refuse!(
         "{at}.point: names a point of {ruleset_at} ({}), got {}",
         joined(points.keys(), "none declared"),
         repr(point)
      );
   }

   Ok(Json::object([
      ("gain", gain.as_str().into()),
      ("stat_cap", stat_cap.into()),
      ("total_cap", total_cap.into()),
      ("yields", Json::array(yields)),
      ("point", point.clone()),
   ]))
}

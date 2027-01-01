//! Reads a ruleset manifest: checks it and compiles every formula, and parses its points and pipelines.

use std::rc::Rc;

use indexmap::IndexMap;

use super::contract::{
   BATTLE_CONSTANTS, DefaultStep, FIRST_GROWN_LEVEL, FORMULA_SLOTS, GROWTH_INPUTS, HELPERS, HOLDER_SOURCES,
   HOLDERS, INT32, MAX_POINT_SOURCES, MAX_POINTS, OPTIONAL_PIPELINES, PIPELINES, POINT_SOURCES,
   PipelineContract, RETIRED_SLOTS, SCHEMA, STAT_INPUTS, is_function, is_helper, is_slot,
};
use super::expression::{Names, parse, parse_text};
use super::intervals::interval;
use super::{Constants, Formula, Pipeline, Point, Range, Ranges, Ruleset, Step, StepKind, clamp, evaluate};
use crate::compilers::manifests::shown;
use crate::error::{Outcome, StudioError};
use crate::json::{Json, JsonObject, repr_text};
use crate::refuse;

/// Whether every character of a name is one of the kinds named, and the first starts one.
fn is_identifier(name: &str, starts: fn(char) -> bool, letters: fn(char) -> bool) -> bool {
   let continues = |c: char| letters(c) || c.is_ascii_digit() || c == '_';
   name.starts_with(starts) && name.chars().all(continues)
}

/// Whether a name can be a formula's, a stat's, a point's or a variable's: a lower-case identifier.
pub fn is_formula_name(name: &str) -> bool {
   let lower = |c: char| c.is_ascii_lowercase();
   is_identifier(name, lower, lower)
}

/// Whether a name can be a constant's: an upper-case identifier.
pub fn is_constant_name(name: &str) -> bool {
   let upper = |c: char| c.is_ascii_uppercase();
   is_identifier(name, upper, upper)
}

/// Whether a name can be an input's: an identifier.
pub fn is_input_name(name: &str) -> bool {
   let letter = |c: char| c.is_ascii_alphabetic();
   is_identifier(name, |c| c.is_ascii_alphabetic() || c == '_', letter)
}

/// The names of an object's keys that are not known, sorted.
fn unknown_keys(entries: &JsonObject, known: &[&str]) -> Vec<String> {
   let mut unknown: Vec<String> = entries
      .keys()
      .filter(|key| !known.contains(&key.as_str()))
      .cloned()
      .collect();
   unknown.sort_unstable();
   unknown
}

/// A whole number; one too large for 64 bits counts as the largest (or smallest).
fn whole(value: &Json) -> Option<i64> {
   match value {
      Json::BigInteger(digits) if digits.starts_with('-') => Some(i64::MIN),
      Json::BigInteger(_) => Some(i64::MAX),
      other => other.as_integer(),
   }
}

/// A `[lowest, highest]` range whose bounds are whole numbers or names of constants.
pub fn check_range(range: Option<&Json>, constants: &Constants, at: &str) -> Outcome<Range> {
   let found = read_range(range, constants, at)?;

   if found.0 > found.1 {
      refuse!("{at}: range must be [lo, hi] with lo <= hi");
   }

   inside_int32(found, at)
}

/// The two bounds of a range, in any order.
fn read_range(range: Option<&Json>, constants: &Constants, at: &str) -> Outcome<Range> {
   let Some([low, high]) = range.and_then(Json::as_array).map(Vec::as_slice) else {
      refuse!("{at}: range must be [lo, hi]");
   };
   let bound = |value: &Json| {
      let named = value.as_text().and_then(|name| constants.get(name).copied());
      named.or_else(|| whole(value)).ok_or_else(|| {
         StudioError::new(format!(
            "{at}: range bounds are integers or constant names ({})",
            shown(Some(value))
         ))
      })
   };
   Ok((bound(low)?, bound(high)?))
}

fn inside_int32(range: Range, at: &str) -> Outcome<Range> {
   if range.0 < INT32.0 || range.1 > INT32.1 {
      refuse!("{at}: range outside int32");
   }

   Ok(range)
}

/// A range that may name the battle's constants, whose values are not known yet.
fn check_unbound_range(range: Option<&Json>, constants: &Constants, at: &str) -> Outcome<()> {
   inside_int32(read_range(range, constants, at)?, at).map(|_| ())
}

/// What the formulas of a ruleset share.
struct Shared<'a> {
   constants: &'a Rc<Constants>,
   ranges: &'a Ranges,
}

/// Parses and checks a formula.
fn compile_formula(
   name: &str,
   spec: &Json,
   inputs: &[String],
   shared: &Shared<'_>,
   at: &str,
) -> Outcome<Rc<Formula>> {
   let known = spec
      .as_object()
      .is_some_and(|entries| unknown_keys(entries, &["expr", "range", "args"]).is_empty());

   if !known || !spec.has("expr") || !spec.has("range") {
      refuse!("{at}: a formula is {{\"expr\": text, \"range\": [lo, hi]}}");
   }

   let range = check_range(spec.get("range"), &Constants::new(), at)?;

   for input in inputs {
      if !shared.ranges.contains_key(input) {
         refuse!("{at}: input {} needs a range in \"inputs\"", repr_text(input));
      }
   }

   let names = Names {
      inputs,
      constants: shared.constants,
      functions: &[],
   };
   let tree = parse(spec.get("expr"), names, at)?;
   let bounds = interval(&tree, shared.ranges, shared.constants, at, None)?;
   Ok(Rc::new(Formula {
      name: name.to_string(),
      inputs: inputs.to_vec(),
      tree,
      text: spec.text("expr").unwrap_or_default().to_string(),
      range,
      bounds,
      clamp_active: bounds.0 < range.0 || bounds.1 > range.1,
      ranges: inputs
         .iter()
         .map(|input| (input.clone(), shared.ranges[input]))
         .collect(),
      constants: shared.constants.clone(),
   }))
}

/// A point's source by its full name; "passive" alone means the holder's.
fn resolve_source(source: &Json, holder: &str, at: &str) -> Outcome<String> {
   let given = source.as_text().unwrap_or_default();
   let full = if HOLDER_SOURCES.contains(&given) {
      let side = if holder == "target" { "target" } else { "user" };
      format!("{side}.{given}")
   } else {
      given.to_string()
   };

   if !POINT_SOURCES.contains(&full.as_str()) {
      refuse!(
         "{at}: unknown source {} (sources: {}; {} mean the holder's)",
         shown(Some(source)),
         POINT_SOURCES.join(", "),
         HOLDER_SOURCES.join(", ")
      );
   }

   Ok(full)
}

/// Reads the points section.
fn compile_points(specs: Option<&Json>, constants: &Constants, at: &str) -> Outcome<IndexMap<String, Point>> {
   let mut points = IndexMap::new();
   let Some(specs) = specs else {
      return Ok(points);
   };
   let Some(entries) = specs.as_object() else {
      refuse!("{at}: points must be an object {{name: point}}");
   };

   if entries.len() > MAX_POINTS {
      refuse!("{at}: at most {MAX_POINTS} points");
   }

   for (name, spec) in entries {
      let place = format!("{at}.{name}");

      if !is_formula_name(name) {
         refuse!("{place}: a point name is a lower-case identifier");
      }

      let known = spec
         .as_object()
         .is_some_and(|entries| unknown_keys(entries, &["holder", "sources", "range", "combine"]).is_empty());

      if !known || !spec.has("range") {
         refuse!("{place}: a point is {{\"holder\", \"sources\": [...], \"range\": [lo, hi]}}");
      }

      if spec.has("combine") {
         refuse!("{place}: \"combine\" is reserved (points combine sequentially)");
      }

      let holder = match spec.get("holder") {
         None => "user",
         Some(value) => value.as_text().unwrap_or_default(),
      };

      if !HOLDERS.contains(&holder) {
         refuse!("{place}: holder must be one of {}", HOLDERS.join(", "));
      }

      let sources = match spec.get("sources") {
         None => &[],
         Some(Json::Array(sources)) if sources.len() <= MAX_POINT_SOURCES => sources.as_slice(),
         Some(_) => refuse!("{place}: sources must be a list of at most {MAX_POINT_SOURCES}"),
      };
      let resolved = sources
         .iter()
         .map(|source| resolve_source(source, holder, &format!("{place}.sources")))
         .collect::<Outcome<Vec<String>>>()?;

      if has_repeats(&resolved) {
         refuse!("{place}: a source is listed twice");
      }

      check_unbound_range(spec.get("range"), constants, &format!("{place}.range"))?;
      points.insert(
         name.clone(),
         Point {
            id: points.len(),
            holder: holder.to_string(),
            sources: resolved,
            range_spec: spec.get("range").cloned().unwrap_or_default(),
            range: (0, 0),
         },
      );
   }

   Ok(points)
}

/// Whether a list names something twice.
fn has_repeats(names: &[String]) -> bool {
   names
      .iter()
      .enumerate()
      .any(|(index, name)| names[..index].contains(name))
}

/// What the steps of a pipeline may name.
struct StepScope<'a> {
   constants: &'a Constants,
   points: &'a IndexMap<String, Point>,
   functions: &'a [(String, usize)],
}

/// The kinds of step, with the keys each has besides its own.
const STEP_KINDS: [(StepKind, &[&str]); 3] = [
   (StepKind::Let, &["let", "expr", "range"]),
   (StepKind::Point, &["point", "on"]),
   (StepKind::Roll, &["roll", "span"]),
];

/// Reads the pipelines section.
fn compile_pipelines(
   specs: Option<&Json>,
   scope: &StepScope<'_>,
   at: &str,
) -> Outcome<IndexMap<String, Pipeline>> {
   let none = JsonObject::new();
   let entries = match specs {
      None => &none,
      Some(Json::Object(entries)) => entries,
      Some(_) => refuse!("{at}: pipelines must be an object {{name: [steps]}}"),
   };
   let known = PIPELINES.map(|contract| contract.name);
   let unknown = unknown_keys(entries, &known);

   if !unknown.is_empty() {
      refuse!(
         "{at}: unknown pipeline(s) {} (pipelines: {})",
         unknown.join(", "),
         known.join(", ")
      );
   }

   let optional = |name: &str| OPTIONAL_PIPELINES.iter().find(|(own, _)| *own == name);
   let missing: Vec<&str> = known
      .into_iter()
      .filter(|name| !entries.contains_key(*name) && optional(name).is_none())
      .collect();

   if !missing.is_empty() {
      refuse!("{at}: missing pipeline(s) {}", missing.join(", "));
   }

   let mut pipelines = IndexMap::new();

   for contract in &PIPELINES {
      let place = format!("{at}.{}", contract.name);
      let steps = match (entries.get(contract.name), optional(contract.name)) {
         (Some(Json::Array(steps)), _) => steps.clone(),
         (None, Some((_, steps))) => steps.iter().map(default_step).collect(),
         _ => refuse!("{place}: a pipeline is a list of steps"),
      };
      pipelines.insert(
         contract.name.to_string(),
         compile_pipeline(contract, &steps, scope, &place)?,
      );
   }

   Ok(pipelines)
}

/// A step of a pipeline the ruleset leaves out, as a manifest writes it.
pub fn default_step(step: &DefaultStep) -> Json {
   let (key, name, expression, range) = *step;
   let text = if key == StepKind::Let.key() {
      "expr"
   } else {
      "span"
   };
   let mut written = Json::object([(key, name.into()), (text, expression.into())]);

   if let Some((low, high)) = range {
      written.set("range", Json::array([low, high]));
   }

   written
}

fn compile_pipeline(
   contract: &PipelineContract,
   steps: &[Json],
   scope: &StepScope<'_>,
   at: &str,
) -> Outcome<Pipeline> {
   let inputs: Vec<String> = contract.inputs.iter().map(|name| name.to_string()).collect();
   let mut known = inputs.clone();
   let mut parsed = Vec::new();

   for (index, step) in steps.iter().enumerate() {
      parsed.push(compile_step(
         contract,
         step,
         &inputs,
         &mut known,
         scope,
         &format!("{at}[{index}]"),
      )?);
   }

   for (output, _) in contract.outputs {
      let is_set = known[inputs.len()..].iter().any(|name| name == output);

      if !is_set {
         refuse!("{at}: needs a step that sets the output {}", repr_text(output));
      }
   }

   Ok(Pipeline {
      steps: parsed,
      inputs,
      outputs: contract
         .outputs
         .iter()
         .map(|(name, _)| name.to_string())
         .collect(),
      ranges: Ranges::new(),
   })
}

fn compile_step(
   contract: &PipelineContract,
   step: &Json,
   inputs: &[String],
   known: &mut Vec<String>,
   scope: &StepScope<'_>,
   at: &str,
) -> Outcome<Step> {
   let kinds: Vec<_> = STEP_KINDS
      .iter()
      .filter(|(kind, _)| step.has(kind.key()))
      .collect();
   let ([(kind, allowed)], Some(entries)) = (kinds.as_slice(), step.as_object()) else {
      refuse!(
         "{at}: a step is {{\"let\", \"expr\", \"range\"}}, {{\"point\", \"on\"}} or {{\"roll\", \"span\"}}"
      );
   };
   let unknown = unknown_keys(entries, allowed);

   if !unknown.is_empty() {
      refuse!("{at}: unknown key(s) {}", unknown.join(", "));
   }

   let mut compiled = Step {
      kind: *kind,
      variable: String::new(),
      point: None,
      expression: None,
      range_spec: None,
      range: None,
      analysed: None,
      clamp_active: None,
      bounds: (0, 0),
   };

   if *kind == StepKind::Point {
      if contract.no_points {
         refuse!(
            "{at}: {} runs out of battle (on the lead): it has no point steps",
            contract.name
         );
      }

      let point = step.text("point").unwrap_or_default();

      if !scope.points.contains_key(point) {
         refuse!("{at}: unknown point {}", shown(step.get("point")));
      }

      let variable = step.text("on").unwrap_or_default();

      if !known[inputs.len()..].iter().any(|name| name == variable) {
         refuse!("{at}: \"on\" names a variable set by an earlier let or roll (not an input)");
      }

      compiled.point = Some(point.to_string());
      compiled.variable = variable.to_string();
      return Ok(compiled);
   }

   let Some(variable) = step.text(kind.key()).filter(|name| is_formula_name(name)) else {
      refuse!("{at}: a variable name is a lower-case identifier");
   };

   if inputs.iter().any(|name| name == variable) {
      refuse!("{at}: {} is an input of the pipeline", repr_text(variable));
   }

   let text = step.get(if *kind == StepKind::Let { "expr" } else { "span" });
   let names = Names {
      inputs: known,
      constants: scope.constants,
      functions: scope.functions,
   };
   let tree = parse(text, names, at)?;
   compiled.expression = Some((tree, text.and_then(Json::as_text).unwrap_or_default().to_string()));
   compiled.variable = variable.to_string();

   if step.has("range") {
      check_unbound_range(step.get("range"), scope.constants, &format!("{at}.range"))?;
      compiled.range_spec = step.get("range").cloned();
   }

   if !known.iter().any(|name| name == variable) {
      known.push(variable.to_string());
   }

   Ok(compiled)
}

/// Reads the constants.
fn read_constants(data: &Json, at: &str) -> Outcome<Constants> {
   let mut constants = Constants::new();

   for (name, value) in data
      .get("constants")
      .and_then(Json::as_object)
      .into_iter()
      .flatten()
   {
      if !is_constant_name(name) {
         refuse!("{at}: constant names are upper case ({})", repr_text(name));
      }

      if BATTLE_CONSTANTS.iter().any(|(own, _)| own == name) {
         refuse!("{at}: constant {name} comes from the battle rules");
      }

      match value.as_integer() {
         Some(number) if (INT32.0..=INT32.1).contains(&number) => constants.insert(name.clone(), number),
         _ => refuse!("{at}: constant {name} must be an int32"),
      };
   }

   Ok(constants)
}

/// Reads the inputs' ranges.
fn read_inputs(data: &Json, at: &str) -> Outcome<Ranges> {
   let mut ranges = Ranges::new();

   for (name, value) in data.get("inputs").and_then(Json::as_object).into_iter().flatten() {
      if !is_input_name(name) {
         refuse!(
            "{at}: input {}: must be an identifier (letters, digits, _)",
            repr_text(name)
         );
      }

      let bound = |value: &Json| whole(value).or(value.as_bool().map(i64::from));
      let bounds: Option<Vec<_>> = value.as_array().map(|bounds| bounds.iter().map(bound).collect());

      match bounds.as_deref() {
         Some([Some(low), Some(high)]) if low <= high => ranges.insert(name.clone(), (*low, *high)),
         _ => refuse!("{at}: input {name}: range must be [lo, hi]"),
      };
   }

   Ok(ranges)
}

/// Compiles the formulas: the engine's slots, then the named ones.
fn compile_formulas(
   formulas: &JsonObject,
   shared: &Shared<'_>,
   at: &str,
) -> Outcome<IndexMap<String, Rc<Formula>>> {
   for (slot, why) in RETIRED_SLOTS {
      if formulas.get(slot).is_some_and(|formula| !formula.has("args")) {
         refuse!("{at}: {why}");
      }
   }

   let slots = FORMULA_SLOTS.map(|(slot, _)| slot);
   let mut unknown: Vec<&str> = formulas
      .iter()
      .filter(|(name, formula)| !is_slot(name) && !formula.has("args"))
      .map(|(name, _)| name.as_str())
      .collect();
   unknown.sort_unstable();

   if !unknown.is_empty() {
      refuse!(
         "{at}: unknown formula slot(s) {} (slots: {}; a named formula declares \"args\")",
         unknown.join(", "),
         slots.join(", ")
      );
   }

   let missing: Vec<&str> = slots
      .into_iter()
      .filter(|slot| !formulas.contains_key(*slot))
      .collect();

   if !missing.is_empty() {
      refuse!("{at}: missing formula(s) {}", missing.join(", "));
   }

   let mut compiled = IndexMap::new();

   for (slot, inputs) in FORMULA_SLOTS {
      let inputs: Vec<String> = inputs.iter().map(|name| name.to_string()).collect();
      compiled.insert(
         slot.to_string(),
         compile_formula(slot, &formulas[slot], &inputs, shared, &format!("{at}: {slot}"))?,
      );
   }

   for (name, spec) in formulas {
      if is_slot(name) {
         if spec.has("args") {
            refuse!("{at}: {name}: a slot's inputs are fixed (no \"args\")");
         }

         continue;
      }

      let place = format!("{at}: {name}");

      if !is_formula_name(name) || is_function(name) || is_helper(name) {
         refuse!("{place}: a named formula is a lower-case identifier that is not a function name");
      }

      let inputs: Option<Vec<String>> = spec.list("args").and_then(|names| {
         names
            .iter()
            .map(|name| name.as_text().map(str::to_string))
            .collect()
      });

      match inputs {
         Some(inputs) if !has_repeats(&inputs) => compiled.insert(
            name.clone(),
            compile_formula(name, spec, &inputs, shared, &place)?,
         ),
         _ => refuse!("{place}: args must be a list of distinct input names"),
      };
   }

   Ok(compiled)
}

/// Compiles the formulas of the stats.
fn compile_stat_formulas(
   specs: Option<&Json>,
   shared: &Shared<'_>,
   at: &str,
) -> Outcome<IndexMap<String, Rc<Formula>>> {
   let mut compiled = IndexMap::new();
   let Some(specs) = specs else {
      return Ok(compiled);
   };
   let Some(entries) = specs.as_object() else {
      refuse!("{at}: stat_formulas must be an object {{name: formula}}");
   };
   let inputs = STAT_INPUTS.map(str::to_string);

   for (name, spec) in entries {
      if !is_formula_name(name) || is_slot(name) {
         refuse!(
            "{at}: stat formula {}: a lower-case identifier that is not a slot name",
            repr_text(name)
         );
      }

      let place = format!("{at}: stat_formulas.{name}");
      compiled.insert(
         name.clone(),
         compile_formula(name, spec, &inputs, shared, &place)?,
      );
   }

   Ok(compiled)
}

/// A key's value, or nothing when it holds what Python counts as empty.
fn filled<'a>(data: &'a Json, key: &str) -> Option<&'a Json> {
   data.get(key).filter(|value| match value {
      Json::Null | Json::Bool(false) | Json::Integer(0) => false,
      Json::Text(text) => !text.is_empty(),
      Json::Array(values) => !values.is_empty(),
      Json::Object(entries) => !entries.is_empty(),
      _ => true,
   })
}

/// Checks a ruleset manifest (without editor data) and compiles its formulas. [`super::bind`] analyses its points
/// and pipelines against a battle.
pub fn load(data: &Json, at: &str) -> Outcome<Ruleset> {
   const KEYS: [&str; 8] = [
      "schema",
      "id",
      "constants",
      "inputs",
      "formulas",
      "stat_formulas",
      "points",
      "pipelines",
   ];
   let Some(entries) = data.as_object() else {
      refuse!("{at}: must be an object");
   };
   let unknown = unknown_keys(entries, &KEYS);

   if !unknown.is_empty() {
      refuse!("{at}: unknown key(s) {}", unknown.join(", "));
   }

   if data.text("schema") != Some(SCHEMA) {
      refuse!("{at}: schema must be {SCHEMA}");
   }

   let constants = Rc::new(read_constants(data, at)?);
   let ranges = read_inputs(data, at)?;
   let shared = Shared {
      constants: &constants,
      ranges: &ranges,
   };
   let none = JsonObject::new();
   let given = data.get("formulas").and_then(Json::as_object).unwrap_or(&none);
   let formulas = compile_formulas(given, &shared, at)?;
   let stat_formulas = compile_stat_formulas(filled(data, "stat_formulas"), &shared, at)?;

   // Points and pipelines see the battle's constants too; their values come when it is bound.
   let mut names = (*constants).clone();
   names.extend(BATTLE_CONSTANTS.map(|(name, _)| (name.to_string(), 0)));
   let points = compile_points(filled(data, "points"), &names, &format!("{at}: points"))?;
   let helpers = HELPERS.map(|(name, count)| (name.to_string(), count));
   let named = formulas
      .iter()
      .filter(|(name, _)| !is_slot(name))
      .map(|(name, formula)| (name.clone(), formula.inputs.len()));
   let functions: Vec<(String, usize)> = helpers.into_iter().chain(named).collect();
   let scope = StepScope {
      constants: &names,
      points: &points,
      functions: &functions,
   };
   let pipelines = compile_pipelines(filled(data, "pipelines"), &scope, &format!("{at}: pipelines"))?;
   Ok(Ruleset {
      constants,
      inputs: ranges,
      formulas,
      stat_formulas,
      points,
      pipelines,
   })
}

/// The experience of every level: an expression in `n`, inside a range and never falling. The first entry is
/// unused, and level 1 starts with none.
pub fn growth_table(
   text: Option<&Json>,
   constants: &Constants,
   levels: i64,
   at: &str,
   range: Range,
) -> Outcome<Vec<i64>> {
   let inputs = GROWTH_INPUTS.map(str::to_string);
   let [level] = &inputs;
   let names = Names {
      inputs: &inputs,
      constants,
      functions: &[],
   };
   let tree = match text.and_then(Json::as_text) {
      Some(text) => parse_text(text, names, at)?,
      None => parse(text, names, at)?,
   };
   let ranges = Ranges::from([(level.clone(), (1, levels))]);
   interval(&tree, &ranges, constants, at, None)?;
   let mut table = vec![0, 0];

   for n in FIRST_GROWN_LEVEL..=levels {
      let value = evaluate(&tree, &[(level.clone(), n)].into(), constants, None)?;
      let before = table.last().copied().unwrap_or_default();
      table.push(clamp(value, range).max(before));
   }

   Ok(table)
}

//! Runs a list of calls to the battle compilers and prints what each gives, to compare them with the engine's.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use studio_core::battle::expressions::{self, ExpressionNames};
use studio_core::compilers::CodePage;
use studio_core::compilers::battle::pipelines::PointEntry;
use studio_core::compilers::battle::{CompileOptions, CompiledBattle, compile_battle};
use studio_core::compilers::effects::{
   self, PureHandler, PureRead, PureStatement, PureValue, SourceError, Unit,
};
use studio_core::compilers::ruleset::{
   self, BoundRuleset, Expression, Formula, Point, Range, Ranges, Roll, Ruleset, Step,
};
use studio_core::compilers::sequence::{SequenceLimits, compile_sequence};
use studio_core::compilers::text_encoder::default_page;
use studio_core::json::{self, Json};
use studio_core::{Outcome, StudioError, refuse};

/// Runs the calls of a file, one line of output each.
pub fn run(file: &str) -> Outcome<bool> {
   let text = std::fs::read_to_string(file).map_err(|e| StudioError::new(format!("{file}: {e}")))?;
   let calls = json::parse(&text)?;

   for call in calls.as_array().into_iter().flatten() {
      let line = match one(call) {
         Ok(result) => Json::object([("ok", result)]),
         Err(problem) => Json::object([("error", problem.message().into())]),
      };
      println!("{}", json::format_flat(&line));
   }

   Ok(true)
}

fn one(call: &Json) -> Outcome<Json> {
   let part = |key: &str| call.get(key).unwrap_or(&Json::Null);

   match call.text("call").unwrap_or_default() {
      "effects" => effect_unit(call),
      "ruleset" => one_ruleset(part("data"), call.entries("runs")),
      "battle" => battle(call),
      "sequence" => {
         Ok(compile_sequence(part("data"), SequenceLimits::default(), &*default_page()?)?.to_json())
      }
      "expression" => Ok(expression_parts(call)),
      other => refuse!("no call {other}"),
   }
}

/// The parts of an expression and what is wrong with it, with some names or without any.
fn expression_parts(call: &Json) -> Json {
   let words = |key: &str| call.entries(key).iter().map(json::plain).collect::<Vec<_>>();
   let functions = call
      .get("functions")
      .and_then(Json::as_object)
      .into_iter()
      .flatten();
   let functions =
      functions.filter_map(|(name, count)| Some((name.clone(), usize::try_from(count.as_integer()?).ok()?)));
   let names = ExpressionNames {
      inputs: words("inputs"),
      constants: words("constants"),
      functions: functions.collect(),
   };
   let text = call.text("text").unwrap_or_default();
   let shown = |names: Option<&ExpressionNames>| {
      let part = |part: expressions::Part| {
         let (start, end) = (part.range.start, part.range.end);
         let places = [start, end].map(|at| text[..at].chars().count());
         Json::Array(vec![
            places[0].into(),
            places[1].into(),
            format!("{:?}", part.kind).into(),
         ])
      };
      Json::Array(expressions::parts(text, names).into_iter().map(part).collect())
   };
   Json::object([
      ("parts", shown(Some(&names))),
      ("bare", shown(None)),
      ("problem", names.problem(text).map_or(Json::Null, Json::from)),
      ("unknown", Json::array(names.unknown_in(text))),
      ("words", Json::array(names.completion_words())),
   ])
}

/// A battle with unsaved data in the place of some files.
fn battle(call: &Json) -> Outcome<Json> {
   let path = Path::new(call.text("path").unwrap_or_default());
   let sources: HashMap<PathBuf, &Json> = call
      .get("sources")
      .and_then(Json::as_object)
      .into_iter()
      .flatten()
      .map(|(path, data)| (PathBuf::from(path), data))
      .collect();
   let page = match call.text("page") {
      Some(page) => Rc::new(CodePage::load(Path::new(page))?),
      None => default_page()?,
   };
   let options = CompileOptions {
      sources: &sources,
      page,
      platform: call.text("platform"),
      scripts: call.text("scripts").map(Path::new),
   };
   let mut files = Vec::new();
   let compiled = compile_battle(path, &options, &mut files)?;
   let mut shown = battle_shown(&compiled);
   files.sort();
   files.dedup();
   shown.set(
      "files",
      Json::array(files.iter().map(|file| file.display().to_string())),
   );
   Ok(shown)
}

fn point_entry(entry: &PointEntry) -> Json {
   Json::object([
      ("label", entry.label.as_str().into()),
      ("point", entry.point.as_str().into()),
      ("ir", pure_handler(&entry.handler)),
   ])
}

fn numbers(values: &[i64]) -> Json {
   Json::array(values.iter().copied())
}

/// A compiled battle with the names the engine's compiler gives its sections.
fn battle_shown(of: &CompiledBattle) -> Json {
   let list = |records: &[Json]| Json::Array(records.to_vec());
   let texts = |names: &[String]| Json::array(names.iter().map(String::as_str));
   let mut rules = of.rules.clone();

   if let Some(progress) = rules.get_mut("progress") {
      progress.set("generation", of.generation.to_json());
   }

   Json::object([
      ("ruleset", ruleset_shown(&of.ruleset)),
      ("layout", of.layout.to_json()),
      ("stats", list(&of.stats)),
      ("stages", list(&of.stages)),
      (
         "stage_names",
         Json::array(
            of.stages
               .iter()
               .map(|stage| stage.get("label").cloned().unwrap_or_default()),
         ),
      ),
      ("resources", list(&of.resources)),
      ("resource_formulas", texts(&of.resource_formulas)),
      ("passive_slots", list(&of.passive_slots)),
      ("rules", rules),
      ("types", list(&of.types)),
      ("chart", of.chart.clone()),
      ("categories", list(&of.categories)),
      (
         "hit_categories",
         of.hit_categories.as_deref().map(numbers).unwrap_or_default(),
      ),
      ("statuses", list(&of.statuses)),
      ("weathers", list(&of.weathers)),
      ("volatiles", list(&of.volatiles)),
      ("side_conditions", list(&of.side_conditions)),
      ("field_conditions", list(&of.field_conditions)),
      ("move_flags", texts(&of.move_flags)),
      ("moves", list(&of.moves)),
      ("passives", list(&of.passives)),
      ("items", list(&of.items)),
      (
         "handlers",
         Json::array(of.handlers.iter().map(|handler| handler.to_json())),
      ),
      (
         "point_handlers",
         Json::array(of.point_handlers.iter().map(point_entry)),
      ),
      ("traits", list(&of.traits)),
      (
         "growth",
         Json::array(of.growth.iter().map(|levels| numbers(levels))),
      ),
      ("growth_names", texts(&of.growth_names)),
      ("species", list(&of.species)),
      ("species_fields", list(&of.species_fields)),
      ("formats", list(&of.formats)),
      ("presenters", list(&of.presenters)),
      ("parties", list(&of.parties)),
      ("messages", of.messages.clone()),
      ("terms", of.terms.clone()),
      ("pipelines", ruleset_shown(&of.pipelines.ruleset)),
      ("effects", of.effects.bank.listing().into()),
      ("texts", list(&of.texts)),
      ("platform", of.platform.as_str().into()),
      ("names", of.names.clone()),
      ("inventory", of.inventory.clone()),
      ("ai", of.ai.clone()),
      ("delayed_hits", list(&of.delayed_hits)),
      ("recruit", of.recruit.clone()),
      ("storage", of.storage.clone()),
      ("transform", of.transform.to_json()),
      ("weather_suppress_tags", of.weather_suppress_tags.into()),
      ("field", of.field.to_json()),
      ("combine", of.combine.to_json()),
      ("calls", of.calls.clone()),
      ("unowned_items", of.unowned_items.clone()),
      ("battle_context", of.battle_context.clone()),
   ])
}

fn effect_unit(call: &Json) -> Outcome<Json> {
   let sources: Vec<(String, String)> = call
      .entries("sources")
      .iter()
      .filter_map(|source| match source.as_array()?.as_slice() {
         [file, text] => Some((file.as_text()?.to_string(), text.as_text()?.to_string())),
         _ => None,
      })
      .collect();
   let unit = Unit::new(&sources, call.get("structure").unwrap_or(&Json::Null), true)?;
   let shown: Vec<Json> = unit
      .sources
      .iter()
      .map(|(_, tree)| {
         let text = effects::format(tree).map_err(SourceError::into_refusal)?;
         let again = effects::parse(&text, "again").and_then(|tree| effects::format(&tree));
         let again = again.map_err(SourceError::into_refusal)?;
         Ok(Json::Array(vec![
            effects::to_json(tree).into(),
            text.into(),
            again.into(),
         ]))
      })
      .collect::<Outcome<_>>()?;
   let diagnostics = unit
      .diagnostics
      .iter()
      .map(|found| Json::array([found.code.to_string(), found.to_string()]));
   let bank = unit.bank.as_ref().map(|bank| {
      let points = bank
         .points
         .iter()
         .map(|point| Json::Array(vec![point.label.as_str().into(), pure_handler(&point.handler)]));
      Json::Array(vec![bank.listing().into(), Json::array(points)])
   });
   Ok(Json::Array(vec![
      Json::array(diagnostics),
      Json::Array(shown),
      bank.unwrap_or_default(),
   ]))
}

fn pure_handler(handler: &PureHandler) -> Json {
   let when = handler.when.as_ref().map(pure_value).unwrap_or_default();
   Json::Array(vec![when, Json::array(handler.body.iter().map(pure_statement))])
}

fn pure_statement(statement: &PureStatement) -> Json {
   let many = |statements: &[PureStatement]| Json::array(statements.iter().map(pure_statement));
   let parts = match statement {
      PureStatement::Let(name, value) => vec!["let".into(), name.as_str().into(), pure_value(value)],
      PureStatement::Set(name, value) => vec!["set".into(), name.as_str().into(), pure_value(value)],
      PureStatement::If(condition, then, other) => {
         vec!["if".into(), pure_value(condition), many(then), many(other)]
      }
      PureStatement::Modify(mode, value) => {
         vec!["modify".into(), (*mode).into(), pure_value(value)]
      }
      PureStatement::Return => vec!["return".into()],
   };
   Json::Array(parts)
}

fn pure_value(value: &PureValue) -> Json {
   let many = |values: &[PureValue]| Json::array(values.iter().map(pure_value));
   let read = |word: &str, read: &PureRead| {
      vec![
         word.into(),
         read.index.into(),
         read.subject.into(),
         read.argument.into(),
      ]
   };
   Json::Array(match value {
      PureValue::Constant(number) => vec!["const".into(), (*number).into()],
      PureValue::Local(name) => vec!["local".into(), name.as_str().into()],
      PureValue::Value => vec!["value".into()],
      PureValue::Get(what) => read("get", what),
      PureValue::Has(what) => read("has", what),
      PureValue::Operator(operator, values) => vec!["op".into(), (*operator).into(), many(values)],
      PureValue::Call(name, values) => vec!["call".into(), name.as_str().into(), many(values)],
   })
}

fn one_ruleset(data: &Json, runs: &[Json]) -> Outcome<Json> {
   let loaded = ruleset::load(data, "rules")?;
   let bound = ruleset::bind(&loaded, None, "rules")?;
   let ran = runs
      .iter()
      .map(|run| pipeline_run(&bound, run))
      .collect::<Outcome<Vec<_>>>()?;
   Ok(Json::Array(vec![
      ruleset_shown(&loaded),
      ruleset_shown(&bound.ruleset),
      Json::Array(ran),
   ]))
}

fn pipeline_run(bound: &BoundRuleset, run: &Json) -> Outcome<Json> {
   let inputs = run
      .get("inputs")
      .and_then(Json::as_object)
      .into_iter()
      .flatten()
      .filter_map(|(name, value)| Some((name.clone(), value.as_integer()?)))
      .collect();
   let ran = ruleset::run_pipeline(
      bound,
      run.text("pipeline").unwrap_or_default(),
      &inputs,
      None,
      Roll::Fixed(run.integer("roll").unwrap_or_default()),
      None,
   );

   Ok(match ran {
      Ok(ran) => Json::Object(
         ran.outputs
            .into_iter()
            .map(|(name, value)| (name, value.into()))
            .collect(),
      ),
      Err(problem) => problem.message().into(),
   })
}

fn range(range: Range) -> Json {
   Json::array([range.0, range.1])
}

fn ranges(ranges: &Ranges) -> Json {
   Json::Object(
      ranges
         .iter()
         .map(|(name, own)| (name.clone(), range(*own)))
         .collect(),
   )
}

fn formula(formula: &Formula) -> Json {
   Json::Array(vec![
      Json::array(formula.inputs.iter().cloned()),
      formula.text.as_str().into(),
      expression(&formula.tree),
      range(formula.range),
      range(formula.bounds),
      formula.clamp_active.into(),
      ranges(&formula.ranges),
   ])
}

fn point(point: &Point) -> Json {
   Json::Array(vec![
      point.id.into(),
      point.holder.as_str().into(),
      Json::array(point.sources.iter().cloned()),
      range(point.range),
   ])
}

fn step(step: &Step) -> Json {
   Json::Array(vec![
      step.kind.key().into(),
      step.variable.as_str().into(),
      step.point.clone().map(Json::from).unwrap_or_default(),
      step
         .expression
         .as_ref()
         .map(|(tree, _)| expression(tree))
         .unwrap_or_default(),
      step.range.map(range).unwrap_or_default(),
      step.analysed.map(range).unwrap_or_default(),
      step.clamp_active.map(Json::from).unwrap_or_default(),
      range(step.bounds),
   ])
}

fn expression(tree: &Expression) -> Json {
   Json::Array(match tree {
      Expression::Number(number) => vec!["num".into(), (*number).into()],
      Expression::HugeNumber(digits) => vec!["num".into(), Json::BigInteger(digits.clone())],
      Expression::Variable(name) => vec!["var".into(), name.as_str().into()],
      Expression::Constant(name) => vec!["const".into(), name.as_str().into()],
      Expression::Negate(a) => vec!["neg".into(), expression(a)],
      Expression::Not(a) => vec!["not".into(), expression(a)],
      Expression::Invert(a) => vec!["inv".into(), expression(a)],
      Expression::Binary(operator, a, b) => {
         vec!["bin".into(), (*operator).into(), expression(a), expression(b)]
      }
      Expression::Call(name, arguments) => vec![
         "call".into(),
         name.as_str().into(),
         Json::array(arguments.iter().map(expression)),
      ],
   })
}

fn formulas<'a>(list: impl Iterator<Item = (&'a String, &'a Rc<Formula>)>) -> Json {
   Json::Object(list.map(|(name, own)| (name.clone(), formula(own))).collect())
}

fn ruleset_shown(rules: &Ruleset) -> Json {
   let constants = rules
      .constants
      .iter()
      .map(|(name, value)| (name.clone(), (*value).into()))
      .collect();
   let pipelines = rules
      .pipelines
      .iter()
      .map(|(name, pipeline)| {
         let shown = Json::Array(vec![
            Json::array(pipeline.steps.iter().map(step)),
            Json::array(pipeline.inputs.iter().cloned()),
            Json::array(pipeline.outputs.iter().cloned()),
            ranges(&pipeline.ranges),
         ]);
         (name.clone(), shown)
      })
      .collect();
   Json::object([
      ("constants", Json::Object(constants)),
      ("inputs", ranges(&rules.inputs)),
      ("formulas", formulas(rules.formulas.iter())),
      ("stat_formulas", formulas(rules.stat_formulas.iter())),
      (
         "points",
         Json::Object(
            rules
               .points
               .iter()
               .map(|(name, own)| (name.clone(), point(own)))
               .collect(),
         ),
      ),
      ("pipelines", Json::Object(pipelines)),
   ])
}

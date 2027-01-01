//! Runs a list of calls to what the pages about effect logic use and prints what each gives, to compare it with the
//! Python editor's.

use std::path::Path;

use studio_core::battle::BattleProject;
use studio_core::battle::effect_catalog::{
   function_catalog, function_text, hook_catalog, language_words, reference_catalog,
};
use studio_core::battle::effect_edits::{
   FieldKind, delete_statement, expression_text, field_text, insert_statement_text, move_statement,
   move_statement_to, node_at, parse_expression, set_expression, set_field, statement_fields,
};
use studio_core::compilers::effects::TreePath;
use studio_core::json::{self, Json};
use studio_core::{Outcome, StudioError, refuse};

/// Runs the calls of a file, one line of output each.
pub fn run(file: &str) -> Outcome<bool> {
   let text = std::fs::read_to_string(file).map_err(|e| StudioError::new(format!("{file}: {e}")))?;

   for call in json::parse(&text)?.as_array().into_iter().flatten() {
      println!("{}", json::format_flat(&outcome(one(call))));
   }

   Ok(true)
}

fn outcome(result: Outcome<Json>) -> Json {
   match result {
      Ok(result) => Json::object([("ok", result)]),
      Err(problem) => Json::object([("error", problem.message().into())]),
   }
}

fn one(call: &Json) -> Outcome<Json> {
   let text = |key: &str| call.text(key).unwrap_or_default();
   let open = || BattleProject::open(Path::new(text("battle")), None);

   match text("call") {
      "json" => json::parse(text("text")),
      "language" => language(),
      "templates" => Ok(templates(&*open()?)),
      "owner" => owner(&*open()?, text("owner"), call.entries("places")),
      "edits" => edits(call),
      "pipeline" => pipeline(&*open()?, text("name"), call),
      other => refuse!("no call {other}"),
   }
}

fn texts(words: &[&str]) -> Json {
   Json::array(words.iter().copied())
}

fn optional_text(text: Option<&str>) -> Json {
   text.map_or(Json::Null, Json::from)
}

fn pair(range: (i64, i64)) -> Json {
   Json::array([range.0, range.1])
}

/// The tables of the language.
fn language() -> Outcome<Json> {
   let mut hooks = Vec::new();

   for hook in hook_catalog(None)? {
      hooks.push(Json::object([
         ("name", hook.name.into()),
         ("owners", texts(&hook.owners)),
         ("binds", hook.binds.into()),
         ("value", hook.value.map_or(Json::Null, pair)),
         ("results", texts(&hook.results)),
         ("draws", hook.draws.into()),
         ("yields", hook.yields.into()),
         ("phase", hook.is_phase.into()),
         ("per_foe", hook.per_foe.into()),
      ]));
   }

   let mut functions = Vec::new();

   for function in function_catalog() {
      let calls: Outcome<Vec<String>> = (0..=function.most + 1)
         .map(|count| function_text(function.name, count, &[]))
         .collect();
      functions.push(Json::Array(vec![
         function.name.into(),
         (function.least as i64).into(),
         (function.most as i64).into(),
         function.signature.into(),
         function.help.into(),
         Json::array(calls?),
      ]));
   }

   let mut references = Json::object([]);

   for (group, rows) in reference_catalog() {
      let rows = rows.iter().map(|row| {
         Json::Array(vec![
            row.name.into(),
            optional_text(row.argument),
            row.kind.into(),
         ])
      });
      references.set(group, Json::Array(rows.collect()));
   }

   let words = language_words();
   let mut fields = Json::object([]);

   for word in words.keywords.iter().chain(&words.primitives) {
      let own = statement_fields(word).into_iter();
      fields.set(
         word,
         Json::Array(
            own.map(|(key, kind)| texts(&[key, &format!("{kind:?}")]))
               .collect(),
         ),
      );
   }

   Ok(Json::object([
      ("hooks", Json::Array(hooks)),
      ("functions", Json::Array(functions)),
      ("references", references),
      (
         "words",
         Json::object([
            ("keywords", texts(&words.keywords)),
            ("primitives", texts(&words.primitives)),
            ("owners", texts(&words.owners)),
            ("hooks", texts(&words.hooks)),
            ("functions", texts(&words.functions)),
            ("context", texts(&words.context)),
            ("modes", texts(&words.modes)),
         ]),
      ),
      ("fields", fields),
   ]))
}

fn templates(project: &BattleProject) -> Json {
   let rows = project.statement_templates().into_iter().map(|row| {
      Json::Array(vec![
         row.group.into(),
         row.label.into(),
         optional_text(row.text.as_deref()),
      ])
   });
   Json::Array(rows.collect())
}

/// What an owner's handlers cost, and the values of expressions: each place is a path and a text or nothing.
fn owner(project: &BattleProject, name: &str, places: &[Json]) -> Outcome<Json> {
   let budgets = project.handler_budgets(name)?.map(|rows| {
      let rows = rows.iter().map(|row| {
         Json::Array(vec![
            (row.index as i64).into(),
            row.stack.into(),
            row.stack_limit.into(),
            row.events.into(),
            row.events_limit.into(),
            row.draws.into(),
            row.yields.into(),
            row.asks.into(),
            row.locals.into(),
            row.locals_limit.into(),
         ])
      });
      Json::Array(rows.collect())
   });
   let mut ranges = Vec::new();

   for place in places {
      let path = TreePath::read(place.text("path").unwrap_or_default());
      let other = match place.text("text").map(parse_expression) {
         None => None,
         Some(Ok(other)) => Some(other),
         Some(Err(_)) => {
            ranges.push(Json::Null);
            continue;
         }
      };
      let range = project.expression_range(name, &path, other.as_ref())?;
      ranges.push(range.map_or(Json::Null, pair));
   }

   Ok(Json::object([
      ("budgets", budgets.unwrap_or_default()),
      ("ranges", Json::Array(ranges)),
   ]))
}

/// Changes a tree step by step; gives what each step gave, and the tree.
fn edits(call: &Json) -> Outcome<Json> {
   let mut tree = call.get("tree").cloned().unwrap_or_default();
   let mut given = Vec::new();

   for step in call.entries("steps") {
      given.push(outcome(edit(&mut tree, step)));
   }

   Ok(Json::object([("given", Json::Array(given)), ("tree", tree)]))
}

fn edit(tree: &mut Json, step: &Json) -> Outcome<Json> {
   let text = |key: &str| step.text(key).unwrap_or_default();
   let path = TreePath::read(text("path"));
   let block = TreePath::read(text("block"));
   let index = step
      .integer("index")
      .and_then(|index| usize::try_from(index).ok());

   match text("do") {
      "insert" => insert_statement_text(tree, &block, index, text("text")).map(|index| (index as i64).into()),
      "delete" => delete_statement(tree, &path),
      "move" => move_statement(tree, &path, step.integer("by") == Some(1)).map(Json::Bool),
      "move_to" => move_statement_to(tree, &path, &block, index).map(|path| path.to_string().into()),
      "set" => {
         let expression = step.text("text").map(parse_expression).transpose()?;
         set_expression(tree, &path, expression).map(|()| Json::Null)
      }
      "fields" => {
         let statement = node_at(tree, &path)?;
         let mut shown = Json::object([]);

         for (key, kind) in statement_fields(statement.text("stmt").unwrap_or_default()) {
            shown.set(key, field_text(statement, key, kind)?);
         }

         Ok(shown)
      }
      "field" => {
         let word = node_at(tree, &path)?.text("stmt").unwrap_or_default().to_string();
         let fields: Vec<(&str, FieldKind)> = statement_fields(&word);

         match fields.into_iter().find(|(key, _)| *key == text("key")) {
            Some(field) => set_field(tree, &path, field, text("text")).map(|()| Json::Null),
            None => refuse!("no field"),
         }
      }
      "text" => expression_text(node_at(tree, &path)?).map(Json::from),
      other => refuse!("no edit {other}"),
   }
}

fn pipeline(project: &BattleProject, name: &str, call: &Json) -> Outcome<Json> {
   let inputs = call.get("inputs").and_then(Json::as_object).into_iter().flatten();
   let inputs: Vec<(String, i64)> = inputs
      .filter_map(|(name, value)| Some((name.clone(), value.as_integer()?)))
      .collect();
   let trace = project.pipeline_trace(name, &inputs, call.integer("roll").unwrap_or_default())?;
   let mut outputs = Json::object([]);

   for (name, value) in &trace.outputs {
      outputs.set(name, *value);
   }

   let steps = trace.steps.iter().map(|step| {
      Json::Array(vec![
         (step.index as i64).into(),
         step.variable.clone().into(),
         step.value.into(),
         step.text.clone().into(),
      ])
   });
   Ok(Json::object([
      ("outputs", outputs),
      ("steps", Json::Array(steps.collect())),
   ]))
}

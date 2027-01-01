//! The tree of effect logic. It is made of JSON objects, one per owner, handler, statement and expression, so tools
//! can store and change it:
//!
//! - a file: `{"schema", "owners": [...]}`; between the owners may be comments
//! - an owner: `{"owner": {"kind", "name"}, "tags", "announce", "handlers": [...]}`
//! - a handler: `{"on" | "phase" | "point" | "sub": NAME, "per_foe", "when", "body": [...]}`
//! - a statement: `{"stmt": WORD, ...}` with the keys of its arguments
//! - an expression: a number, or an object with `dec`, `name`, `subject`, `ref` (`of`, `arg`, `index`), `call`
//!   (`args`) or `op` (`args`)
//!
//! A tree read with its positions has them in its nodes under [`POSITION`]; [`without_positions`] takes them out.

use super::messages::SourceError;
use crate::error::Outcome;
use crate::json::{self, Json, JsonObject, Layout, repr_text};

/// Schema of a tree.
pub const SCHEMA_TREE: &str = "capsule.effect-ast/1";

/// The key of a node's place in its source: its line and column.
pub(crate) const POSITION: &str = "@";

/// The key of a handler's source file.
pub(crate) const SOURCE_FILE: &str = "@file";

/// Spaces of a step of a printed tree.
const INDENT: usize = 3;

/// The keys of the statements inside a statement.
pub(super) const BODIES: [&str; 3] = ["then", "else", "body"];

/// The line and column of a node; zeros when they are not known.
pub(crate) fn position(node: &Json) -> (i64, i64) {
   match node.entries(POSITION) {
      [line, column] => (
         line.as_integer().unwrap_or_default(),
         column.as_integer().unwrap_or_default(),
      ),
      _ => (0, 0),
   }
}

/// The source file of a handler, when it is known.
pub(super) fn source_file(node: &Json) -> &str {
   node.text(SOURCE_FILE).unwrap_or_default()
}

/// A copy of a tree without the places in the source.
pub fn without_positions(tree: &Json) -> Json {
   match tree {
      Json::Array(items) => Json::Array(items.iter().map(without_positions).collect()),
      Json::Object(entries) => Json::Object(
         entries
            .iter()
            .filter(|(key, _)| !key.starts_with(POSITION))
            .map(|(key, value)| (key.clone(), without_positions(value)))
            .collect(),
      ),
      other => other.clone(),
   }
}

/// A tree as a JSON file.
pub fn to_json(tree: &Json) -> String {
   let layout = Layout {
      indent: Some(INDENT),
      ascii: false,
   };
   layout.format(&without_positions(tree)) + "\n"
}

/// Makes a minus before a number part of the number, as the parser does.
fn normalized(node: &Json) -> Json {
   match node {
      Json::Array(items) => Json::Array(items.iter().map(normalized).collect()),
      Json::Object(entries) => {
         let entries: JsonObject = entries
            .iter()
            .map(|(key, value)| (key.clone(), normalized(value)))
            .collect();
         let node = Json::Object(entries);

         match (node.text("op"), node.entries("args")) {
            (Some("neg"), [Json::Integer(number)]) => Json::Integer(number.saturating_neg()),
            _ => node,
         }
      }
      other => other.clone(),
   }
}

/// Takes in a tree another tool wrote.
pub fn from_json(tree: &Json) -> Result<Json, SourceError> {
   let schema = tree.get("schema");
   let is_ours = schema.is_none_or(|schema| schema.as_text() == Some(SCHEMA_TREE));

   if tree.as_object().is_none() || !is_ours {
      return Err(SourceError::placeless(format!("not a {SCHEMA_TREE} document")));
   }

   if !tree.has("owners") && !tree.has("owner") {
      return Err(SourceError::placeless(
         "an effect AST has \"owners\" (a file) or \"owner\" (one owner)",
      ));
   }

   Ok(normalized(tree))
}

/// Takes in the text of a tree another tool wrote.
pub fn from_json_text(text: &str) -> Outcome<Json> {
   from_json(&json::parse(text)?).map_err(SourceError::into_refusal)
}

/// The kind and name of an owner.
pub(crate) fn owner_key(owner: &Json) -> (&str, &str) {
   let names = owner.get("owner");
   (
      names.and_then(|names| names.text("kind")).unwrap_or_default(),
      names.and_then(|names| names.text("name")).unwrap_or_default(),
   )
}

/// The tree of one owner, named `NAME` or `KIND:NAME`.
pub fn owner_tree(tree: &Json, name: &str) -> Result<Json, SourceError> {
   let (kind, bare) = name.rsplit_once(':').unwrap_or(("", name));
   let found: Vec<&Json> = tree
      .entries("owners")
      .iter()
      .filter(|owner| owner.has("owner"))
      .filter(|owner| {
         let own = owner_key(owner);
         own.1 == bare && (kind.is_empty() || own.0 == kind)
      })
      .collect();

   let [owner] = found[..] else {
      let count = if found.is_empty() { "no" } else { "more than one" };
      return Err(SourceError::placeless(format!(
         "{count} owner {} (use kind:name)",
         repr_text(name)
      )));
   };
   let mut out = Json::object([("schema", SCHEMA_TREE.into())]);

   for (key, value) in owner.as_object().into_iter().flatten() {
      out.set(key, value.clone());
   }

   Ok(out)
}

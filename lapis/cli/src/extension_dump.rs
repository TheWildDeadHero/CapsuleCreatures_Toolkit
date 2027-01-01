//! Extension manifests as the page lists them, as JSON, to compare them with the Python editor's.

use std::path::{Path, PathBuf};

use studio_core::Outcome;
use studio_core::json::Json;
use studio_core::vm_extensions::Extensions;

fn or_null<T: Into<Json>>(value: Option<T>) -> Json {
   value.map_or(Json::Null, Into::into)
}

/// Reads the manifests, usage records and sizes a call names.
pub fn run(call: &Json) -> Outcome<Json> {
   let paths = |key: &str| -> Vec<PathBuf> {
      let named = call.entries(key).iter().filter_map(Json::as_text);
      named.map(PathBuf::from).collect()
   };
   let read = Extensions::load(
      &paths("manifests"),
      &paths("usage"),
      call.text("sizes").map(Path::new),
   )?;
   let rows = read.rows.iter().map(|row| {
      Json::Array(vec![
         row.table.clone().into(),
         row.id.into(),
         row.name.clone().into(),
         row.kind.word().into(),
         row.manifest.clone().into(),
         row.owner.clone().into(),
         row.tier.into(),
         row.waits.into(),
         or_null(row.size),
         row.symbol.clone().into(),
         row.reason.clone().into(),
         Json::array(row.operands.iter().cloned()),
         Json::array(row.steps.iter().cloned()),
         row.parity.clone().into(),
         Json::array(row.glitches.iter().cloned()),
         or_null(row.uses),
         or_null(row.built_bytes),
         or_null(row.is_implemented),
         row.milestone.clone().into(),
         or_null(row.owner_bytes),
      ])
   });
   Ok(Json::object([
      ("rows", Json::Array(rows.collect())),
      ("errors", Json::array(read.errors.iter().cloned())),
      ("warnings", Json::array(read.warnings.iter().cloned())),
      ("report", read.report().into()),
   ]))
}

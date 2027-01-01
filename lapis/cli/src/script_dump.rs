//! Compiled scripts as JSON, to compare the script compiler with the engine's.

use std::collections::HashMap;
use std::path::Path;

use studio_core::Outcome;
use studio_core::compilers::script::bank::Bank;
use studio_core::compilers::script::{CompiledScripts, compile_file, save_shape};
use studio_core::compilers::text_encoder;
use studio_core::json::Json;

/// Compiles the manifest a call names, with the texts it gives for some sources.
pub fn run(call: &Json) -> Outcome<Json> {
   let texts: HashMap<String, String> = call
      .get("texts")
      .and_then(Json::as_object)
      .into_iter()
      .flatten()
      .filter_map(|(name, text)| Some((name.clone(), text.as_text()?.to_string())))
      .collect();
   let path = Path::new(call.text("path").unwrap_or_default());
   let bestiary = call.text("bestiary").map(Path::new);
   let scripts = compile_file(path, &texts, text_encoder::default_page()?, bestiary)?;
   Ok(of(&scripts))
}

fn rows<R: IntoIterator<Item = Json>>(rows: impl IntoIterator<Item = R>) -> Json {
   Json::array(rows.into_iter().map(|row| Json::Array(row.into_iter().collect())))
}

fn sorted(names: impl IntoIterator<Item = String>) -> Json {
   let mut names: Vec<String> = names.into_iter().collect();
   names.sort_unstable();
   Json::array(names)
}

fn hexadecimal(bytes: &[u8]) -> Json {
   bytes
      .iter()
      .map(|byte| format!("{byte:02x}"))
      .collect::<String>()
      .into()
}

fn of(scripts: &CompiledScripts) -> Json {
   let mut dump = Json::object([
      (
         "diagnostics",
         Json::array(scripts.diagnostics.iter().map(ToString::to_string)),
      ),
      (
         "override_sets",
         Json::array(scripts.override_sets.iter().cloned()),
      ),
   ]);
   let has_errors = scripts.errors().next().is_some();

   if let Some(bank) = scripts.bank.as_ref().filter(|_| !has_errors) {
      dump.set("bank", bank_of(bank));
      let shapes = save_shape::shapes(scripts);
      dump.set(
         "shapes",
         rows(shapes.into_iter().map(|shape| {
            [
               shape.bank.into(),
               shape.bytes,
               Json::Array(shape.entries),
               shape.hash.into(),
            ]
         })),
      );
      dump.set(
         "unrecorded",
         Json::array(save_shape::unrecorded(scripts, &scripts.history)),
      );
      let remaps = save_shape::remaps(scripts, &scripts.history);
      dump.set(
         "remaps",
         rows(remaps.into_iter().map(|remap| {
            let moves = remap.moves.into_iter();
            [
               remap.part.into(),
               remap.bank.into(),
               remap.from_hash.into(),
               remap.from_bytes.into(),
               rows(moves.map(|(from, to, old, new)| [from, to, old, new].map(Json::from))),
            ]
         })),
      );
   }

   dump
}

fn bank_of(bank: &Bank) -> Json {
   let numbers = |values: &[i64]| Json::array(values.iter().copied());
   let names = |names: &[String]| Json::array(names.iter().cloned());
   Json::object([
      ("code", hexadecimal(&bank.code)),
      (
         "scripts",
         rows(bank.scripts.iter().map(|script| {
            [
               script.start.into(),
               script.length.into(),
               i64::from(script.waits).into(),
            ]
         })),
      ),
      ("names", names(&bank.names)),
      ("text", hexadecimal(&bank.text)),
      ("flag_first", Json::array(bank.first_flags.iter().copied())),
      ("flag_bytes", numbers(&bank.flag_bytes)),
      ("var_bytes", numbers(&bank.variable_bytes)),
      (
         "vars",
         rows(bank.variables.iter().map(|variable| {
            [
               variable.lowest.into(),
               variable.highest.into(),
               variable.offset.into(),
               variable.lifetime.into(),
               variable.width.into(),
            ]
         })),
      ),
      (
         "maps",
         rows(bank.maps.iter().map(|map| {
            [
               map.key.into(),
               map.first.into(),
               map.count.into(),
               map.name.clone().into(),
            ]
         })),
      ),
      (
         "triggers",
         rows(bank.triggers.iter().map(|trigger| {
            [
               trigger.script.into(),
               trigger.condition.into(),
               trigger.first_read.into(),
               trigger.reads.into(),
               i64::from(trigger.kind).into(),
            ]
         })),
      ),
      ("deps", numbers(&bank.reads)),
      ("stack_depth", bank.stack_depth.into()),
      ("flag_names", names(&bank.flag_names)),
      ("var_names", names(&bank.variable_names)),
      ("natives", names(&bank.natives)),
      ("script_count", bank.script_count.into()),
      ("waits", sorted(bank.waiting.iter().cloned())),
      ("uses_self", sorted(bank.uses_self.iter().cloned())),
      (
         "placeholders",
         rows(bank.placeholders.iter().map(|slot| {
            [
               slot.kind.into(),
               slot.parameter.into(),
               slot.index.into(),
               slot.text.into(),
            ]
         })),
      ),
      ("placeholder_names", names(&bank.placeholder_names)),
      ("name_bytes", bank.name_bytes.into()),
      (
         "field_effects",
         rows(bank.field_effects.iter().map(|effect| {
            [
               effect.label.into(),
               effect.variable.into(),
               effect.script.into(),
               effect.unit.into(),
               effect.stack.into(),
               i64::from(effect.persists).into(),
            ]
         })),
      ),
      (
         "field_actions",
         rows(bank.field_actions.iter().map(|action| {
            [
               action.label.into(),
               action.script.into(),
               action.target.into(),
               action.target_index.into(),
               i64::from(action.asks).into(),
               action.name.clone().into(),
            ]
         })),
      ),
      (
         "field_action_refs",
         rows(bank.references.iter().map(|reference| {
            let kind = if reference.is_flag { "flag" } else { "var" };
            [
               reference.id.into(),
               i64::from(!reference.is_flag).into(),
               format!("{kind}.{}", reference.name).into(),
            ]
         })),
      ),
      (
         "flight_points",
         rows(bank.flight_points.iter().map(|point| {
            [
               point.label.into(),
               point.map.into(),
               point.cell.0.into(),
               point.cell.1.into(),
               point.flag.into(),
               point.facing.into(),
               point.name.clone().into(),
            ]
         })),
      ),
      (
         "field_action_vars",
         Json::object([
            ("member", bank.action_member.into()),
            ("escape", numbers(&bank.escape)),
            ("darkness", bank.darkness.into()),
         ]),
      ),
      (
         "step_effects",
         rows(bank.step_effects.iter().map(|effect| {
            [
               effect.label.into(),
               effect.variable.into(),
               effect.every.into(),
               effect.script.into(),
               effect.damage.into(),
               Json::array(effect.messages.iter().map(|&message| i64::from(message))),
               effect.name.clone().into(),
            ]
         })),
      ),
      (
         "step_vars",
         Json::object([
            ("member", bank.step_state.0.into()),
            ("outcome", bank.step_state.1.into()),
         ]),
      ),
      (
         "hatch",
         bank
            .hatch
            .map_or(Json::Null, |(script, member)| Json::array([script, member])),
      ),
      (
         "calls",
         bank.calls.map_or(Json::Null, |calls| {
            Json::Array(vec![
               numbers(&calls.scripts),
               calls.method.into(),
               calls.contact.into(),
            ])
         }),
      ),
   ])
}

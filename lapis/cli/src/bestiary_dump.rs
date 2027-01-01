//! A compiled bestiary as JSON, to compare it with the engine's.

use std::collections::HashMap;
use std::path::Path;

use studio_core::Outcome;
use studio_core::compilers::bestiary::habitat::Record;
use studio_core::compilers::bestiary::outline::DexEntries;
use studio_core::compilers::bestiary::parameters::Kind;
use studio_core::compilers::bestiary::reveal::Condition;
use studio_core::compilers::bestiary::values::Value;
use studio_core::compilers::bestiary::{self, CompiledBestiary, Surroundings};
use studio_core::compilers::fraction::Fraction;
use studio_core::compilers::manifest_paths::resolved;
use studio_core::compilers::text_encoder::default_page;
use studio_core::compilers::world::{Snapshot, Sources};
use studio_core::json::Json;

/// Compiles the bestiary of a call: "path", "world", "battle", "dex_entries", and "manifests" that stand for files.
pub fn run(call: &Json) -> Outcome<Json> {
   let given = call.get("manifests").and_then(Json::as_object);
   let manifests: HashMap<_, _> = given
      .into_iter()
      .flatten()
      .map(|(path, data)| (resolved(Path::new(path)), data.clone()))
      .collect();
   let sources = Sources::of(Snapshot {
      manifests,
      ..Snapshot::default()
   });
   let page = default_page()?;
   let game = Surroundings {
      world: call.text("world").map(Path::new),
      battle: call.text("battle").map(Path::new),
      code_page: &page,
      dex_entries: call.given("dex_entries"),
      sources: &sources,
   };
   bestiary::compile(Path::new(call.text("path").unwrap_or_default()), &game).map(|made| of(&made))
}

fn fraction(value: Fraction) -> Json {
   Json::array([value.over as i64, value.under as i64])
}

fn record(record: &Record) -> Json {
   Json::Array(vec![
      record.area.into(),
      record.methods.into(),
      record.conditions.into(),
      Json::array(record.shares.iter().copied().map(fraction)),
      Json::array(record.tiers.iter().copied()),
   ])
}

fn kind(kind: Kind) -> &'static str {
   match kind {
      Kind::Number => "number",
      Kind::Text => "text",
      Kind::Choice => "choice",
      Kind::Flags => "flags",
      Kind::Species => "species",
      Kind::Area => "area",
   }
}

fn value(value: &Value) -> Json {
   match value {
      Value::Number(number) => (*number).into(),
      Value::Text(codes) => Json::array(codes.iter().map(|code| usize::from(*code))),
      Value::List(numbers) => Json::array(numbers.iter().copied()),
   }
}

fn condition(condition: Condition) -> Json {
   Json::Array(match condition {
      Condition::Seen => vec![0.into(), 0.into(), 0.into()],
      Condition::Caught => vec![1.into(), 0.into(), 0.into()],
      Condition::AtLeast { parameter, least } => vec![2.into(), parameter.into(), least.into()],
      Condition::ResearchLevel(level) => vec![3.into(), 0.into(), level.into()],
   })
}

fn of(made: &CompiledBestiary) -> Json {
   let texts = |names: &[String]| Json::array(names.iter().map(String::as_str));
   let entries = made
      .entries
      .iter()
      .map(|entry| Json::Array(vec![entry.key.as_str().into(), entry.species.clone().into()]));
   let dexes = made.dexes.iter().map(|dex| {
      let numbers = match &dex.entries {
         DexEntries::All => Json::Null,
         DexEntries::Habitat => "habitat".into(),
         DexEntries::Listed(numbers) => Json::array(numbers.iter().copied()),
      };
      Json::Array(vec![dex.name.as_str().into(), numbers])
   });
   let parameters = made.parameters.iter().map(|own| {
      Json::Array(vec![
         own.name.as_str().into(),
         kind(own.kind).into(),
         own.is_list.into(),
         own.is_saved.into(),
         own.save_key.into(),
         own.bytes.into(),
         own.is_signed.into(),
         own.lowest.into(),
         own.highest.into(),
         texts(&own.choices),
         texts(&own.flags),
         own.default.clone().unwrap_or_default(),
      ])
   });
   let areas = made
      .areas
      .iter()
      .map(|area| Json::Array(vec![area.name.as_str().into(), texts(&area.maps)]));
   let functions = made
      .functions
      .iter()
      .map(|own| Json::array([own.name.as_str(), own.kind]));
   let habitat = made.habitat.as_ref().map(|own| {
      let entries = own.entries.iter().map(|entry| {
         let changes = entry.changes.as_ref().map(|own| {
            Json::Array(vec![
               Json::array(own.added.iter().copied()),
               Json::array(own.removed.iter().copied()),
               own.is_hidden.into(),
            ])
         });
         Json::Array(vec![
            Json::array(entry.computed.iter().map(record)),
            Json::array(entry.records.iter().map(record)),
            changes.unwrap_or_default(),
         ])
      });
      Json::object([
         ("methods", texts(&own.methods)),
         ("conditions", texts(&own.conditions)),
         ("tiers", texts(&own.tiers)),
         ("entries", Json::array(entries)),
      ])
   });
   let reveal = made.reveal.as_ref().map(|own| {
      let rules = own.rules.iter().map(|rule| {
         Json::Array(vec![
            Json::array(rule.subjects.iter().copied()),
            Json::array(rule.conditions.iter().copied().map(condition)),
         ])
      });
      Json::Array(vec![own.name.as_str().into(), Json::array(rules)])
   });
   let held = made.held_items.as_ref().map(|own| {
      let entries = own.entries.iter().map(|items| {
         Json::array(items.iter().map(|item| {
            Json::Array(vec![
               (item.item + 1).into(),
               item.share.into(),
               fraction(Fraction::new(item.chance.0.into(), item.chance.1.into())),
            ])
         }))
      });
      Json::Array(vec![own.outcomes.into(), texts(&own.items), Json::array(entries)])
   });
   let research = made.research.as_ref().map(|own| {
      let tasks = own.tasks.iter().map(|task| {
         let steps = task
            .steps
            .iter()
            .map(|step| Json::array([step.least, step.points]));
         let entries = task.entries.as_ref();
         Json::Array(vec![
            task.name.as_str().into(),
            task.event.into(),
            task.move_number.map_or(Json::Null, Json::from),
            task.counter.into(),
            Json::array(steps),
            entries.map_or(Json::Null, |entries| Json::array(entries.iter().copied())),
         ])
      });
      Json::Array(vec![
         own.name.as_str().into(),
         Json::array(tasks),
         Json::array(own.levels.iter().copied()),
      ])
   });
   let places = made.places.as_ref().map(|own| {
      let level = |level: Option<usize>| level.map_or(Json::Null, Json::from);
      let areas = own.areas.iter().map(|place| match place {
         Some(place) => Json::Array(vec![
            level(place.subregion),
            level(place.region),
            place.world.into(),
            place.label.as_str().into(),
         ]),
         None => Json::Null,
      });
      let dexes = own.dexes.iter().map(|place| match place {
         Some((kind, number)) => Json::Array(vec![kind.text().into(), (*number).into()]),
         None => Json::Null,
      });
      Json::Array(vec![
         Json::array(areas),
         Json::array(dexes),
         texts(&own.worlds),
         texts(&own.regions),
         texts(&own.subregions),
      ])
   });
   Json::object([
      ("entries", Json::array(entries)),
      ("dexes", Json::array(dexes)),
      ("parameters", Json::array(parameters)),
      ("areas", Json::array(areas)),
      ("functions", Json::array(functions)),
      (
         "species",
         Json::array(made.species.iter().map(|own| own.map_or(Json::Null, Json::from))),
      ),
      (
         "values",
         Json::array(made.values.iter().map(|own| Json::array(own.iter().map(value)))),
      ),
      ("habitat", habitat.unwrap_or_default()),
      ("reveal", reveal.unwrap_or_default()),
      ("held_items", held.unwrap_or_default()),
      ("research", research.unwrap_or_default()),
      ("places", places.unwrap_or_default()),
      ("species_names", texts(&made.species_names)),
      ("warnings", texts(&made.warnings)),
      ("save_bytes", made.save_bytes().into()),
      ("section_bytes", made.save_section_bytes().into()),
   ])
}

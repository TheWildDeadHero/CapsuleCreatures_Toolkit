//! The ruleset's pipelines: the steps the engine runs for damage, speed, accuracy and the rest, and what each step can
//! give.
//!
//! A step computes a variable (`let`), runs a modifier point on one (`point`) or draws a number (`roll`). A ruleset can
//! leave some pipelines out; the engine then runs steps of its own, and the first change starts from those.

use super::project::BattleProject;
use crate::compilers::manifests::strip;
use crate::compilers::ruleset::contract::{OPTIONAL_PIPELINES, PIPELINES, PipelineContract};
use crate::compilers::ruleset::{BoundRuleset, Range, Step, StepKind, bind, default_step};
use crate::error::Outcome;
use crate::json::{Json, plain, repr_text};
use crate::refuse;

/// The ruleset's key of the pipelines.
pub const PIPELINES_KEY: &str = "pipelines";

/// How a pipeline the ruleset leaves out is called.
const ENGINE_DEFAULT: &str = "engine default";

/// What the engine's own steps of some pipelines do, and the words for the rest.
const DEFAULT_NOTES: [(&str, &str); 2] = [("effect_odds", "plain odds"), ("ai_score", "adds nothing")];
const DEFAULT_STEPS_NOTE: &str = "the engine's steps";

/// Every kind of step, in the order they are looked for.
pub const STEP_KINDS: [StepKind; 3] = [StepKind::Let, StepKind::Point, StepKind::Roll];

/// The keys of the steps of a kind.
pub fn step_keys(kind: StepKind) -> &'static [&'static str] {
   match kind {
      StepKind::Let => &["let", "expr", "range"],
      StepKind::Point => &["point", "on"],
      StepKind::Roll => &["roll", "span"],
   }
}

/// A step with what the analysis found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRow {
   /// Its place.
   pub index: usize,
   /// Its kind.
   pub kind: StepKind,
   /// The variable it sets.
   pub variable: String,
   /// The step in words.
   pub text: String,
   /// What the variable can be after it.
   pub bounds: Range,
   /// What a let's expression can give.
   pub analysed: Option<Range>,
   /// What a let is clamped to.
   pub range: Option<Range>,
   /// Whether that clamp can change a value.
   pub clamp_active: bool,
}

/// The ruleset analysed as far as that goes.
pub struct Analysis {
   /// The ruleset; nothing when it does not compile.
   pub ruleset: Option<BoundRuleset>,
   /// Whether it is analysed against this battle, not against neutral values.
   pub is_own: bool,
   /// What is wrong with the battle or the ruleset.
   pub problem: Option<String>,
}

/// The steps of a pipeline with what the analysis found.
pub struct PipelineReport {
   /// The steps.
   pub steps: Vec<StepRow>,
   /// What is wrong with the battle or the ruleset.
   pub problem: Option<String>,
   /// Whether it is analysed against this battle, not against neutral values.
   pub is_own: bool,
}

/// The names of the pipelines, as the engine lists them.
pub fn pipeline_names() -> impl Iterator<Item = &'static str> {
   PIPELINES.iter().map(|contract| contract.name)
}

/// What the engine expects of a pipeline.
pub fn pipeline_contract(name: &str) -> Outcome<&'static PipelineContract> {
   match PIPELINES.iter().find(|contract| contract.name == name) {
      Some(contract) => Ok(contract),
      None => {
         let names: Vec<&str> = pipeline_names().collect();
         refuse!(
            "unknown pipeline {} (pipelines: {})",
            repr_text(name),
            names.join(", ")
         )
      }
   }
}

/// The names of the variables a pipeline has to set.
pub fn pipeline_outputs(contract: &PipelineContract) -> Vec<&'static str> {
   contract.outputs.iter().map(|(name, _)| *name).collect()
}

/// Whether a ruleset can leave a pipeline out.
pub fn is_optional(name: &str) -> bool {
   OPTIONAL_PIPELINES.iter().any(|(own, _)| *own == name)
}

/// The steps the engine runs for a pipeline that is left out.
fn default_steps(name: &str) -> Vec<Json> {
   let own = OPTIONAL_PIPELINES.iter().find(|(own, _)| *own == name);
   own.into_iter()
      .flat_map(|(_, steps)| steps.iter().map(default_step))
      .collect()
}

/// Whether the engine runs its own steps for a pipeline.
pub fn is_engine_default(ruleset: &Json, name: &str) -> bool {
   is_optional(name)
      && !ruleset
         .get(PIPELINES_KEY)
         .is_some_and(|pipelines| pipelines.has(name))
}

/// What the engine's own steps of a pipeline are called, such as "engine default (plain odds)".
pub fn default_note(name: &str) -> String {
   let note = DEFAULT_NOTES.iter().find(|(own, _)| *own == name);
   let note = note.map_or(DEFAULT_STEPS_NOTE, |(_, note)| *note);
   format!("{ENGINE_DEFAULT} ({note})")
}

/// An end of a range as it is typed: a whole number or the name of a constant.
pub fn range_bound(text: &str) -> Json {
   let text = text.trim();
   text.parse::<i64>().map_or_else(|_| text.into(), Json::from)
}

/// The steps that run for a pipeline: the ruleset's or the engine's own.
pub fn shown_steps(ruleset: &Json, name: &str) -> Vec<Json> {
   let own = ruleset
      .get(PIPELINES_KEY)
      .and_then(|pipelines| pipelines.get(name));
   match own.and_then(Json::as_array) {
      Some(steps) => steps.clone(),
      None => default_steps(name),
   }
}

/// The steps of a pipeline, to change; those of the engine are written down first.
fn steps_mut<'a>(ruleset: &'a mut Json, name: &str) -> Outcome<&'a mut Vec<Json>> {
   pipeline_contract(name)?;
   let pipelines = ruleset.object_or_new(PIPELINES_KEY);

   if pipelines.list(name).is_none() {
      pipelines.set(name, default_steps(name));
   }

   match pipelines.list_mut(name) {
      Some(steps) => Ok(steps),
      None => refuse!("{name}: not a list"),
   }
}

/// Leaves a pipeline to the engine. Tells whether the ruleset had it.
pub fn reset_pipeline(ruleset: &mut Json, name: &str) -> Outcome<bool> {
   pipeline_contract(name)?;

   if !is_optional(name) {
      refuse!("{name} has no engine default: every ruleset lists it");
   }

   let pipelines = ruleset.get_mut(PIPELINES_KEY);
   Ok(pipelines.is_some_and(|pipelines| pipelines.remove(name).is_some()))
}

/// The kind of a step.
pub fn step_kind(step: &Json) -> Outcome<StepKind> {
   let mut kinds = STEP_KINDS.into_iter().filter(|kind| step.has(kind.key()));

   match (kinds.next(), kinds.next()) {
      (Some(kind), None) => Ok(kind),
      _ => refuse!(
         "a step is {{\"let\", \"expr\", \"range\"}}, {{\"point\", \"on\"}} or {{\"roll\", \"span\"}}"
      ),
   }
}

/// A step in words, such as "let d = max(d, 1) [1, 65535]", "point power on power" or "roll r in [0, 16)".
pub fn step_text(step: &Json) -> Outcome<String> {
   let word = |key: &str| step.get(key).map_or("None".to_string(), plain);
   Ok(match step_kind(step)? {
      StepKind::Point => format!("point {} on {}", word("point"), word("on")),
      StepKind::Roll => format!("roll {} in [0, {})", word("roll"), word("span")),
      StepKind::Let => {
         let range = match step.entries("range") {
            [low, high, ..] => format!(" [{}, {}]", plain(low), plain(high)),
            _ => String::new(),
         };
         format!("let {} = {}{range}", word("let"), word("expr"))
      }
   })
}

/// Checks a range: two bounds, each a whole number or the name of a constant.
pub(super) fn checked_range(value: &Json) -> Outcome<Json> {
   let is_bound = |bound: &Json| bound.as_text().is_some() || is_whole(bound);

   match value.as_array().map(Vec::as_slice) {
      Some([low, high]) if is_bound(low) && is_bound(high) => Ok(value.clone()),
      _ => refuse!("a range is [lo, hi] (integers or constant names)"),
   }
}

fn is_whole(value: &Json) -> bool {
   matches!(value, Json::Integer(_) | Json::BigInteger(_))
}

/// A new step: the variable, and a let's expression, a point's name or a roll's span.
pub fn make_step(kind: StepKind, variable: &str, text: &str, range: Option<&Json>) -> Outcome<Json> {
   let (variable, text) = (variable.trim(), text.trim());

   if variable.is_empty() || text.is_empty() {
      let what = match kind {
         StepKind::Let => "an expression",
         StepKind::Point => "a point",
         StepKind::Roll => "a span",
      };
      refuse!("a {} step needs a variable and {what}", kind.key());
   }

   Ok(match kind {
      StepKind::Point => Json::object([("point", text.into()), ("on", variable.into())]),
      StepKind::Roll => Json::object([("roll", variable.into()), ("span", text.into())]),
      StepKind::Let => {
         let mut step = Json::object([("let", variable.into()), ("expr", text.into())]);

         if let Some(range) = range {
            step.set("range", checked_range(range)?);
         }

         step
      }
   })
}

/// The place of a step, checked.
fn checked_index(steps: &[Json], index: i64, pipeline: &str) -> Outcome<usize> {
   let place = usize::try_from(index).ok().filter(|index| *index < steps.len());

   match place {
      Some(index) => Ok(index),
      None if steps.is_empty() => refuse!("pipeline {pipeline} is empty"),
      None => refuse!(
         "pipeline {pipeline} has no step {index} (steps 0 to {})",
         steps.len() - 1
      ),
   }
}

/// Adds a step before the one at a place, or at the end. Gives its place.
pub fn add_step(ruleset: &mut Json, pipeline: &str, step: Json, index: Option<i64>) -> Outcome<usize> {
   step_kind(&step)?;
   let steps = steps_mut(ruleset, pipeline)?;
   let index = index.map_or(steps.len(), |index| {
      usize::try_from(index.max(0))
         .unwrap_or(steps.len())
         .min(steps.len())
   });
   steps.insert(index, step);
   Ok(index)
}

/// Takes a step out.
pub fn remove_step(ruleset: &mut Json, pipeline: &str, index: i64) -> Outcome<Json> {
   let steps = steps_mut(ruleset, pipeline)?;
   let index = checked_index(steps, index, pipeline)?;
   Ok(steps.remove(index))
}

/// Moves a step up or down, which also changes the order of the draws. Tells whether it moved.
pub fn move_step(ruleset: &mut Json, pipeline: &str, index: i64, moves_down: bool) -> Outcome<bool> {
   let steps = steps_mut(ruleset, pipeline)?;
   let index = checked_index(steps, index, pipeline)?;
   Ok(swap_beside(steps, index, moves_down))
}

/// Changes an entry's place with the one below or above it. Tells whether there is one.
pub(super) fn swap_beside<T>(items: &mut [T], index: usize, moves_down: bool) -> bool {
   let other = if moves_down {
      Some(index + 1).filter(|other| *other < items.len())
   } else {
      index.checked_sub(1)
   };

   if let Some(other) = other {
      items.swap(index, other);
   }

   other.is_some()
}

/// Changes a key of a step; `null` takes a let's range out.
pub fn set_step(ruleset: &mut Json, pipeline: &str, index: i64, key: &str, value: &Json) -> Outcome<()> {
   let steps = steps_mut(ruleset, pipeline)?;
   let index = checked_index(steps, index, pipeline)?;
   let step = &mut steps[index];
   let kind = step_kind(step)?;
   let keys = step_keys(kind);

   if !keys.contains(&key) {
      refuse!(
         "a {} step has {}, not {}",
         kind.key(),
         keys.join(", "),
         repr_text(key)
      );
   }

   if key == "range" {
      if value.is_null() {
         step.remove(key);
      } else {
         step.set(key, checked_range(value)?);
      }

      return Ok(());
   }

   match value.as_text().map(str::trim) {
      Some(text) if !text.is_empty() => step.set(key, text),
      _ => refuse!("{key}: a non-empty text"),
   }

   Ok(())
}

/// A compiled step in words, without its range.
pub fn compiled_step_text(step: &Step) -> String {
   let expression = step.expression.as_ref().map_or("", |(_, text)| text);
   match step.kind {
      StepKind::Point => format!(
         "point {} on {}",
         step.point.as_deref().unwrap_or_default(),
         step.variable
      ),
      StepKind::Roll => format!("roll {} in [0, {expression})", step.variable),
      StepKind::Let => format!("let {} = {expression}", step.variable),
   }
}

impl BattleProject {
   /// The ruleset analysed against this battle, or against neutral values when the battle does not compile.
   pub fn bound_ruleset(&self) -> Analysis {
      let problem = match self.compile(None) {
         Ok(compiled) => {
            return Analysis {
               ruleset: Some(compiled.pipelines.clone()),
               is_own: true,
               problem: None,
            };
         }
         Err(problem) => problem.message().to_string(),
      };
      let name = self.ruleset().path().file_name().unwrap_or_default();
      let name = name.to_string_lossy();
      let data = strip(&self.ruleset().data());
      let bound = crate::compilers::ruleset::load(&data, &name).and_then(|loaded| bind(&loaded, None, &name));

      match bound {
         Ok(ruleset) => Analysis {
            ruleset: Some(ruleset),
            is_own: false,
            problem: Some(problem),
         },
         Err(problem) => Analysis {
            ruleset: None,
            is_own: false,
            problem: Some(problem.message().to_string()),
         },
      }
   }

   /// A pipeline's steps with what each can give.
   pub fn pipeline_report(&self, name: &str) -> Outcome<PipelineReport> {
      pipeline_contract(name)?;
      let analysis = self.bound_ruleset();
      let pipeline = analysis
         .ruleset
         .as_ref()
         .and_then(|ruleset| ruleset.ruleset.pipelines.get(name));
      let steps = pipeline.into_iter().flat_map(|pipeline| pipeline.steps.iter());
      let row = |(index, step): (usize, &Step)| StepRow {
         index,
         kind: step.kind,
         variable: step.variable.clone(),
         text: compiled_step_text(step),
         bounds: step.bounds,
         analysed: step.analysed,
         range: step.range,
         clamp_active: step.clamp_active.unwrap_or_default(),
      };
      Ok(PipelineReport {
         steps: steps.enumerate().map(row).collect(),
         problem: analysis.problem,
         is_own: analysis.is_own,
      })
   }
}

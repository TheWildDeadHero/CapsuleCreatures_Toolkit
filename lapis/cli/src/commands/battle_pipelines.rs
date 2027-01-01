//! `battle FILE pipeline | point | damage`: the ruleset's pipelines, the points handlers change, and the damage they give.

use studio_core::Outcome;
use studio_core::battle::damage::{Battler, DEFAULT_LEVEL, DamageCase, PERCENT};
use studio_core::battle::pipelines::{
   self, default_note, is_engine_default, pipeline_contract, pipeline_names, pipeline_outputs, shown_steps,
};
use studio_core::battle::points::{self, DEFAULT_HOLDER, POINT_KEYS, RESERVED_POINTS, point_names};
use studio_core::compilers::ruleset::{Range, StepKind};
use studio_core::json::{Json, plain};

use super::battle::{MOVES, check_moved, distance, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser, whole_number};

/// How many values a range has.
const RANGE_VALUES: usize = 2;

/// What a range without bounds shows.
const NO_BOUND: &str = "?";

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "pipeline",
      "the ruleset's pipelines: show | reset | step add|remove|move|set",
   );
   actions.commands_named("ACTION");
   let command = actions.command(
      "show",
      "every pipeline, or one pipeline's steps with their analysed ranges",
   );
   command.argument("name").optional();
   command.run(show);

   let command = actions.command(
      "reset",
      "leave an optional pipeline out of the ruleset (the engine's default steps)",
   );
   command.argument("name");
   command.run(reset);
   register_steps(actions.command("step", "change a pipeline's steps: add | remove | move | set"));
   register_points(group.command("point", "the ruleset's points: list | add | remove | set"));
   register_damage(group.command(
      "damage",
      "one hit's damage as the engine computes it (the damage pipeline)",
   ));
}

fn register_steps(actions: &mut Parser) {
   actions.commands_named("ACTION");
   let command = actions.command("add", "insert a let, point or roll step");
   command.argument("name").help("pipeline");
   let kind = command.group(true);

   for (option, metavar, help) in [
      ("--let", "VAR", "a let step setting VAR (needs --expr)"),
      ("--point", "POINT", "a point step running POINT (needs --on)"),
      ("--roll", "VAR", "a roll step drawing VAR (needs --span)"),
   ] {
      command.argument(option).metavar(metavar).within(kind).help(help);
   }

   command.argument("--expr").help("the let's expression");
   command
      .argument("--on")
      .metavar("VAR")
      .help("the variable the point runs on");
   command
      .argument("--span")
      .help("the roll's span expression (draws 0 to span - 1)");
   command
      .argument("--range")
      .exactly(RANGE_VALUES)
      .metavar("LO HI")
      .help("the let's clamp");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_step);

   let command = actions.command("remove", "remove a step");
   command.argument("name").help("pipeline");
   command.argument("index").whole();
   command.run(remove_step);

   let command = actions.command("move", "move a step up or down");
   command.argument("name").help("pipeline");
   command.argument("index").whole();
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_step);

   let command = actions.command("set", "change one key of a step");
   command.argument("name").help("pipeline");
   command.argument("index").whole();
   command.argument("key");
   command.argument("value");
   command.run(set_step);
}

fn register_points(actions: &mut Parser) {
   actions.commands_named("ACTION");
   actions
      .command(
         "list",
         "every point: id, holder, sources, range, and what uses it",
      )
      .run(list_points);

   let command = actions.command("add", "add a point");
   command.argument("name");
   command
      .argument("--holder")
      .default(DEFAULT_HOLDER)
      .help("user, target or self");
   command
      .argument("--sources")
      .default("")
      .help("comma-separated, in the order they run");
   command.argument("--range").exactly(RANGE_VALUES).metavar("LO HI");
   command.run(add_point);

   let command = actions.command("remove", "remove a point nothing uses");
   command.argument("name");
   command.run(remove_point);

   let command = actions.command("set", "change a point's holder, sources or range");
   command.argument("name");
   command.argument("key").choices(POINT_KEYS);
   command.argument("value");
   command.run(set_point);
}

fn register_damage(command: &mut Parser) {
   command.argument("attacker").help("attacking species");
   command.argument("defender").help("defending species");
   command.argument("move");
   command.argument("--level").whole().help(format!(
      "both creatures' level (default {DEFAULT_LEVEL}, at most the rules' level_max)"
   ));
   command
      .argument("--defender-level")
      .whole()
      .help("the defender's level (default: --level)");
   command
      .argument("--roll")
      .whole()
      .default(0)
      .help("damage roll index (0 lowest; larger is clamped to the highest)");
   command.argument("--crit").flag().help("a critical hit");
   command.argument("--weather");
   command.argument("--status").help("the attacker's status");
   command.argument("--spread").flag().help("a spread hit");
   command.argument("--trace").flag().help("print every step");
   command
      .argument("--passive")
      .help("the attacker's passive (default: its species' first)");
   command.argument("--item").help("the attacker's held item");
   command.argument("--trait").help("the attacker's trait");
   command.argument("--defender-trait");
   command
      .argument("--genes")
      .whole()
      .default(0)
      .help("every stat's gene value of both");
   command
      .argument("--training")
      .whole()
      .default(0)
      .help("every stat's training value of both");
   command
      .argument("--hp")
      .whole()
      .default(PERCENT)
      .help("the attacker's HP in percent");
   command.argument("--offense-stage").whole().default(0);
   command.argument("--defense-stage").whole().default(0);

   for (option, help) in [
      ("--volatile", "a volatile on the attacker (repeatable)"),
      ("--defender-volatile", "a volatile on the defender"),
      ("--side", "a side condition on the attacker's side"),
      ("--defender-side", "a side condition on the defender's side"),
   ] {
      command.argument(option).repeats().help(help);
   }

   command
      .argument("--active")
      .whole()
      .help("battlers active on the attacker's side (default 1)");
   command
      .argument("--defender-active")
      .whole()
      .help("battlers active on the defender's side (default 1)");
   command.run(damage);
}

fn interval((low, high): Range) -> String {
   format!("[{low}, {high}]")
}

fn show(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let Some(name) = given.maybe("name") else {
      let ruleset = project.ruleset().data();

      for name in pipeline_names() {
         let contract = pipeline_contract(name)?;
         let default = if is_engine_default(&ruleset, name) {
            format!(" ({})", default_note(name))
         } else {
            String::new()
         };
         println!(
            "{name}: {} steps{default}; inputs {}; outputs {}",
            shown_steps(&ruleset, name).len(),
            contract.inputs.join(", "),
            pipeline_outputs(contract).join(", ")
         );
      }

      return Ok(0);
   };
   let report = project.pipeline_report(name)?;
   let problem = report.problem.filter(|problem| !problem.is_empty());

   if let Some(problem) = &problem
      && report.steps.is_empty()
   {
      println!("error: {problem}");
      return Ok(1);
   }

   let neutral = if report.is_own {
      ""
   } else {
      " (analysed against neutral battle values: the battle data does not compile)"
   };
   let default = if is_engine_default(&project.ruleset().data(), name) {
      format!(" ({})", default_note(name))
   } else {
      String::new()
   };
   println!(
      "{name}: inputs {}{neutral}{default}",
      pipeline_contract(name)?.inputs.join(", ")
   );

   for step in &report.steps {
      let clamp = match (step.range, step.analysed) {
         (Some(_), Some(analysed)) => {
            let engages = if step.clamp_active {
               "can engage"
            } else {
               "never engages"
            };
            format!(" (analysed {}, clamp {engages})", interval(analysed))
         }
         _ => String::new(),
      };
      println!(
         "  [{}] {}  -> {} {}{clamp}",
         step.index,
         step.text,
         step.variable,
         interval(step.bounds)
      );
   }

   if let Some(problem) = &problem {
      println!("error: {problem}");
   }

   Ok(0)
}

/// The bounds of a range as given: whole numbers or names of constants.
fn range_of(given: &Arguments) -> Option<Json> {
   let bound = |text: String| whole_number(&text).map_or(Json::from(text), Json::from);
   let bounds = given.maybe_list("range")?;
   Some(Json::Array(bounds.into_iter().map(bound).collect()))
}

fn add_step(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (kind, variable, text) = if given.maybe("let").is_some() {
      (StepKind::Let, "let", "expr")
   } else if given.maybe("point").is_some() {
      (StepKind::Point, "on", "point")
   } else {
      (StepKind::Roll, "roll", "span")
   };
   let word = |key: &str| given.maybe(key).unwrap_or_default();
   let step = pipelines::make_step(kind, word(variable), word(text), range_of(given).as_ref())?;
   let shown = pipelines::step_text(&step)?;
   let index = project.ruleset().edit("Add step", |ruleset| {
      pipelines::add_step(ruleset, given.text("name"), step, given.maybe_whole("at"))
   })?;
   println!("added step {index}: {shown}");
   save_if_valid(&project)
}

fn reset(given: &Arguments) -> Outcome<u8> {
   let (project, name) = (open(given)?, given.text("name"));
   let was_listed = project.ruleset().edit("Engine default pipeline", |ruleset| {
      pipelines::reset_pipeline(ruleset, name)
   })?;
   let already = if was_listed { "" } else { " (already)" };
   println!("{name}: {}{already}", default_note(name));
   save_if_valid(&project)
}

fn remove_step(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.ruleset().edit("Remove step", |ruleset| {
      pipelines::remove_step(ruleset, given.text("name"), given.whole("index"))
   })?;
   save_if_valid(&project)
}

fn move_step(given: &Arguments) -> Outcome<u8> {
   let (project, index) = (open(given)?, given.whole("index"));
   let moves_down = distance(given) > 0;
   let has_moved = project.ruleset().edit("Move step", |ruleset| {
      pipelines::move_step(ruleset, given.text("name"), index, moves_down)
   })?;

   check_moved(has_moved, &format!("step {index}"), given)?;
   save_if_valid(&project)
}

fn set_step(given: &Arguments) -> Outcome<u8> {
   let (project, key) = (open(given)?, given.text("key"));
   let value = if key == "range" {
      json_value(given.text("value"))
   } else {
      given.text("value").into()
   };
   project.ruleset().edit("Set step", |ruleset| {
      pipelines::set_step(ruleset, given.text("name"), given.whole("index"), key, &value)
   })?;
   save_if_valid(&project)
}

/// Words with commas between them, or a word for none.
fn joined(words: &[String], none: &str) -> String {
   if words.is_empty() {
      none.to_string()
   } else {
      words.join(", ")
   }
}

fn list_points(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;

   for point in project.point_catalog() {
      let sources: Vec<String> = point.sources.iter().map(plain).collect();
      let bound = |index: usize| point.range.get(index).map_or(NO_BOUND.to_string(), plain);
      println!(
         "{} {}: holder {}, sources {}, range [{}, {}]; used by {}",
         point.id,
         point.name,
         point.holder,
         joined(&sources, "none"),
         bound(0),
         bound(1),
         joined(&project.point_users(&point.name), "nothing")
      );
   }

   let names = point_names(&project.ruleset().data());

   for (name, note) in RESERVED_POINTS {
      let is_declared = names.iter().any(|own| own == name);
      println!(
         "{name}: {note}{}",
         if is_declared { "" } else { " (not declared)" }
      );
   }

   Ok(0)
}

/// Sources as given: a JSON list, or names with commas between them.
fn sources_of(text: &str) -> Json {
   let value = json_value(text);

   if value.as_array().is_some() {
      return value;
   }

   Json::array(text.split(',').map(str::trim).filter(|name| !name.is_empty()))
}

fn add_point(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let sources = sources_of(given.text("sources"));
   project.ruleset().edit("Add point", |ruleset| {
      points::add_point(
         ruleset,
         given.text("name"),
         given.text("holder"),
         &sources,
         range_of(given).as_ref(),
      )
   })?;
   save_if_valid(&project)
}

fn remove_point(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.remove_point(given.text("name"), "Remove point")?;
   save_if_valid(&project)
}

fn set_point(given: &Arguments) -> Outcome<u8> {
   let (project, key) = (open(given)?, given.text("key"));
   let value = match key {
      "sources" => sources_of(given.text("value")),
      "range" => json_value(given.text("value")),
      _ => given.text("value").into(),
   };
   project.ruleset().edit("Set point", |ruleset| {
      points::set_point(ruleset, given.text("name"), key, &value)
   })?;
   save_if_valid(&project)
}

fn damage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let level = given
      .maybe_whole("level")
      .unwrap_or_else(|| DEFAULT_LEVEL.min(project.level_max()));
   let word = |name: &str| given.maybe(name).map(str::to_string);
   let case = DamageCase {
      attacker: Battler {
         species: given.text("attacker").to_string(),
         level,
         own_trait: word("trait"),
         passive: word("passive"),
         status: word("status"),
         item: word("item"),
         volatiles: given.list("volatile"),
         side_conditions: given.list("side"),
         side_active: given.maybe_whole("active"),
      },
      defender: Battler {
         species: given.text("defender").to_string(),
         level: given.maybe_whole("defender_level").unwrap_or(level),
         own_trait: word("defender_trait"),
         volatiles: given.list("defender_volatile"),
         side_conditions: given.list("defender_side"),
         side_active: given.maybe_whole("defender_active"),
         ..Battler::default()
      },
      move_name: given.text("move").to_string(),
      roll: given.whole("roll"),
      is_critical: given.flag("crit"),
      is_spread: given.flag("spread"),
      weather: word("weather"),
      genes: given.whole("genes"),
      training: given.whole("training"),
      hp_percent: given.whole("hp"),
      offense_stage: given.whole("offense_stage"),
      defense_stage: given.whole("defense_stage"),
   };
   let trace = project.damage_trace(&case)?;

   if given.flag("trace") {
      trace.lines().iter().for_each(|line| println!("{line}"));
   } else {
      println!("{}", trace.damage);
   }

   Ok(0)
}

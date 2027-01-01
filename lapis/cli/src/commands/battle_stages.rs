//! `battle FILE stage` and `battle FILE tier`: the stages of battlers, and the tiers and settings of the type chart.

use studio_core::Outcome;
use studio_core::battle::structure::stages::{NewStage, PREVIEW_VALUE, STAGE_FIELDS, StageMode};
use studio_core::battle::structure::tiers::{CHART_OPTIONS, NewTier, TIER_FIELDS};
use studio_core::json::{Json, repr_text};

use super::battle::{MOVES, check_moved, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The fields of a stage whose values are texts, also when they read as numbers.
const TEXT_FIELDS: [&str; 3] = ["label", "stat", "formula"];

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_stages(group);
   register_tiers(group);
}

fn register_stages(group: &mut Parser) {
   let actions = group.command(
      "stage",
      "the stages: list | add | remove | move | rename | set | mode | entry | preview",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the stages in index order, and the stage budget")
      .run(list_stages);

   let command = actions.command("add", "add a stage (x1; a crit stage gets never-odds)");
   command.argument("kind").help("stat, accuracy, evasion or crit");
   command
      .argument("--name")
      .help("its name (default: the stat's name, else the kind)");
   command.argument("--stat").help("the stat (kind stat)");
   command.argument("--range").exactly(2).whole().metavar("LO HI");
   command
      .argument("--label")
      .help("in-game text (default: the stat's label, else the name)");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_stage);

   let command = actions.command("remove", "remove a stage no effect logic names");
   command.argument("name");
   command.run(remove_stage);

   let command = actions.command("move", "move a stage up or down (its index)");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_stage);

   let command = actions.command("rename", "rename a stage and the effect logic naming it");
   command.argument("old");
   command.argument("new");
   command.run(rename_stage);

   let command = actions.command(
      "set",
      "change a stage: KEY one of label, stat, range, table, formula; VALUE JSON (null: the default)",
   );
   command.argument("name");
   command.argument("key").choices(STAGE_FIELDS);
   command.argument("value");
   command.run(set_stage);

   let command = actions.command(
      "mode",
      "how a stage scales: by a table, a named formula, or not at all",
   );
   command.argument("name");
   command.argument("mode").choices(StageMode::WORDS);
   command
      .argument("formula")
      .optional()
      .help("the named formula (mode formula)");
   command.run(set_mode);

   let command = actions.command(
      "entry",
      "set one table entry: STAGE (a value of the range) VALUE (num/den; n/m odds)",
   );
   command.argument("name");
   command.argument("stage").whole();
   command.argument("value");
   command.run(set_entry);

   let command = actions.command(
      "preview",
      "what the stage does at each value (the engine's evaluator)",
   );
   command.argument("name");
   command
      .argument("--value")
      .whole()
      .default(PREVIEW_VALUE)
      .help("the value scaled");
   command.run(preview);
}

fn register_tiers(group: &mut Parser) {
   let actions = group.command(
      "tier",
      "the type chart's tiers and settings: list | add | remove | move | rename | set | option",
   );
   actions.commands_named("ACTION");
   actions
      .command(
         "list",
         "the tiers, the chart settings and the cells that are not the default",
      )
      .run(list_tiers);

   let command = actions.command(
      "add",
      "add a tier: scaling (--q8, default 256 = x1) or decisive (--decisive)",
   );
   command.argument("name");
   command.argument("--q8").whole().help("the Q8 factor (256 = x1)");
   command.argument("--decisive").help("zero (no effect) or ko");
   command
      .argument("--message")
      .help("a decisive tier's engine message key");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_tier);

   let command = actions.command("remove", "remove a tier (cells naming it need --to)");
   command.argument("name");
   command
      .argument("--to")
      .help("the tier the cells (and the default) naming it take");
   command.run(remove_tier);

   let command = actions.command("move", "move a tier up or down the list");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_tier);

   let command = actions.command("rename", "rename a tier; the cells and the default follow");
   command.argument("old");
   command.argument("new");
   command.run(rename_tier);

   let command = actions.command(
      "set",
      "change a tier: KEY one of q8, decisive, message, shade; VALUE JSON (null: none)",
   );
   command.argument("name");
   command.argument("key").choices(TIER_FIELDS);
   command.argument("value");
   command.run(set_tier);

   let command = actions.command(
      "option",
      "change a chart setting: KEY one of combine, default, types_per_species, added_types, above, below; VALUE JSON \
       (null: the engine's default)",
   );
   command.argument("key").choices(CHART_OPTIONS);
   command.argument("value");
   command.run(set_option);
}

// -- stages -----------------------------------------------------------------------------------------------------------

fn list_stages(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.stage_lines()?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_stage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let range = given.maybe_wholes("range").unwrap_or_default();
   let new = NewStage {
      kind: given.text("kind"),
      name: given.maybe("name"),
      stat: given.maybe("stat"),
      range: range.try_into().ok(),
      index: given.maybe_whole("at"),
      label: given.maybe("label"),
   };
   let place = project.step("Add stage", || project.add_stage(&new, &project.targets()?))?;
   let names = project.stage_names();
   println!("added stage {} at {place}", repr_text(&names[place]));
   save_if_valid(&project)
}

fn remove_stage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove stage", || {
      project.remove_stage(given.text("name"))
   })
}

fn move_stage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move stage", || project.move_stage(name, distance(given)))?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn rename_stage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename stage", || {
      project.rename_stage(given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} reference(s) updated");
   save_if_valid(&project)
}

fn set_stage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (key, text) = (given.text("key"), given.text("value"));
   let value = match json_value(text) {
      Json::Null => Json::Null,
      _ if TEXT_FIELDS.contains(&key) => text.into(),
      value => value,
   };
   edit_and_save(&project, "Set stage", || {
      project.set_stage_field(given.text("name"), key, &value)
   })
}

fn set_mode(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let mode = StageMode::of(given.text("mode"))?;
   let known = project.stage_formulas();
   edit_and_save(&project, "Stage mode", || {
      project.set_stage_mode(given.text("name"), mode, given.maybe("formula"), Some(&known))
   })
}

fn set_entry(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let at = given.whole("stage");
   edit_and_save(&project, "Stage table", || {
      project.set_stage_entry(given.text("name"), at, &json_value(given.text("value")))
   })
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let number = given.whole("value");

   for row in open(given)?.stage_preview(given.text("name"), number)? {
      let value = if row.value == 0 {
         "0".to_string()
      } else {
         format!("{:+}", row.value)
      };
      println!("{value} {}: {}", row.how, row.result);
   }

   Ok(0)
}

// -- tiers ------------------------------------------------------------------------------------------------------------

fn list_tiers(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.chart_lines();
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_tier(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let new = NewTier {
      name: given.text("name"),
      q8: given.maybe_whole("q8"),
      decisive: given.maybe("decisive"),
      message: given.maybe("message"),
      index: given.maybe_whole("at"),
   };
   let place = project.step("Add tier", || project.add_tier(&new))?;
   println!("added tier {} at {place}", repr_text(new.name));
   save_if_valid(&project)
}

fn remove_tier(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let replacement = given.maybe("to");
   let count = project.step("Remove tier", || {
      project.remove_tier(given.text("name"), replacement)
   })?;

   if count > 0 {
      println!("{count} cell(s) now name {}", replacement.unwrap_or_default());
   }

   save_if_valid(&project)
}

fn move_tier(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move tier", || project.move_tier(name, distance(given)))?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn rename_tier(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename tier", || {
      project.rename_tier(given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} cell(s) updated");
   save_if_valid(&project)
}

fn set_tier(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Set tier", || {
      project.set_tier_field(
         given.text("name"),
         given.text("key"),
         &json_value(given.text("value")),
      )
   })
}

fn set_option(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Chart setting", || {
      project.set_chart_option(given.text("key"), &json_value(given.text("value")))
   })
}

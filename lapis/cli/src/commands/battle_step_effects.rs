//! `battle FILE step-effect`: what happens every few steps.

use studio_core::battle::structure::step_effects::{HOOK, NEW_EVERY};
use studio_core::compilers::battle::field::STEP_MOMENTS;
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, distance, edit_and_save, open, save_if_valid};
use super::battle_generation::number;
use crate::parser::{Arguments, Parser};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "step-effect",
      "step effects: list | add | remove | rename | move | set | message | handlers",
   );
   actions.commands_named("ACTION");
   actions.command("list", "every step effect").run(list);

   let command = actions.command("add", "add a step effect");
   command.argument("name");
   command
      .argument("--every")
      .whole()
      .default(NEW_EVERY)
      .help("steps between two runs");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add step effect", || {
         project
            .add_step_effect(given.text("name"), given.whole("every"), given.maybe_whole("at"))
            .map(drop)
      })
   });

   let command = actions.command("remove", "remove a step effect");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove step effect", || {
         project.remove_step_effect(given.text("name"))
      })
   });

   let command = actions.command("rename", "rename a step effect; effect logic and scripts follow");
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a step effect up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Move step effect", || {
         project.move_step_effect(given.text("name"), distance(given))
      })
   });

   let command = actions.command("set", "one of a step effect's keys");
   command.argument("name");
   command
      .argument("key")
      .choices(["label", "every", "damage", "script"]);
   command.argument("value");
   command.run(set);

   let command = actions.command("message", "the battle message queued at a moment");
   command.argument("name");
   command.argument("moment").choices(STEP_MOMENTS);
   command
      .argument("key")
      .optional()
      .help("a battle message (left out: none)");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Step effect message", || {
         project.set_step_message(given.text("name"), given.text("moment"), given.maybe("key"))
      })
   });

   actions
      .command("handlers", "the logic running on steps")
      .run(handlers);
}

fn list(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.step_effect_lines()?;

   if lines.is_empty() {
      println!("no step effects");
   }

   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let (old, new) = (given.text("old"), given.text("new"));
   let project = open(given)?;
   let places = project.step("Rename step effect", || project.rename_step_effect(old, new))?;

   for place in places {
      let prefix = if place.starts_with("structure: ") {
         ""
      } else {
         "logic: "
      };
      println!("{prefix}{place}");
   }

   let status = save_if_valid(&project)?;

   if status == 0 {
      let places = project.follow_step_effect_in_scripts(old, new);
      places.iter().for_each(|place| println!("{place}"));
   }

   Ok(status)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, key, value) = (given.text("name"), given.text("key"), given.text("value"));
   edit_and_save(&project, &format!("Step effect {key}"), || match key {
      "every" => project.set_step_every(name, number(value)?),
      "label" => project.set_step_label(name, value),
      "damage" => project.set_step_damage(name, value),
      "script" => project.set_step_script(name, value),
      _ => refuse!("a step effect has no {key}"),
   })
}

fn handlers(given: &Arguments) -> Outcome<u8> {
   let rows = open(given)?.step_handlers()?;

   if rows.is_empty() {
      println!("no logic runs on steps");
   }

   for row in rows {
      println!("on {HOOK}: {} {} ({})", row.kind, row.name, row.file);
   }

   Ok(0)
}

//! `battle FILE storage`: the boxes that hold the creatures outside the party.

use studio_core::battle::structure::storage::{NEW_COUNT, NEW_SIZE, STORAGE_FIELDS};
use studio_core::json::Json;
use studio_core::{Outcome, refuse};

use super::battle::{edit_and_save, open};
use crate::parser::{Arguments, Parser};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "storage",
      "the storage boxes: show | enable | disable | set | names | rename",
   );
   actions.commands_named("ACTION");

   let command = actions.command("show", "the boxes, the budget and the save image");
   command.argument("--platform");
   command.run(show);

   let command = actions.command("enable", "give the structure storage boxes");
   command.argument("--boxes").whole().default(NEW_COUNT);
   command.argument("--size").whole().default(NEW_SIZE);
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Enable storage", || {
         project.enable_storage(given.whole("boxes"), given.whole("size"))
      })
   });

   actions
      .command("disable", "take the storage boxes out")
      .run(|given| {
         let project = open(given)?;
         edit_and_save(&project, "Disable storage", || project.disable_storage())
      });

   let command = actions.command("set", "box_count or box_size");
   command.argument("field").choices(STORAGE_FIELDS);
   command.argument("value").whole();
   command.run(|given| {
      let project = open(given)?;
      let field = given.text("field");
      edit_and_save(&project, &format!("Storage {field}"), || {
         project.set_storage_field(field, given.whole("value"))
      })
   });

   let command = actions.command(
      "names",
      "the box names: a pattern with {n}, or --list of every box's",
   );
   command.argument("pattern").optional();
   command.argument("--list").some().metavar("NAME");
   command.run(set_names);

   let command = actions.command("rename", "name one box");
   command.argument("box").whole();
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Rename box", || {
         project.rename_box(given.whole("box"), given.text("name"))
      })
   });
}

fn show(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let platform = given.maybe("platform").filter(|name| !name.is_empty());
   let targets = match platform {
      Some(platform) => vec![platform.to_string()],
      None => project.targets()?,
   };
   let lines = project.storage_lines(&targets)?;
   lines.iter().for_each(|line| println!("{line}"));
   println!("{}", project.save_report(platform)?.text);
   Ok(0)
}

fn set_names(given: &Arguments) -> Outcome<u8> {
   let names = match (given.maybe("pattern"), given.maybe_list("list")) {
      (Some(pattern), None) => Json::from(pattern),
      (None, Some(names)) => Json::array(names),
      _ => refuse!("storage names takes a PATTERN or --list NAME ..."),
   };
   let project = open(given)?;
   edit_and_save(&project, "Storage names", || project.set_box_names(names))
}

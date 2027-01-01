//! `battle FILE message`: the battle's messages, the engine's and its own.

use studio_core::battle::messages::most_game_messages;
use studio_core::json::{Json, repr, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{edit_and_save, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// What stands for a number or a text that is not there.
const ABSENT: &str = "-";

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let group = group.command(
      "message",
      "the battle's messages (the engine's and its own): list | show | set | add | remove | rename",
   );
   group.commands_named("ACTION");
   group
      .command("list", "every message in message id order")
      .run(list);

   let command = group.command("show", "one message's text and what names it");
   command.argument("key");
   command.run(show);

   let command = group.command("set", "set a message's text");
   command.argument("key");
   command.argument("text");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Set message", || {
         project.set_message(given.text("key"), given.text("text"))
      })
   });

   let command = group.command("add", "add an optional engine message or one of the battle's own");
   command.argument("key");
   command
      .argument("text")
      .optional()
      .help("its text (default: the template's, or empty)");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add message", || {
         project
            .add_message(given.text("key"), given.maybe("text"))
            .map(drop)
      })
   });

   let command = group.command("remove", "remove a message nothing names (not a required one)");
   command.argument("key");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove message", || {
         project.remove_message(given.text("key"))
      })
   });

   let command = group.command("rename", "rename a message of the battle's own; its uses follow");
   command.argument("old");
   command.argument("new");
   command.run(rename);
}

fn shown(text: Option<&Json>) -> String {
   text.map_or(ABSENT.to_string(), repr)
}

fn list(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;

   for row in project.messages() {
      let id = row.id.map_or(ABSENT.to_string(), |id| id.to_string());
      let takes: Vec<String> = row.arguments.iter().map(|name| format!("{{{name}}}")).collect();
      println!(
         "{id:>3} {:<8} {}  [{}]  {}",
         row.kind.word(),
         row.key,
         takes.join(" "),
         shown(row.text.as_ref())
      );
   }

   println!(
      "{} of at most {} messages of the battle's own",
      project.game_messages().len(),
      most_game_messages()
   );
   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let key = given.text("key");
   let Some(row) = project.messages().into_iter().find(|row| row.key == key) else {
      refuse!("no message {}", repr_text(key));
   };
   println!("{} ({}): {}", row.key, row.kind.word(), shown(row.text.as_ref()));

   for place in project.message_users(key)? {
      println!("   used by {place}");
   }

   Ok(0)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let followed = project.step("Rename message", || {
      project.rename_message(given.text("old"), given.text("new"))
   })?;

   for place in followed {
      println!("followed: {place}");
   }

   save_if_valid(&project)
}

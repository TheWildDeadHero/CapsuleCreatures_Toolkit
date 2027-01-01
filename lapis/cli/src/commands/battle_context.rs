//! `battle FILE context`: the names effect logic compares what a battle is about with.

use std::path::Path;

use studio_core::Outcome;
use studio_core::battle::structure::battle_context::{WORLD_LISTS, read_world};
use studio_core::compilers::battle::context::LISTS;

use super::battle::{open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "context",
      "the battle context's names: show | set | rename | uses | clear | from-world | check",
   );
   actions.commands_named("ACTION");
   actions.command("show", "every list").run(show);

   let command = actions.command("set", "a list's names in order");
   command.argument("list").choices(LISTS);
   command.argument("names").any().metavar("NAME");
   command.run(set);

   let command = actions.command("rename", "rename a name (the logic and the plugins' data follow)");
   command.argument("list").choices(LISTS);
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("uses", "where a name is used");
   command.argument("list").choices(LISTS);
   command.argument("name");
   command.run(uses);

   let command = actions.command("clear", "take a list out");
   command.argument("list").choices(LISTS);
   command.run(clear);

   let command = actions.command("from-world", "copy the world's encounter methods and map kinds");
   command.argument("world").help("the world manifest (world.json)");
   command.run(from_world);

   let command = actions.command("check", "compare the world lists with a world's");
   command.argument("world").help("the world manifest (world.json)");
   command.run(check);
}

fn show(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.context_lines();
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (list, names) = (given.text("list"), given.list("names"));
   project.step(&format!("Battle context {list}"), || {
      project.set_context_list(list, Some(&names))
   })?;
   save_if_valid(&project)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (list, old, new) = (given.text("list"), given.text("old"), given.text("new"));
   let followed = project.step(&format!("Rename {list} {old}"), || {
      project.rename_in_context(list, old, new)
   })?;
   followed.iter().for_each(|place| println!("followed: {place}"));
   println!("renamed {old} to {new} ({} place(s) followed)", followed.len());

   if WORLD_LISTS.contains(&list) {
      println!("note: the world names its own list: rename it there too (context check WORLD)");
   }

   save_if_valid(&project)
}

fn uses(given: &Arguments) -> Outcome<u8> {
   let (list, name) = (given.text("list"), given.text("name"));
   let found = open(given)?.context_uses(list, name)?;
   found.iter().for_each(|place| println!("{place}"));

   if found.is_empty() {
      println!("nothing uses {list} {name}");
   }

   Ok(0)
}

fn clear(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let list = given.text("list");
   project.step(&format!("Clear battle context {list}"), || {
      project.set_context_list(list, None)
   })?;
   save_if_valid(&project)
}

fn from_world(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let world = read_world(Path::new(given.text("world")))?;
   let changed = project.step("Battle context from the world", || {
      project.context_from_world(&world)
   })?;

   if changed.is_empty() {
      println!("changed: nothing");
      return Ok(0);
   }

   println!("changed: {}", changed.join(", "));
   save_if_valid(&project)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let problems = project.context_problems(&read_world(Path::new(given.text("world")))?);

   if problems.is_empty() {
      println!("the battle context agrees with the world");
      return Ok(0);
   }

   problems.iter().for_each(|problem| println!("{problem}"));
   Ok(1)
}

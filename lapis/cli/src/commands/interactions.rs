//! `capsule-studio interactions ...`: which scripts run when the player faces cells of a behavior.

use studio_core::json::Json;
use studio_core::worlds::{World, interactions};
use studio_core::{Outcome, refuse};

use super::field_rules::{DIRECTIONS, step};
use super::world::open;
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Status of a check that found a rule the build refuses.
const REFUSED: u8 = 1;

/// The word that takes a condition away.
const REMOVE: &str = "-";

/// The words of a switch; the first is on.
const SWITCH: [&str; 2] = ["on", "off"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "interactions",
      "the world's cell interaction rules: facing a cell of a behavior runs a script",
   );
   group.argument("world");
   group.commands_named("ACTION");
   group
      .command(
         "list",
         "the rules in the order they are tried, and the behaviors they pick from",
      )
      .run(list);
   group
      .command(
         "check",
         "what the build's map compiler refuses, and rules that never run",
      )
      .run(check);

   let command = group.command("add", "add a rule (last, or --at INDEX)");
   command.argument("behavior").help("the faced cell's behavior");
   command.argument("script").help("the script it starts");
   command.argument("--at").whole().help("its place in the order");
   condition_arguments(command);
   command.run(add);

   let command = group.command(
      "set",
      "change a rule's behavior, script or conditions (- removes one)",
   );
   command.argument("index").whole();
   command.argument("--behavior");
   command.argument("--script");
   condition_arguments(command);
   command.run(set);

   let command = group.command("remove", "remove a rule");
   command.argument("index").whole();
   command.run(|given| {
      let index = given.whole("index");
      change(given, "Remove interaction", |world| {
         interactions::remove(world, index)
      })?;
      println!("rule {index} removed");
      Ok(DONE)
   });

   let command = group.command("move", "move a rule up (tried earlier) or down");
   command.argument("index").whole();
   command.argument("direction").choices(DIRECTIONS);
   command.run(|given| {
      let index = given.whole("index");
      let (_, place) = change(given, "Move interaction", |world| {
         interactions::shift(world, index, step(given))
      })?;
      println!("rule {index} is now {place}");
      Ok(DONE)
   });
}

fn condition_arguments(command: &mut Parser) {
   command
      .argument("--facing")
      .help("the direction the player faces (- any)");
   command.argument("--vehicle").help("the movement mode (- any)");
   command
      .argument("--flag")
      .help("a flag that must be set (- none)");
   command
      .argument("--same-level")
      .choices(SWITCH)
      .help("the faced level must be the cell's");
   command
      .argument("--after-actions")
      .choices(SWITCH)
      .help("tried only after the field actions had nothing");
}

/// The conditions a command gives; null takes one away.
fn conditions(given: &Arguments) -> Vec<(&'static str, Json)> {
   let named = interactions::NAMED_CONDITIONS.into_iter().filter_map(|key| {
      let value = given.maybe(key)?;
      Some((key, if value == REMOVE { Json::Null } else { value.into() }))
   });
   let switches = interactions::SWITCHES
      .into_iter()
      .filter_map(|key| Some((key, (given.maybe(key)? == SWITCH[0]).into())));
   named.chain(switches).collect()
}

/// Changes the rules, saves the world and prints what the build would say.
fn change<T>(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&mut Json) -> Outcome<T>,
) -> Outcome<(World, T)> {
   let world = open(given)?;
   let result = world.file().edit(label, change)?;
   world.save_all()?;
   interactions::problems(&world)
      .iter()
      .for_each(|line| println!("{line}"));
   Ok((world, result))
}

fn print_rule(world: &World, index: usize) {
   if let Some(rule) = interactions::rules(&world.file().data()).get(index) {
      println!("{index}: {}", interactions::describe(rule));
   }
}

fn list(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let data = world.file().data();
   let lines = interactions::lines(&data);

   if lines.is_empty() {
      println!("no rules");
   }

   lines.iter().for_each(|line| println!("{line}"));
   println!("behaviors: {}", interactions::behavior_names(&data).join(", "));
   Ok(DONE)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let found = interactions::problems(&open(given)?);

   if found.is_empty() {
      println!("the rules compile");
   }

   found.iter().for_each(|line| println!("{line}"));
   let is_refused = found.iter().any(|line| line.starts_with("error"));
   Ok(if is_refused { REFUSED } else { DONE })
}

fn add(given: &Arguments) -> Outcome<u8> {
   let mut fields = conditions(given);
   fields.push(("behavior", given.text("behavior").into()));
   fields.push(("script", given.text("script").into()));
   let (world, place) = change(given, "Add interaction", |world| {
      interactions::add(world, &fields, given.maybe_whole("at"))
   })?;
   print_rule(&world, place);
   Ok(DONE)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let mut fields = conditions(given);

   for key in interactions::REQUIRED {
      if let Some(value) = given.maybe(key) {
         fields.push((key, value.into()));
      }
   }

   if fields.is_empty() {
      refuse!("give the fields to change (--behavior, --script, --facing ...)");
   }

   let index = given.whole("index");
   let (world, ()) = change(given, "Interaction", |world| {
      interactions::set(world, index, &fields)
   })?;
   print_rule(&world, usize::try_from(index).unwrap_or_default());
   Ok(DONE)
}

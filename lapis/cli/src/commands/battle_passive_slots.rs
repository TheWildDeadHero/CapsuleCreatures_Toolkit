//! `battle FILE passive-slot`: how many passives a species can have, and which of them creatures roll.

use studio_core::battle::BattleProject;
use studio_core::json::repr_text;
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, edit_and_save, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The word that turns something on.
pub const ON: &str = "on";

/// The words that turn something on and off.
pub const SWITCH: [&str; 2] = [ON, "off"];

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   const FORCE_HELP: &str = "even though saved records keep their slot numbers";
   let actions = group.command(
      "passive-slot",
      "the passive slots per species: list | add | remove | rename | move | rolled",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "every passive slot and the budget")
      .run(list);

   let command = actions.command("add", "add a passive slot");
   command.argument("name");
   command
      .argument("--fixed")
      .flag()
      .help("the generation list never rolls it (data or logic gives it, like a hidden passive)");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add);

   let command = actions.command(
      "remove",
      "remove a passive slot (species' passives in it go; members fall back)",
   );
   command.argument("name");
   command.argument("--force").flag().help(FORCE_HELP);
   command.run(remove);

   let command = actions.command("rename", "rename a passive slot; members naming it follow");
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a passive slot up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.argument("--force").flag().help(FORCE_HELP);
   command.run(shift);

   let command = actions.command("rolled", "whether the generation list may roll a slot");
   command.argument("name");
   command.argument("value").choices(SWITCH);
   command.run(set_rolled);
}

/// Says what the change does to saved games; refuses it unless it is forced.
fn check_saved_records(project: &BattleProject, given: &Arguments, distance: Option<isize>) -> Outcome<()> {
   let Some(warning) = project.passive_slot_warning(given.text("name"), distance)? else {
      return Ok(());
   };

   if !given.flag("force") {
      refuse!("{warning} (not changed; --force to change it anyway)");
   }

   println!("warning: {warning}");
   Ok(())
}

fn list(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.passive_slot_lines()?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let index = project.step("Add passive slot", || {
      project.add_passive_slot(name, !given.flag("fixed"), given.maybe_whole("at"))
   })?;
   println!("added passive slot {} at {index}", repr_text(name));
   save_if_valid(&project)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   check_saved_records(&project, given, None)?;
   let lost = project.step("Remove passive slot", || {
      project.remove_passive_slot(given.text("name"))
   })?;
   lost.iter().for_each(|line| println!("lost the slot: {line}"));
   save_if_valid(&project)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename passive slot", || {
      project.rename_passive_slot(given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} member(s) updated");
   save_if_valid(&project)
}

fn shift(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   check_saved_records(&project, given, Some(distance(given)))?;
   let is_moved = project.step("Move passive slot", || {
      project.move_passive_slot(name, distance(given))
   })?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn set_rolled(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Passive slot rolled", || {
      project.set_passive_slot_rolled(given.text("name"), given.text("value") == ON)
   })
}

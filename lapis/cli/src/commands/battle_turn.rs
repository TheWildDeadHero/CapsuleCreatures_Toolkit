//! `battle FILE format` and `battle FILE turn`: where battlers stand, and how a turn runs.

use studio_core::battle::Kind;
use studio_core::battle::structure::formats::{FORMAT_FIELDS, Standing};
use studio_core::battle::structure::turns::{TURN_CHOICES, TURN_PARTS};
use studio_core::compilers::battle::turn::END_PHASES;
use studio_core::json::repr_text;
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The word that puts the engine's own back.
pub const NULL_WORD: &str = "null";

/// A word, or nothing for [`NULL_WORD`].
pub fn unless_null(text: &str) -> Option<&str> {
   Some(text).filter(|text| *text != NULL_WORD)
}

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_formats(group);
   register_turn(group);
}

fn register_formats(group: &mut Parser) {
   let actions = group.command(
      "format",
      "battle formats: list | add | remove | rename | move | sides | place | stand | stands | set",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the formats with their geometry")
      .run(list_formats);

   let command = actions.command("add", "add a format (two sides of one position, or --copy)");
   command.argument("name");
   command.argument("--copy").help("the format to copy");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_format);

   let command = actions.command("remove", "remove a format nothing names");
   command.argument("name");
   command.run(remove_format);

   let command = actions.command("rename", "rename a format; references follow");
   command.argument("old");
   command.argument("new");
   command.run(rename_format);

   let command = actions.command("move", "move a format up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_format);

   let command = actions.command("sides", "positions per side, numbered side by side");
   command.argument("name");
   command.argument("counts").whole().some();
   command.run(set_sides);

   for (word, help, what) in [
      ("place", "a position's screen place", Standing::Position),
      ("stand", "where a side's presenters stand", Standing::Presenters),
   ] {
      let command = actions.command(word, help);
      command.argument("name");
      ["index", "x", "y"].iter().for_each(|name| {
         command.argument(name).whole();
      });
      command.run(move |given| set_place(given, what));
   }

   let command = actions.command("stands", "drop the format's own stands (--clear)");
   command.argument("name");
   command.argument("--clear").flag().required();
   command.run(clear_stands);

   let command = actions.command("set", "range, party_max or on_target_fainted (null: the default)");
   command.argument("name");
   command.argument("key").choices(FORMAT_FIELDS);
   command.argument("value");
   command.run(set_format);
}

fn register_turn(group: &mut Parser) {
   let actions = group.command(
      "turn",
      "the turn structure: show | bracket | set | order | phase | reset",
   );
   actions.commands_named("ACTION");
   actions
      .command("show", "the turn structure ((default): the engine's)")
      .run(show_turn);

   let command = actions.command(
      "bracket",
      "an action bracket: a number, 'priority' (move) or null",
   );
   command.argument("name");
   command.argument("value");
   command.run(set_bracket);

   let command = actions.command("set", "the tie rule or a switching order (null: the default)");
   command.argument("key").choices(TURN_CHOICES.map(|(key, _)| key));
   command.argument("value");
   command.run(set_choice);

   let command = actions.command(
      "order",
      "the hook dispatch order: SOURCE up|down, --set S..., --default",
   );
   command.argument("source").optional();
   command
      .argument("direction")
      .optional()
      .choices(MOVES.map(|(word, _)| word));
   command
      .argument("--set")
      .some()
      .dest("order")
      .help("every source once, in order");
   command.argument("--default").flag().help("the engine's order");
   command.run(set_order);

   register_phases(actions);

   let command = actions.command("reset", "give a part back to the engine's default");
   command.argument("part").choices(TURN_PARTS);
   command.run(reset_turn);
}

fn register_phases(turn: &mut Parser) {
   let actions = turn.command(
      "phase",
      "end-of-turn phases: add | remove | move | sources | each",
   );
   actions.commands_named("ACTION");

   let command = actions.command("add", "add a phase");
   command.argument("phase").metavar("RUN").help(format!(
      "{} (`turn show` says what each runs)",
      END_PHASES.join(", ")
   ));
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_phase);

   let command = actions.command("remove", "remove a phase the engine does not need");
   command.argument("index").whole();
   command.run(remove_phase);

   let command = actions.command("move", "move a phase earlier or later");
   command.argument("index").whole();
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_phase);

   let command = actions.command(
      "sources",
      "a battlers phase's sources (none given: the effect order)",
   );
   command.argument("index").whole();
   command.argument("names").any();
   command.run(set_phase_sources);

   let command = actions.command("each", "for whom a sides / field phase runs (null: the default)");
   command.argument("index").whole();
   command.argument("value");
   command.run(set_phase_each);
}

// -- formats ----------------------------------------------------------------------------------------------------------

fn list_formats(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.format_lines();
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_format(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = project.step("Add format", || {
      project.add_format(given.text("name"), given.maybe("copy"), given.maybe_whole("at"))
   })?;
   println!("added format {}", repr_text(&name));
   save_if_valid(&project)
}

fn remove_format(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove format", || {
      project.remove_format(given.text("name"))
   })
}

fn rename_format(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename format", || {
      project.rename_entry(Kind::Formats, given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} reference(s) updated");
   save_if_valid(&project)
}

fn move_format(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Move format", || {
      let formats = Kind::Formats;
      project
         .move_entry(formats, given.text("name"), distance(given))
         .map(|_| ())
   })
}

fn set_sides(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Format sides", || {
      let counts = given.maybe_wholes("counts").unwrap_or_default();
      project.set_format_sides(given.text("name"), &counts)
   })
}

fn set_place(given: &Arguments, what: Standing) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Format place", || {
      let spot = (given.whole("x"), given.whole("y"));
      project.set_format_place(given.text("name"), what, given.whole("index"), spot)
   })
}

fn clear_stands(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Format stands", || {
      project.clear_format_stands(given.text("name")).map(|_| ())
   })
}

fn set_format(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let key = given.text("key");
   edit_and_save(&project, &format!("Format {key}"), || {
      project.set_format_field(given.text("name"), key, json_value(given.text("value")))
   })
}

// -- the turn ---------------------------------------------------------------------------------------------------------

fn show_turn(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.turn_lines();
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn set_bracket(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Turn bracket", || {
      let value = Some(json_value(given.text("value"))).filter(|value| !value.is_null());
      project.set_bracket(given.text("name"), value.as_ref())
   })
}

fn set_choice(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let key = given.text("key");
   edit_and_save(&project, &format!("Turn {key}"), || {
      project.set_turn_choice(key, unless_null(given.text("value")))
   })
}

fn set_order(given: &Arguments) -> Outcome<u8> {
   let source = given.maybe("source");
   let order = given.maybe_list("order");
   let is_default = given.flag("default");
   let ways = [source.is_some(), order.is_some(), is_default];

   if ways.iter().filter(|way| **way).count() != 1 || (source.is_some() && given.maybe("direction").is_none())
   {
      refuse!("give SOURCE up|down, --set S ... or --default");
   }

   let project = open(given)?;
   project.step("Effect order", || match source {
      Some(source) => project.move_effect_source(source, distance(given)).map(|_| ()),
      None => project.set_effect_order(order.as_deref()),
   })?;
   println!("{}", project.turn().effect_order().join(", "));
   save_if_valid(&project)
}

fn add_phase(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let phase = given.text("phase");
   let index = project.step("Add phase", || project.add_phase(phase, given.maybe_whole("at")))?;
   println!("added phase {phase} at {index}");
   save_if_valid(&project)
}

fn remove_phase(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove phase", || {
      project.remove_phase(given.whole("index"))
   })
}

fn move_phase(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Move phase", || {
      project
         .move_phase(given.whole("index"), distance(given))
         .map(|_| ())
   })
}

fn set_phase_sources(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let names = given.list("names");
   let names = Some(names.as_slice()).filter(|names| !names.is_empty());
   edit_and_save(&project, "Phase sources", || {
      project.set_phase_sources(given.whole("index"), names)
   })
}

fn set_phase_each(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Phase each", || {
      project.set_phase_each(given.whole("index"), unless_null(given.text("value")))
   })
}

fn reset_turn(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let is_changed = project.step("Reset turn", || project.reset_turn(given.text("part")))?;
   println!(
      "{}",
      if is_changed {
         "reset"
      } else {
         "already the engine's default"
      }
   );
   save_if_valid(&project)
}

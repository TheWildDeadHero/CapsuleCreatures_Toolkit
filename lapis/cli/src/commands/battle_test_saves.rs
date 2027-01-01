//! `battle FILE testsave`: saves to try a battle with.

use std::path::Path;
use std::rc::Rc;

use studio_core::battle::BattleProject;
use studio_core::battle::test_saves::{HeldCreature, NEW_LEVEL, TestSave, WaitingResult, bytes_of_hex};
use studio_core::{Outcome, refuse};

use super::battle::open;
use crate::parser::{Arguments, Parser};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "testsave",
      "test saves (a bag by pocket): list | new | show | check | put | take | export",
   );
   actions.commands_named("ACTION");
   register_bag(actions);
   register_boxes(actions);
   let command = actions.command("step", "a test save's counter of a step effect");
   command.argument("name").help("the test save");
   command.argument("effect");
   command.argument("steps").whole();
   command.run(set_counter);
   register_nurseries(actions);
   register_game_block(actions);
}

fn register_bag(actions: &mut Parser) {
   actions.command("list", "the game's test saves").run(list);
   let command = actions.command("new", "new a test save");
   command.argument("name");
   command.run(create);
   let command = actions.command("check", "check a test save");
   command.argument("name");
   command.run(check);
   let command = actions.command("show", "a test save's bag");
   command.argument("name");
   command.argument("--json").flag();
   command.run(show);
   let command = actions.command("put", "put items");
   command.argument("name");
   command.argument("item");
   command.argument("count").optional().whole();
   command.run(put);
   let command = actions.command("take", "take items");
   command.argument("name");
   command.argument("item");
   command.argument("count").optional().whole();
   command.run(take);
   let command = actions.command("export", "write the engine save image of the bag");
   command.argument("name");
   command.argument("out");
   command.argument("--platform");
   command.run(export);
}

fn register_boxes(actions: &mut Parser) {
   let boxes = actions.command("box", "a test save's boxed creatures: put | remove | current");
   boxes.argument("name");
   boxes.commands_named("BOX_ACTION");
   let command = boxes.command("put", "box a creature");
   command.argument("species");
   command.argument("level").optional().whole().default(NEW_LEVEL);
   command.argument("--slot").whole();
   command.run(put_creature);
   let command = boxes.command("remove", "take a boxed creature out");
   command.argument("slot").whole();
   command.run(remove_creature);
   let command = boxes.command("current", "the current box");
   command.argument("box").whole();
   command.run(set_current_box);
}

fn register_nurseries(actions: &mut Parser) {
   let command = actions.command("nursery", "a test save's nursery slot");
   command.argument("name").help("the test save");
   command.argument("slot").whole();
   command.argument("species").optional();
   command.argument("--level").whole().default(NEW_LEVEL);
   command
      .argument("--gained")
      .whole()
      .default(0)
      .help("experience gained there");
   command.argument("--clear").flag().help("empty the slot");
   add_home(command);
   command.run(nursery_slot);
   let command = actions.command("nursery-result", "a test save's waiting nursery result");
   command.argument("name").help("the test save");
   command.argument("species").optional();
   command.argument("--level").whole().default(1);
   command
      .argument("--hatch")
      .whole()
      .help("an egg with this hatch counter");
   command.argument("--clear").flag().help("no result waits");
   add_home(command);
   command.run(nursery_result);
   let command = actions.command("egg", "a boxed creature of a test save as an egg");
   command.argument("name").help("the test save");
   command.argument("slot").whole().help("its storage slot");
   command
      .argument("steps")
      .whole()
      .optional()
      .help("its hatch counter");
   command.argument("--clear").flag().help("a creature again");
   command.run(boxed_egg);
}

fn register_game_block(actions: &mut Parser) {
   let blocks = actions.command(
      "game",
      "a test save's game block (the image's Game section): show | set | poke | from-image | clear",
   );
   blocks.argument("name").help("the test save");
   blocks.commands_named("GAME_ACTION");
   blocks
      .command("show", "the block's version, size and bytes")
      .run(show_block);
   let command = blocks.command("set", "the game's version of its block and the block's size");
   command.argument("version").whole();
   command.argument("size").whole();
   command
      .argument("--hex")
      .default("")
      .help("the block's first bytes (the rest zeros)");
   command.run(set_block);
   let command = blocks.command("poke", "bytes at an offset of the block");
   command.argument("offset").whole();
   command.argument("hex");
   command.run(set_bytes);
   let command = blocks.command("from-image", "the Game section of a save file the game wrote");
   command.argument("save_file").metavar("SAVE_FILE");
   command.run(read_block);
   blocks.command("clear", "no Game section").run(clear_block);
}

/// Opens the battle and the test save a command names.
fn open_save(given: &Arguments) -> Outcome<(Rc<BattleProject>, TestSave)> {
   let project = open(given)?;
   let save = TestSave::open(&project, given.text("name"))?;
   Ok((project, save))
}

/// Changes a test save as one step and writes it.
fn change<T>(save: &TestSave, label: &str, change: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
   let result = save.document().step(label, change)?;
   save.document().save()?;
   Ok(result)
}

fn print_save(save: &TestSave) -> Outcome<u8> {
   save.lines()?.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn list(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let names = project.test_save_names();
   names.iter().for_each(|name| println!("{name}"));

   if names.is_empty() {
      println!("(no test saves in {})", project.test_save_folder().display());
   }

   Ok(0)
}

fn create(given: &Arguments) -> Outcome<u8> {
   let save = TestSave::create(&open(given)?, given.text("name"))?;
   println!("wrote {}", save.document().path().display());
   Ok(0)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let problems = open_save(given)?.1.problems()?;
   problems.iter().for_each(|problem| println!("problem: {problem}"));

   if problems.is_empty() {
      println!("ok");
   }

   Ok(u8::from(!problems.is_empty()))
}

fn show(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;

   if given.flag("json") {
      println!("{}", save.json_text());
      return Ok(0);
   }

   print_save(&save)
}

fn put(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let (item, count) = (given.text("item"), given.maybe_whole("count").unwrap_or(1));
   let total = change(&save, "Put items", || save.put(item, count))?;
   println!("{item} x{total}");
   Ok(0)
}

fn take(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let item = given.text("item");
   let left = change(&save, "Take items", || {
      save.take(item, given.maybe_whole("count"))
   })?;
   println!("{item} x{left}");
   Ok(0)
}

fn export(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let out = given.text("out");
   let bytes = save.export(Path::new(out), given.maybe("platform"))?;
   println!("wrote {out} ({bytes} B)");
   Ok(0)
}

/// Changes a test save's boxes, says what was done and shows the save.
fn change_boxes(
   given: &Arguments,
   label: &str,
   edit: impl FnOnce(&TestSave) -> Outcome<String>,
) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let line = change(&save, label, || edit(&save))?;
   println!("{line}");
   Ok(0)
}

fn put_creature(given: &Arguments) -> Outcome<u8> {
   change_boxes(given, "Box creature", |save| {
      let (level, slot) = (given.whole("level"), given.maybe_whole("slot"));
      let slot = save.put_creature(given.text("species"), level, slot)?;
      Ok(format!("slot {slot}"))
   })
}

fn remove_creature(given: &Arguments) -> Outcome<u8> {
   change_boxes(given, "Unbox creature", |save| {
      let creature = save.remove_creature(given.whole("slot"))?;
      Ok(format!("took {}", creature.species))
   })
}

fn set_current_box(given: &Arguments) -> Outcome<u8> {
   change_boxes(given, "Current box", |save| {
      let chosen = given.whole("box");
      save.set_current_box(chosen)?;
      Ok(format!("current box {chosen}"))
   })
}

fn set_counter(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   change(&save, "Step counter", || {
      save.set_counter(given.text("effect"), given.whole("steps"))
   })?;
   save.counter_lines().iter().for_each(|line| println!("{line}"));
   Ok(0)
}

/// Shows what a test save's nurseries hold.
fn print_nurseries(save: &TestSave) -> Outcome<u8> {
   let lines = save.nursery_lines();
   lines.iter().for_each(|line| println!("{line}"));

   if lines.is_empty() {
      println!("an empty nursery");
   }

   save
      .nursery_problems()
      .iter()
      .for_each(|problem| println!("problem: {problem}"));
   Ok(0)
}

fn nursery_slot(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let (slot, home) = (given.whole("slot"), given.maybe("home"));
   change(&save, "Nursery slot", || {
      if given.flag("clear") {
         return save.take_held(slot, home);
      }

      let Some(species) = given.maybe("species") else {
         refuse!("testsave nursery SAVE SLOT SPECIES (or --clear)");
      };
      let creature = HeldCreature {
         slot,
         species,
         level: given.whole("level"),
         gained: given.whole("gained"),
      };
      save.put_held(&creature, home)
   })?;
   print_nurseries(&save)
}

fn nursery_result(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let is_cleared = given.flag("clear");
   let species = given.maybe("species");

   if !is_cleared && species.is_none() {
      refuse!("testsave nursery-result SAVE SPECIES (or --clear)");
   }

   let result = species.filter(|_| !is_cleared).map(|species| WaitingResult {
      species,
      hatch: given.maybe_whole("hatch"),
      level: given.whole("level"),
   });
   change(&save, "Nursery result", || {
      save.set_result(result.as_ref(), given.maybe("home"))
   })?;
   print_nurseries(&save)
}

fn boxed_egg(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let is_cleared = given.flag("clear");
   let steps = given.maybe_whole("steps");

   if !is_cleared && steps.is_none() {
      refuse!("testsave egg SAVE BOX_SLOT STEPS (or --clear)");
   }

   change(&save, "Boxed egg", || {
      save.set_boxed_hatch(given.whole("slot"), steps.filter(|_| !is_cleared))
   })?;
   print_save(&save)
}

fn show_block(given: &Arguments) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   let lines = save.game_lines();

   if lines.is_empty() {
      println!("(no game block)");
      return Ok(0);
   }

   lines.iter().for_each(|line| println!("{line}"));

   for (offset, row) in save.game_rows()? {
      println!("  {offset:06x}  {row}");
   }

   Ok(0)
}

/// Changes a test save's game block and shows the save.
fn change_block(given: &Arguments, label: &str, edit: impl FnOnce(&TestSave) -> Outcome<()>) -> Outcome<u8> {
   let (_, save) = open_save(given)?;
   change(&save, label, || edit(&save))?;
   print_save(&save)
}

fn set_block(given: &Arguments) -> Outcome<u8> {
   let data = bytes_of_hex(given.text("hex"))?;
   change_block(given, "Game block", |save| {
      save.set_game_block(given.whole("version"), given.whole("size"), &data)
   })
}

fn set_bytes(given: &Arguments) -> Outcome<u8> {
   let data = bytes_of_hex(given.text("hex"))?;
   change_block(given, "Game block bytes", |save| {
      save.set_game_bytes(given.whole("offset"), &data)
   })
}

fn read_block(given: &Arguments) -> Outcome<u8> {
   change_block(given, "Game block from a save", |save| {
      save
         .read_game_block(Path::new(given.text("save_file")))
         .map(|_| ())
   })
}

fn clear_block(given: &Arguments) -> Outcome<u8> {
   change_block(given, "No game block", |save| {
      save.clear_game_block();
      Ok(())
   })
}

/// Adds the option for the nursery an action is about.
fn add_home(command: &mut Parser) {
   command
      .argument("--in")
      .dest("home")
      .metavar("NAME")
      .help("the nursery (default: the first one)");
}

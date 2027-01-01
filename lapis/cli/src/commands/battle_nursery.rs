//! `battle FILE nursery`: eggs, the nurseries, and what takes eggs.

use studio_core::battle::structure::egg_refusals::{egg_systems, is_egg_list};
use studio_core::battle::structure::nursery_rules::{FEE_KEY, GAIN_KEY, NURSERY_FIELDS, Stay};
use studio_core::compilers::battle::nursery::{EGG_KEYS, TRANSFER_EGGS};
use studio_core::json::{Json, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, distance, edit_and_save, open, save_if_valid};
use super::battle_generation::number;
use super::battle_passive_slots::{ON, SWITCH};
use crate::parser::{Arguments, Parser};

/// Adds `--in NAME`, the nursery a command is about.
fn add_home(command: &mut Parser) {
   command
      .argument("--in")
      .metavar("NAME")
      .help("the nursery (default: the first one)");
}

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "nursery",
      "eggs and the nurseries: show | eggs | on | off | add | remove | rename | move | set | fee | allow | transfer",
   );
   actions.commands_named("ACTION");
   actions
      .command("show", "the eggs, the nurseries and the refusal flags")
      .run(|given| {
         let lines = open(given)?.nursery_lines();
         lines.iter().for_each(|line| println!("{line}"));
         Ok(0)
      });

   let command = actions.command(
      "eggs",
      "the egg section: on ROLE COUNTER CYCLES STEP | off | set KEY VALUE",
   );
   command.argument("action").choices(["on", "off", "set"]);
   command.argument("values").any();
   command.run(change_eggs);

   let command = actions.command("on", "write the nursery");
   command.argument("method");
   command.argument("check");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Nursery", || {
         project.enable_nursery(given.text("method"), given.text("check"))
      })
   });

   actions.command("off", "remove every nursery").run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "No nursery", || project.disable_nurseries())
   });

   let command = actions.command("add", "one more nursery");
   command.argument("name");
   command.argument("method");
   command.argument("check");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add nursery", || {
         project.add_nursery(given.text("name"), given.text("method"), given.text("check"))
      })
   });

   let command = actions.command("remove", "remove a nursery");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove nursery", || {
         project.remove_nursery(given.text("name"))
      })
   });

   let command = actions.command("rename", "rename a nursery (the game's scripts follow)");
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a nursery up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Move nursery", || {
         project.move_nursery(given.text("name"), distance(given))
      })
   });

   let command = actions.command("set", "one of a nursery's keys");
   command.argument("key").choices(NURSERY_FIELDS);
   command.argument("value");
   add_home(command);
   command.run(set);

   let command = actions.command("fee", "what taking a record back costs");

   for name in ["levels", "level", "count"] {
      command.argument(name).whole();
   }

   command
      .argument("--species")
      .help("the record's species (what an own expression reads)");
   add_home(command);
   command.run(fee);

   let command = actions.command("allow", "whether a system takes eggs");
   command.argument("system").choices(egg_systems());
   command.argument("words").some().help("[NAME] on|off");
   command.run(allow);

   let command = actions.command(
      "transfer",
      "what a build without an egg role does with a transferred egg",
   );
   command.argument("rule").choices(TRANSFER_EGGS);
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Egg transfer rule", || {
         project.set_transferred_eggs(given.text("rule"))
      })
   });
}

fn change_eggs(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let values = given.list("values");
   let values: Vec<&str> = values.iter().map(String::as_str).collect();
   edit_and_save(&project, "Eggs", || match (given.text("action"), &values[..]) {
      ("on", [role, counter, cycles, step]) => project.enable_eggs(&[role, counter, cycles, step]),
      ("on", _) => refuse!("eggs on ROLE COUNTER CYCLES_FIELD STEP_EFFECT"),
      ("off", _) => project.disable_eggs(),
      (_, [key, value]) => project.set_egg(key, value),
      _ => refuse!("eggs set KEY VALUE (keys: {})", EGG_KEYS.join(", ")),
   })
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let (old, new) = (given.text("old"), given.text("new"));
   let project = open(given)?;
   project.step("Rename nursery", || project.rename_nursery(old, new))?;
   let status = save_if_valid(&project)?;

   if status == 0 {
      let places = project.follow_nursery_in_scripts(old, new)?;
      places.iter().for_each(|place| println!("{place}"));
   }

   Ok(status)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (key, value) = (given.text("key"), given.text("value"));
   let value = match key {
      GAIN_KEY | FEE_KEY if SWITCH.contains(&value) => Json::Bool(value == ON),
      "slots" | "odds_scale" => match number(value) {
         Ok(value) => value.into(),
         Err(_) => refuse!("{key}: a whole number (got {})", repr_text(value)),
      },
      _ => value.into(),
   };
   edit_and_save(&project, &format!("Nursery {key}"), || {
      project.set_nursery(given.maybe("in"), key, value)
   })
}

fn fee(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let home = given.maybe("in");

   if let Some(home) = home.filter(|home| project.nursery(Some(home)).is_none()) {
      refuse!("no nursery {}", repr_text(home));
   }

   let Ok(battle) = project.compile(None) else {
      refuse!("the battle data does not compile");
   };
   let stay = Stay {
      level: given.whole("level"),
      levels_gained: given.whole("levels"),
      count: given.whole("count"),
      slot: 0,
      species: given.maybe("species"),
   };
   println!(
      "fee {} ({} levels gained, level {}, {} held)",
      battle.nursery_fee(home, &stay)?,
      stay.levels_gained,
      stay.level,
      stay.count
   );
   Ok(0)
}

fn allow(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (system, words) = (given.text("system"), given.list("words"));
   let switch = words.last().filter(|word| SWITCH.contains(&word.as_str()));
   let Some(switch) = switch else {
      refuse!("allow SYSTEM [NAME] on|off");
   };
   let name = words[..words.len() - 1].join(" ");

   if is_egg_list(system) && name.is_empty() {
      refuse!("allow {system} NAME on|off");
   }

   edit_and_save(&project, "Egg refusal", || {
      project.set_egg_refusal(system, &name, switch == ON)
   })
}

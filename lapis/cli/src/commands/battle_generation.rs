//! `battle FILE learning | exp | generation`: how creatures learn and gain, and how new records are made.

use studio_core::battle::structure::generation::Way;
use studio_core::battle::structure::policies::Policy;
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, StudioError, refuse};

use super::battle::{MOVES, distance, edit_and_save, open};
use super::battle_turn::{NULL_WORD, unless_null};
use crate::parser::{Arguments, Parser, whole_number};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_policy(group, Policy::Learn, "learning");
   register_policy(group, Policy::Experience, "exp");
   register_generation(group);
}

fn register_policy(group: &mut Parser, policy: Policy, word: &str) {
   let part = policy.key();
   let actions = group.command(word, format!("the {part}: show | set KEY WORD"));
   actions.commands_named("ACTION");
   actions
      .command("show", format!("the {part} ((default): the engine's)"))
      .run(move |given| show_policy(given, policy));
   let command = actions.command("set", "one setting (null: the default)");
   command.argument("key");
   command.argument("value");
   command.run(move |given| set_policy(given, policy));
}

fn register_generation(group: &mut Parser) {
   let ways = Way::ALL.map(Way::key);
   let actions = group.command("generation", "how a new record is made, in draw order");
   actions.commands_named("ACTION");
   actions
      .command(
         "show",
         "the entries, numbered in draw order, and the derived inputs",
      )
      .run(show);

   let command = actions.command("add", "add an entry");
   command.argument("role");
   command.argument("--way").choices(ways).default(Way::Random.key());
   command
      .argument("--at")
      .whole()
      .help("position in draw order (default: the end)");
   command.run(add);

   let command = actions.command("remove", "remove an entry");
   command.argument("index").whole();
   command.run(remove);

   let command = actions.command("move", "move an entry in draw order");
   command.argument("index").whole();
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(shift);

   let command = actions.command("role", "the role an entry fills");
   command.argument("index").whole();
   command.argument("role");
   command.run(set_role);

   let command = actions.command("way", "how an entry fills it");
   command.argument("index").whole();
   command.argument("way").choices(ways);
   command.run(set_way);

   let command = actions.command("random", "a random entry's range (hi may be max / last)");
   ["index", "lo", "hi"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(set_range);

   let command = actions.command(
      "order",
      "a wide random range's draw order (null: the engine's default)",
   );
   command.argument("index").whole();
   command
      .argument("order")
      .help(format!("high_first, low_first or {NULL_WORD}"));
   command.run(set_order);

   let command = actions.command("constant", "a constant entry's value");
   command.argument("index").whole();
   command.argument("value").whole();
   command.run(set_constant);

   let command = actions.command("derived", "a derived entry's expression");
   command.argument("index").whole();
   command.argument("expr");
   command
      .argument("--range")
      .whole()
      .exactly(2)
      .metavar("LO HI")
      .help("its range (default: the role's)");
   command.run(set_expression);

   let command = actions.command("preview", "run a derived entry (inputs NAME=V, the rest 0)");
   command.argument("index").whole();
   command.argument("values").any();
   command.argument("--element").whole().default(0);
   command
      .argument("--species")
      .help("the species whose fields the expression reads (default: the fields' defaults)");
   command.run(preview);

   actions
      .command("reset", "give the list back to the engine's default")
      .run(reset);
}

fn show_policy(given: &Arguments, policy: Policy) -> Outcome<u8> {
   let project = open(given)?;

   for row in project.policy(policy) {
      let mark = if row.is_default { " (default)" } else { "" };
      println!(
         "{}: {}{mark}   [{}]",
         row.setting.key,
         plain(&row.value),
         row.setting.words.join(" | ")
      );
   }

   if let Err(problem) = project.check_policy(policy) {
      println!("error: {problem}");
   }

   Ok(0)
}

fn set_policy(given: &Arguments, policy: Policy) -> Outcome<u8> {
   let project = open(given)?;
   let key = given.text("key");
   edit_and_save(&project, &format!("{} {key}", policy.key()), || {
      project.set_policy(policy, key, unless_null(given.text("value")))
   })
}

fn show(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let mark = if project.has_default_generation() {
      " (default)"
   } else {
      ""
   };
   println!("generation{mark}:");

   for (index, row) in project.generation_rows().iter().enumerate() {
      println!("  {}", row.text(index));
   }

   println!("derived inputs: {}", project.derived_inputs().join(", "));
   let constants = project.derived_constants();
   let constants = constants.iter().map(|(name, value)| format!("{name} {value}"));
   println!("constants: {}", constants.collect::<Vec<_>>().join(", "));
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Add generation entry", || {
      let way = Way::named(given.text("way"))?;
      let index = project.add_generation_entry(given.text("role"), way, given.maybe_whole("at"))?;
      println!("added at {index}");
      Ok(())
   })
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove generation entry", || {
      project.remove_generation_entry(given.whole("index"))
   })
}

fn shift(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Move generation entry", || {
      project
         .move_generation_entry(given.whole("index"), distance(given))
         .map(|_| ())
   })
}

fn set_role(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Generation role", || {
      project.set_generation_role(given.whole("index"), given.text("role"))
   })
}

fn set_way(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Generation way", || {
      project.set_generation_way(given.whole("index"), Way::named(given.text("way"))?)
   })
}

/// A whole number of a word that is not read as one by the parser.
pub fn number(word: &str) -> Outcome<i64> {
   whole_number(word).ok_or_else(|| {
      StudioError::new(format!(
         "invalid literal for int() with base 10: {}",
         repr_text(word)
      ))
   })
}

fn set_range(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Generation range", || {
      let bound = |name: &str| Json::from(given.text(name));
      project.set_generation_range(number(given.text("index"))?, &bound("lo"), &bound("hi"))
   })
}

fn set_order(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Generation draw order", || {
      project.set_generation_order(given.whole("index"), unless_null(given.text("order")))
   })
}

fn set_constant(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Generation constant", || {
      project.set_generation_constant(given.whole("index"), given.whole("value"))
   })
}

fn set_expression(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let range = match given.maybe_wholes("range").as_deref() {
      Some([low, high]) => Some((*low, *high)),
      _ => None,
   };
   edit_and_save(&project, "Generation expression", || {
      project.set_generation_expression(given.whole("index"), given.text("expr"), range)
   })
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let mut values = Vec::new();

   for word in given.list("values") {
      let Some((name, value)) = word.split_once('=') else {
         refuse!("inputs look like seed_lo=12, got {}", repr_text(&word));
      };
      values.push((name.to_string(), number(value)?));
   }

   let project = open(given)?;
   let value = project.preview_generation(
      given.whole("index"),
      values,
      given.whole("element"),
      given.maybe("species"),
   )?;
   println!("{value}");
   Ok(0)
}

fn reset(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Reset generation", || {
      project.reset_generation();
      Ok(())
   })
}

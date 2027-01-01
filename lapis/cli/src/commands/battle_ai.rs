//! `battle FILE ai ...`: the profiles that decide what the AI does.

use studio_core::battle::ai_profiles::RuleList;
use studio_core::compilers::effects::hooks::HOOKS;
use studio_core::json::repr_text;
use studio_core::python_text::{BY_PREFIX, whole_number};
use studio_core::{Outcome, StudioError, refuse};

use super::battle::{MOVES, distance, edit_and_save, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The word that puts a number back to the engine's default.
const DEFAULT_WORD: &str = "default";

/// Joins a number's name with its value.
const PAIR_SEPARATOR: char = '=';

/// The effect hook a hook rule runs.
const HOOK: &str = "ai_score";

/// The battle's profile commands.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "ai",
      "AI profiles: list | show | rules | hook | add | remove | rename | move | default | party | rule | migrate",
   );
   actions.commands_named("ACTION");
   actions.command("list", "every AI profile").run(list);
   let command = actions.command("show", "a profile's rules");
   command.argument("name");
   command.run(show);

   let command = actions.command("rules", "the rule names and their numbers (the engine's)");
   command.argument("--switching").flag().help("the switching rules");
   command.argument("--items").flag().help("the item-use rules (G3)");
   command.run(rules);
   actions.command("hook", "the ai_score effect hook").run(hook);

   let command = actions.command("add", "add a profile");
   command.argument("name");
   command.argument("--like").help("copy this profile's rules");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add);

   let command = actions.command("remove", "remove a profile");
   command.argument("name");
   command.run(remove);

   let command = actions.command("rename", "rename a profile; parties and bench scenarios follow");
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a profile up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_profile);

   let command = actions.command("default", "make a profile the default one");
   command.argument("name");
   command.run(set_default);

   let command = actions.command("party", "the profile a party names");
   command.argument("party");
   command.argument("name").optional();
   command
      .argument("--default")
      .flag()
      .help("name none: the default profile");
   command.run(party);
   register_rules(actions);
   actions
      .command("migrate", "turn the parties' former AI flags into profiles")
      .run(migrate);
}

fn register_rules(actions: &mut Parser) {
   let rule = actions.command("rule", "a profile's rules: add | remove | move | set");
   rule.argument("name");
   rule.commands_named("RULE_ACTION");

   let command = rule.command("add", "add a rule");
   command.argument("rule");
   command.argument("numbers").any().metavar("ARG=V");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   list_flags(command);
   command
      .argument("--item")
      .help("an item-use rule's item (default: the first used in battle)");
   command.run(add_rule);

   let command = rule.command("item", "the item an item-use rule names");
   command.argument("index").whole();
   command.argument("item");
   command.run(set_item);

   let command = rule.command("remove", "remove a rule");
   command.argument("index").whole();
   list_flags(command);
   command.run(remove_rule);

   let command = rule.command("move", "move a rule up or down");
   command.argument("index").whole();
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   list_flags(command);
   command.run(move_rule);

   let command = rule.command("set", "set a rule's number (default: back to the engine's)");
   command.argument("index").whole();
   command.argument("arg");
   command.argument("value");
   list_flags(command);
   command.run(set_number);
}

/// The options that name another list than the scoring rules.
fn list_flags(command: &mut Parser) {
   command.argument("--switching").flag().help("a switching rule");
   command.argument("--items").flag().help("an item-use rule (G3)");
}

fn list_of(given: &Arguments) -> RuleList {
   if given.flag("items") {
      RuleList::Items
   } else if given.flag("switching") {
      RuleList::Switching
   } else {
      RuleList::Scoring
   }
}

fn list(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.ai_lines().iter().for_each(|line| println!("{line}"));
   let old = project.parties_with_ai_flags();

   if !old.is_empty() {
      println!("parties with former AI flags (ai migrate): {}", old.join(", "));
   }

   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.ai_rule_lines(given.text("name"))?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn rules(given: &Arguments) -> Outcome<u8> {
   for (rule, arguments) in list_of(given).kinds() {
      let number = |own: &studio_core::compilers::battle::ai::RuleArgument| {
         let (lowest, highest) = own.range;
         let default = own.default.map(|value| format!(" (default {value})"));
         format!("{} {lowest}..{highest}{}", own.key, default.unwrap_or_default())
      };
      let numbers: Vec<String> = arguments.iter().map(number).collect();

      if numbers.is_empty() {
         println!("{rule}");
      } else {
         println!("{rule}: {}", numbers.join(", "));
      }
   }

   Ok(0)
}

fn hook(_: &Arguments) -> Outcome<u8> {
   let Some(hook) = HOOKS.iter().find(|hook| hook.name == HOOK) else {
      refuse!("no effect hook {HOOK}");
   };
   let sorted = |words: &[&str]| {
      let mut words = words.to_vec();
      words.sort_unstable();
      words.join(", ")
   };
   let verdicts = sorted(hook.results);
   println!("{}: {}", hook.name, hook.binds);
   println!(
      "owners: {}; verdicts: {}; pure: {}",
      sorted(hook.owners),
      if verdicts.is_empty() { "none" } else { &verdicts },
      if hook.pure { "yes" } else { "no" }
   );
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   project.step("Add AI profile", || {
      project.add_ai_profile(name, given.maybe("like"), given.maybe_whole("at"))
   })?;
   println!("added AI profile {}", repr_text(name));
   save_if_valid(&project)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove AI profile", || {
      project.remove_ai_profile(given.text("name"))
   })
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let places = project.step("Rename AI profile", || {
      project.rename_ai_profile(given.text("old"), given.text("new"))
   })?;
   places.iter().for_each(|place| println!("bench: {place}"));
   save_if_valid(&project)
}

fn move_profile(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Move AI profile", || {
      project.move_ai_profile(given.text("name"), distance(given))
   })
}

fn set_default(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Default AI profile", || {
      project.set_default_ai_profile(given.text("name"))
   })
}

fn party(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (party, name) = (given.text("party"), given.maybe("name"));
   let is_default = given.flag("default");

   if name.is_none() && !is_default {
      let shown = project.party_ai_profile(party)?.unwrap_or_else(|| {
         let default = project.default_ai_profile();
         format!("{} (the default)", default.as_deref().unwrap_or("None"))
      });
      println!("{shown}");
      return Ok(0);
   }

   if name.is_some() && is_default {
      refuse!("give a profile or --default, not both");
   }

   edit_and_save(&project, "Party AI profile", || {
      project.set_party_ai_profile(party, name)
   })
}

/// A number of a rule, written as "ARG=V".
fn number(pair: &str) -> Outcome<(String, i64)> {
   let parts = pair.split_once(PAIR_SEPARATOR).filter(|(key, _)| !key.is_empty());
   let Some((key, value)) = parts else {
      refuse!("a rule's number is ARG=V (got {})", repr_text(pair));
   };
   let number = whole_number(value, BY_PREFIX)
      .ok_or_else(|| StudioError::new(format!("{key}: a whole number (got {})", repr_text(value))))?;
   let largest = if number < 0 { i64::MIN } else { i64::MAX };
   Ok((key.to_string(), i64::try_from(number).unwrap_or(largest)))
}

fn add_rule(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Add AI rule", || {
      let mut numbers: Vec<(String, i64)> = Vec::new();

      for pair in given.list("numbers") {
         let (key, value) = number(&pair)?;

         // A number given twice keeps its place and gets the last value.
         match numbers.iter_mut().find(|(own, _)| *own == key) {
            Some(own) => own.1 = value,
            None => numbers.push((key, value)),
         }
      }

      project.add_ai_rule(
         given.text("name"),
         list_of(given),
         given.text("rule"),
         given.maybe_whole("at"),
         &numbers,
         given.maybe("item"),
      )
   })
}

fn set_item(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Set AI rule item", || {
      project.set_ai_rule_item(given.text("name"), given.whole("index"), given.text("item"))
   })
}

fn remove_rule(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove AI rule", || {
      project.remove_ai_rule(given.text("name"), list_of(given), given.whole("index"))
   })
}

fn move_rule(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Move AI rule", || {
      project.move_ai_rule(
         given.text("name"),
         list_of(given),
         given.whole("index"),
         distance(given),
      )
   })
}

fn set_number(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (key, value) = (given.text("arg"), given.text("value"));
   let value = match value {
      DEFAULT_WORD => None,
      _ => Some(number(&format!("{key}{PAIR_SEPARATOR}{value}"))?.1),
   };
   edit_and_save(&project, "Set AI rule", || {
      project.set_ai_rule_number(
         given.text("name"),
         list_of(given),
         given.whole("index"),
         key,
         value,
      )
   })
}

fn migrate(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let notes = project.step("Migrate AI flags", || project.migrate_ai_flags())?;

   if notes.is_empty() {
      println!("nothing to migrate");
      return Ok(0);
   }

   notes.iter().for_each(|note| println!("{note}"));
   save_if_valid(&project)
}

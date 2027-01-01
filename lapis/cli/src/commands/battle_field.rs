//! `battle FILE delayed-hit|field-effect|encounter|field-action`: hits that land later, and what the battle's data do
//! outside of battles.

use std::collections::HashMap;

use studio_core::battle::structure::encounter_rules::LeadRule;
use studio_core::battle::structure::field_actions::MENU_TARGET;
use studio_core::compilers::battle::field::{TARGET_KINDS, UNITS};
use studio_core::json::repr_text;
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, distance, edit_and_save, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The words that turn something on and off.
const SWITCH: [&str; 2] = ["on", "off"];

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_delayed_hits(group);
   register_field_effects(group);
   register_encounters(group);
   register_field_actions(group);
}

fn add_place(command: &mut Parser) {
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
}

fn add_move<'a>(actions: &'a mut Parser, what: &str) -> &'a mut Parser {
   let command = actions.command("move", format!("move a {what} up or down"));
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command
}

fn add_rename<'a>(actions: &'a mut Parser, help: &str) -> &'a mut Parser {
   let command = actions.command("rename", help);
   command.argument("old");
   command.argument("new");
   command
}

fn print_lines(lines: &[String], none: &str) -> Outcome<u8> {
   if lines.is_empty() {
      println!("{none}");
   }

   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

/// Whether a word turns something on.
fn switched(key: &str, word: &str) -> Outcome<bool> {
   if !SWITCH.contains(&word) {
      refuse!("{key}: on or off (got {})", repr_text(word));
   }

   Ok(word == SWITCH[0])
}

fn register_delayed_hits(group: &mut Parser) {
   let actions = group.command(
      "delayed-hit",
      "delayed hits (delay_hit): list | add | remove | rename | move | at-use | flag | accuracy | miss",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "every delayed hit")
      .run(|given| print_lines(&open(given)?.delayed_hit_lines()?, "no delayed hits"));

   let command = actions.command("add", "add a delayed hit");
   command.argument("name");
   add_place(command);
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add delayed hit", || {
         project.add_delayed_hit(given.text("name"), given.maybe_whole("at"))
      })
   });

   let command = actions.command("remove", "remove a delayed hit");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove delayed hit", || {
         project.remove_delayed_hit(given.text("name"))
      })
   });

   add_rename(actions, "rename a delayed hit; effect logic follows").run(|given| {
      let project = open(given)?;
      let places = project.step("Rename delayed hit", || {
         project.rename_delayed_hit(given.text("old"), given.text("new"))
      })?;
      places.iter().for_each(|place| println!("logic: {place}"));
      save_if_valid(&project)
   });

   add_move(actions, "delayed hit").run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Move delayed hit", || {
         project.move_delayed_hit(given.text("name"), distance(given))
      })
   });

   let command = actions.command("at-use", "what the landing takes from the time of use");
   command.argument("name");
   command
      .argument("values")
      .any()
      .metavar("VALUE")
      .help("the engine's names (stats, stages, ...)");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Delayed hit at use", || {
         project.set_delayed_at_use(given.text("name"), &given.list("values"))
      })
   });

   let command = actions.command("flag", "a delayed hit's flag");
   command.argument("name");
   command
      .argument("flag")
      .help("the engine's flag names (typed, crit)");
   command.argument("value").choices(SWITCH);
   command.run(|given| {
      let project = open(given)?;
      let is_on = given.text("value") == SWITCH[0];
      edit_and_save(&project, "Delayed hit flag", || {
         project.set_delayed_flag(given.text("name"), given.text("flag"), is_on)
      })
   });

   let command = actions.command("accuracy", "the landing's accuracy percent (0: no check)");
   command.argument("name");
   command.argument("accuracy").whole();
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Delayed hit accuracy", || {
         project.set_delayed_accuracy(given.text("name"), given.whole("accuracy"))
      })
   });

   let command = actions.command("miss", "the engine message a missed landing says");
   command.argument("name");
   command.argument("message");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Delayed hit miss message", || {
         project.set_delayed_miss(given.text("name"), given.text("message"))
      })
   });
}

fn register_field_effects(group: &mut Parser) {
   let actions = group.command(
      "field-effect",
      "timed field effects: list | add | remove | rename | move | set | item",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "every field effect")
      .run(|given| print_lines(&open(given)?.field_effect_lines()?, "no field effects"));

   let command = actions.command("add", "add a field effect");
   command.argument("name");
   command
      .argument("--unit")
      .choices(UNITS)
      .help("steps or minutes (default: the engine's first)");
   add_place(command);
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Add field effect", || {
         project.add_field_effect(given.text("name"), given.maybe("unit"), given.maybe_whole("at"))
      })
   });

   let command = actions.command("remove", "remove a field effect");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove field effect", || {
         project.remove_field_effect(given.text("name"))
      })
   });

   add_rename(actions, "rename a field effect; effect logic follows").run(rename_field_effect);

   add_move(actions, "field effect").run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Move field effect", || {
         project.move_field_effect(given.text("name"), distance(given))
      })
   });

   let command = actions.command("set", "one of a field effect's keys");
   command.argument("name");
   command
      .argument("key")
      .choices(["label", "unit", "stack", "expiry", "persists"]);
   command.argument("value");
   command.run(set_field_effect);

   let command = actions.command("item", "an item's use_field logic starts a field effect");
   command.argument("item");
   command.argument("effect");
   command.argument("amount").whole();
   command.run(|given| {
      const LABEL: &str = "Item field effect";
      let project = open(given)?;
      edit_and_save(&project, LABEL, || {
         project.set_item_field_effect(
            given.text("item"),
            given.text("effect"),
            given.whole("amount"),
            LABEL,
         )
      })
   });
}

fn rename_field_effect(given: &Arguments) -> Outcome<u8> {
   let (old, new) = (given.text("old"), given.text("new"));
   let project = open(given)?;
   let places = project.step("Rename field effect", || project.rename_field_effect(old, new))?;
   places.iter().for_each(|place| println!("logic: {place}"));
   let status = save_if_valid(&project)?;

   // The scripts are saved at once, so they follow only once the battle is.
   if status == 0 {
      let places = project.follow_field_effect_in_scripts(old, new);
      places.iter().for_each(|place| println!("{place}"));
   }

   Ok(status)
}

fn set_field_effect(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, key, value) = (given.text("name"), given.text("key"), given.text("value"));
   edit_and_save(&project, &format!("Field effect {key}"), || match key {
      "label" => project.set_field_effect_label(name, value),
      "unit" => project.set_field_effect_unit(name, value),
      "stack" => project.set_field_effect_stack(name, value),
      "expiry" => project.set_field_effect_expiry(name, value),
      _ => project.set_field_effect_persists(name, switched(key, value)?),
   })
}

fn register_encounters(group: &mut Parser) {
   let actions = group.command(
      "encounter",
      "encounter rules: show | lead | lead-clear | hook-lead | hook-lead-clear | add-global",
   );
   actions.commands_named("ACTION");
   actions
      .command("show", "who leads, the pipelines, the logic running the hooks")
      .run(|given| print_lines(&open(given)?.encounter_lines()?, ""));

   let rules = [
      (
         LeadRule::Lead,
         ("lead", "the first member for which EXPR holds leads", "Lead rule"),
         (
            "lead-clear",
            "the first member that can battle leads",
            "Clear lead rule",
         ),
      ),
      (
         LeadRule::Hooks,
         (
            "hook-lead",
            "the first member for which EXPR holds runs the hooks of its passive and held item",
            "Hooks' member rule",
         ),
         (
            "hook-lead-clear",
            "the lead runs the hooks of its passive and held item",
            "Clear hooks' member rule",
         ),
      ),
   ];

   for (rule, set, clear) in rules {
      let command = actions.command(set.0, set.1);
      command.argument("when").metavar("EXPR");
      command.run(move |given| {
         let project = open(given)?;
         edit_and_save(&project, set.2, || {
            project.set_lead_rule(rule, given.text("when"))
         })
      });
      actions.command(clear.0, clear.1).run(move |given| {
         let project = open(given)?;
         edit_and_save(&project, clear.2, || project.clear_lead_rule(rule))
      });
   }

   let command = actions.command("add-global", "a global rule with an empty `on encounter` handler");
   command.argument("name");
   command.run(|given| {
      const LABEL: &str = "Add global rule";
      let project = open(given)?;
      let file = project.step(LABEL, || project.add_global_rule(given.text("name"), LABEL))?;
      println!("logic: {file}");
      save_if_valid(&project)
   });
}

fn register_field_actions(group: &mut Parser) {
   let actions = group.command(
      "field-action",
      "field actions: list | add | remove | rename | move | set | target | check | choices | preview",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "every field action")
      .run(|given| print_lines(&open(given)?.field_action_lines(), "no field actions"));

   let command = actions.command("add", "add a field action");
   command.argument("name");
   command.argument("script");
   command
      .argument("--target")
      .choices(TARGET_KINDS)
      .default(MENU_TARGET);
   command
      .argument("--name")
      .dest("target_name")
      .help("the behavior, object kind or map tag");
   add_place(command);
   command.run(|given| {
      let project = open(given)?;
      let target = (given.text("target"), given.maybe("target_name"));
      edit_and_save(&project, "Add field action", || {
         project.add_field_action(
            given.text("name"),
            given.text("script"),
            target,
            given.maybe_whole("at"),
         )
      })
   });

   let command = actions.command("remove", "remove a field action");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove field action", || {
         project.remove_field_action(given.text("name"))
      })
   });

   add_rename(actions, "rename a field action; the game's scripts follow").run(rename_field_action);

   add_move(actions, "field action").run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Move field action", || {
         project.move_field_action(given.text("name"), distance(given))
      })
   });

   let command = actions.command("set", "one of a field action's keys");
   command.argument("name");
   command
      .argument("key")
      .choices(["label", "requires", "ask", "prompt", "script"]);
   command.argument("value");
   command.run(set_field_action);

   let command = actions.command("target", "what a field action is used on");
   command.argument("name");
   command.argument("kind").choices(TARGET_KINDS);
   command.argument("target").optional();
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Field action target", || {
         project.set_field_action_target(given.text("name"), given.text("kind"), given.maybe("target"))
      })
   });

   let command = actions.command("check", "the engine's checks of a requirement");
   command.argument("name");
   command.argument("expr");
   command.run(|given| {
      let problem = open(given)?.requirement_problem(given.text("name"), given.text("expr"));
      println!("{}", problem.as_deref().unwrap_or("ok"));
      Ok(problem.is_some().into())
   });

   actions
      .command("choices", "what targets, scripts and requirements may name")
      .run(show_choices);

   let command = actions.command("preview", "who uses each action, for one of the battle's parties");
   command.argument("party");
   command
      .argument("--set")
      .repeats()
      .metavar("flag.NAME=V")
      .help("game state (default 0)");
   command.run(preview);
}

fn rename_field_action(given: &Arguments) -> Outcome<u8> {
   let (old, new) = (given.text("old"), given.text("new"));
   let project = open(given)?;
   project.step("Rename field action", || project.rename_field_action(old, new))?;
   let status = save_if_valid(&project)?;

   // The scripts are saved at once, so they follow only once the battle is.
   if status == 0 {
      let places = project.follow_field_action_in_scripts(old, new);
      places.iter().for_each(|place| println!("{place}"));
   }

   Ok(status)
}

fn set_field_action(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, key, value) = (given.text("name"), given.text("key"), given.text("value"));
   edit_and_save(&project, &format!("Field action {key}"), || match key {
      "label" => project.set_field_action_label(name, value),
      "requires" => project.set_field_action_requirement(name, value),
      "prompt" => project.set_field_action_prompt(name, value),
      "script" => project.set_field_action_script(name, value),
      _ => project.set_field_action_asks(name, switched(key, value)?),
   })
}

fn show_choices(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let or = |names: &[String], none: &str| {
      if names.is_empty() {
         none.to_string()
      } else {
         names.join(", ")
      }
   };

   for kind in TARGET_KINDS.into_iter().filter(|kind| *kind != MENU_TARGET) {
      println!("{kind}: {}", or(&project.target_choices(kind), "(none)"));
   }

   let names = project.game_script_names();
   println!("scripts: {}", or(&names.scripts, "(no scripts manifest)"));
   println!(
      "requirement words: {}",
      project.requirement_words(&names).join(", ")
   );
   Ok(0)
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let mut state = HashMap::new();

   for item in given.list("set") {
      let number = item.split_once('=').and_then(|(name, value)| {
         let digits = value.trim_start_matches('-');
         let is_number = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
         Some((name, value.parse::<i64>().ok().filter(|_| is_number)?))
      });
      let Some((name, value)) = number else {
         refuse!("--set NAME=NUMBER (got {})", repr_text(&item));
      };
      state.insert(name.to_string(), value);
   }

   let party = project.party_records(given.text("party"))?;

   for (name, slot) in project.field_action_members(&party, &state)? {
      let who = slot.map_or("nobody".to_string(), |slot| {
         let species = party[slot].text("species").unwrap_or_default();
         format!("member {slot} ({species})")
      });
      println!("{name}: {who}");
   }

   Ok(0)
}

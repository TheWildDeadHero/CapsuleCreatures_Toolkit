//! `battle FILE recruit`: how creatures join the party.

use studio_core::battle::structure::recruiting::{
   ITEM_ROLE_KEY, NEW_CHECKS, RATE_INPUT, RATE_KEY, RECRUIT_FIELDS,
};
use studio_core::compilers::battle::recruit::RECRUIT_PIPELINE;
use studio_core::json::repr_text;
use studio_core::python_text::{BY_PREFIX, whole_number as python_number};
use studio_core::{Outcome, refuse};

use super::battle::{edit_and_save, open, save_if_valid};
use crate::parser::{Arguments, Parser, whole_number};

/// The word for nothing: a rate, the item's role, the message of a moment.
const NONE_WORD: &str = "none";

/// The word that puts a bonus back.
const DEFAULT_WORD: &str = "default";

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "recruit",
      "recruitment: show | enable | disable | pipeline | set | status-bonus | keep | message | break-free | odds | \
       item",
   );
   actions.commands_named("ACTION");
   actions.command("show", "the recruit rules").run(show);

   let command = actions.command("enable", "give the structure a recruit section");
   command.argument("--checks").whole().default(NEW_CHECKS);
   command.run(enable);

   actions
      .command("disable", "take the recruit section out")
      .run(|given| {
         let project = open(given)?;
         edit_and_save(&project, "Disable recruitment", || project.disable_recruiting())
      });
   actions
      .command("pipeline", "write the neutral recruit_odds into the ruleset")
      .run(|given| {
         let project = open(given)?;
         project
            .ruleset()
            .step("Add recruit_odds", || project.add_recruit_pipeline())?;
         save_if_valid(&project)
      });

   let command = actions.command("set", "checks, rate, owned or item_role");
   command.argument("field").choices(RECRUIT_FIELDS);
   command.argument("value");
   command.run(set);

   let command = actions.command(
      "status-bonus",
      "a status's bonus (none: the bonus without a status)",
   );
   command.argument("status");
   command.argument("value");
   command.run(set_status_bonus);

   let command = actions.command("keep", "the battle changes a recruited record keeps");
   command.argument("kept").any();
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Recruit keep", || {
         project.set_recruit_keep(&given.list("kept"))
      })
   });

   let command = actions.command(
      "refusal-consumes",
      "the refusals that still use the item up (none: every one keeps it)",
   );
   command.argument("refused").any();
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Recruit refusal consumes", || {
         project.set_recruit_refusal_consumes(&given.list("refused"))
      })
   });

   let command = actions.command("message", "the message a moment says");
   command.argument("moment");
   command.argument("key");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Recruit message", || {
         project.set_recruit_message(given.text("moment"), unless_none(given.text("key")))
      })
   });

   let command = actions.command(
      "break-free",
      "the messages of a failed recruit by the checks it passed",
   );
   command.argument("keys").any();
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Recruit break free", || {
         project.set_recruit_break_free(&given.list("keys"))
      })
   });

   let command = actions.command("odds", "recruit_odds for some inputs");
   command.argument("inputs").any().metavar("INPUT=V");
   command
      .argument("--species")
      .help("read the species' recruit rate");
   command.run(odds);

   let command = actions.command("item", "make an item recruit (`recruit holder BONUS [rate N];`)");
   command.argument("item");
   command.argument("bonus").whole();
   command
      .argument("--rate")
      .whole()
      .help("an addend to the recruit rate (recruit_odds' rate_bonus)");
   command.run(set_item);
}

fn unless_none(text: &str) -> Option<&str> {
   Some(text).filter(|text| *text != NONE_WORD)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.recruit_lines().iter().for_each(|line| println!("{line}"));
   let place = if project.has_recruit_pipeline() {
      "the ruleset's"
   } else {
      "not in the ruleset"
   };
   println!("{RECRUIT_PIPELINE}: {place}");
   let items = project.recruit_items()?.into_iter().map(|(name, bonus, rate)| {
      let rate = rate.map(|rate| format!(", rate {rate}")).unwrap_or_default();
      format!("{name} (bonus {bonus}{rate})")
   });
   let items = items.collect::<Vec<_>>().join(", ");
   println!(
      "items that recruit: {}",
      if items.is_empty() { NONE_WORD } else { &items }
   );
   Ok(0)
}

fn enable(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Enable recruitment", || {
      project.enable_recruiting(given.whole("checks"))
   })
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (field, value) = (given.text("field"), given.text("value"));
   let value = if [RATE_KEY, ITEM_ROLE_KEY].contains(&field) {
      unless_none(value)
   } else {
      Some(value)
   };
   edit_and_save(&project, &format!("Recruit {field}"), || {
      project.set_recruit_field(field, value)
   })
}

fn set_status_bonus(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let text = given.text("value");
   let value = match text {
      DEFAULT_WORD => None,
      _ => match whole_number(text) {
         Some(value) => Some(value),
         None => refuse!(
            "a status bonus is a whole number or {DEFAULT_WORD} (got {})",
            repr_text(text)
         ),
      },
   };
   edit_and_save(&project, "Recruit status bonus", || {
      project.set_recruit_status_bonus(given.text("status"), value)
   })
}

fn odds(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let mut inputs = Vec::new();

   for pair in given.list("inputs") {
      let Some((name, text)) = pair.split_once('=').filter(|(name, _)| !name.is_empty()) else {
         refuse!("an input is INPUT=V (got {})", repr_text(&pair));
      };
      let value = python_number(text, BY_PREFIX).and_then(|value| i64::try_from(value).ok());
      let Some(value) = value else {
         refuse!("{name}: a whole number (got {})", repr_text(text));
      };
      inputs.push((name.to_string(), value));
   }

   if let Some(species) = given.maybe("species") {
      let rate = project.recruit_rate_of(species)?;

      if !inputs.iter().any(|(name, _)| name == RATE_INPUT) {
         inputs.push((RATE_INPUT.to_string(), rate));
      }
   }

   println!("{}", project.recruit_odds(&inputs)?.text());
   Ok(0)
}

fn set_item(given: &Arguments) -> Outcome<u8> {
   const LABEL: &str = "Recruit logic";
   let project = open(given)?;
   edit_and_save(&project, LABEL, || {
      let (item, bonus) = (given.text("item"), given.whole("bonus"));
      project.set_recruit_logic(item, bonus, given.maybe_whole("rate"), LABEL)
   })
}

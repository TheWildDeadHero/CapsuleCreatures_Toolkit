//! `battle FILE validate | formula | migrate`: whether the battle compiles, what its formulas give, and data of older
//! versions.

use studio_core::battle::formulas::{InputValues, formula_entry, named_formulas};
use studio_core::battle::game_files;
use studio_core::compilers::battle::limits::PLATFORMS;
use studio_core::compilers::ruleset::contract::FORMULA_SLOTS;
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{open, save_if_valid};
use crate::parser::{Arguments, Parser, whole_number};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let command = group.command(
      "validate",
      "compile with the engine's battle compiler, for every target platform of the game (its project.json \
       \"targets\", default gba) or one",
   );
   command
      .argument("--platform")
      .help("check against this platform's limits only (gba, desktop, headless, ...)");
   command.run(validate);

   let command = group.command(
      "formula",
      "list the ruleset's formulas, or evaluate one: NAME input=value ... (an engine slot, a named formula or a stat \
       formula)",
   );
   command.argument("slot").optional();
   command.argument("values").any();
   command.run(formula);

   group
      .command(
         "migrate",
         "turn pre-E6a stage and type chart data into the stages list and the chart tiers (saved when \
          it compiles)",
      )
      .run(migrate);
}

fn migrate(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let changed = project.step("Migrate stages and chart", || Ok(project.migrate()))?;

   if changed.is_empty() {
      println!("nothing to migrate");
      return Ok(0);
   }

   println!("migrated: {}", changed.join(", "));
   save_if_valid(&project)
}

fn validate(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let chosen = given.maybe("platform");

   if chosen.is_some_and(|platform| !PLATFORMS.contains(&platform)) {
      refuse!("--platform: one of {}", PLATFORMS.join(", "));
   }

   let targets = match chosen {
      Some(platform) => vec![platform.to_string()],
      None => game_files::targets(project.battle().path())?,
   };
   let mut status = 0;

   for target in targets {
      match project.compile(Some(&target)) {
         Ok(_) => println!("battle data compiles ({target})"),
         Err(problem) => {
            println!("{target}: {problem}");
            status = 1;
         }
      }
   }

   Ok(status)
}

fn formula(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let Some(name) = given.maybe("slot") else {
      let ruleset = project.ruleset().data();
      let named = named_formulas(&ruleset);

      for name in project.formula_names() {
         let kind = match () {
            () if FORMULA_SLOTS.iter().any(|(slot, _)| *slot == name) => "slot",
            () if named.contains(&name) => "named",
            () => "stat",
         };
         let entry = formula_entry(&ruleset, &name).unwrap_or_default();
         let bound = |index: usize| {
            let range = entry.get("range").and_then(Json::as_array);
            range
               .and_then(|range| range.get(index))
               .map_or("?".to_string(), plain)
         };
         let inputs = project.formula_inputs(&name);
         let inputs: Vec<&str> = inputs.iter().map(|(input, _)| input.as_str()).collect();
         println!(
            "{name} ({kind}; {}) = {}  [{}, {}]",
            inputs.join(", "),
            entry.get("expr").map_or(String::new(), plain),
            bound(0),
            bound(1)
         );
      }

      return Ok(0);
   };
   let mut values = InputValues::new();

   for word in given.list("values") {
      let Some((input, value)) = word.split_once('=') else {
         refuse!("values look like name=12, got {}", repr_text(&word));
      };
      let Some(value) = whole_number(value) else {
         refuse!("invalid literal for int() with base 10: {}", repr_text(value));
      };
      values.insert(input.to_string(), value);
   }

   println!("{}", project.formula(name, &values)?);
   Ok(0)
}

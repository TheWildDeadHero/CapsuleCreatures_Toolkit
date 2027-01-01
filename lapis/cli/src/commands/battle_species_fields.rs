//! `battle FILE species-field`: the numbers a game gives its species.

use studio_core::battle::structure::comma_words;
use studio_core::battle::structure::species_fields::FIELD_PROPERTIES;
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "species-field",
      "numeric data columns of every species, read by derived expressions as species.NAME: list | add | remove | \
       rename | move | set | value",
   );
   actions.commands_named("ACTION");
   actions.command("list", "every species field").run(list);

   let command = actions.command("add", "add a species field");
   command.argument("name");
   command
      .argument("--width")
      .whole()
      .required()
      .help("bits (1 to the engine's MAX_SPECIES_FIELD_BITS)");
   command
      .argument("--default")
      .whole()
      .help("the value of a species that gives none (default 0)");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add);

   let command = actions.command("remove", "remove a species field and the species' values of it");
   command.argument("name");
   command.run(remove);

   let command = actions.command(
      "rename",
      "rename a species field; species and derived expressions follow",
   );
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a species field up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(shift);

   let command = actions.command(
      "set",
      format!(
         "change a field: KEY one of {}; VALUE a number or null",
         FIELD_PROPERTIES.join(", ")
      ),
   );
   command.argument("name");
   command.argument("key").choices(FIELD_PROPERTIES);
   command.argument("value");
   command.run(set);

   let command = actions.command(
      "value",
      "a species' field values, or set one (null: the field's default)",
   );
   command.argument("species");
   command.argument("field").optional();
   command.argument("value").optional();
   command.run(value);

   let command = actions.command(
      "values",
      "a field's value names (group fields such as a race), or set them",
   );
   command.argument("name");
   command
      .argument("names")
      .optional()
      .help("comma separated (\"\": none)");
   command.run(values);

   let command = actions.command(
      "rename-value",
      "rename one value name; species and combination methods follow",
   );
   ["name", "old", "new"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(rename_value);
}

fn list(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.species_field_lines()?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let default = given.maybe_whole("default").map(Json::from);
   let index = project.step("Add species field", || {
      project.add_species_field(name, given.whole("width"), default, given.maybe_whole("at"))
   })?;
   println!("added species field {} at {index}", repr_text(name));
   save_if_valid(&project)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let lost = project.step("Remove species field", || {
      project.remove_species_field(given.text("name"))
   })?;
   lost.iter().for_each(|line| println!("lost its value: {line}"));
   save_if_valid(&project)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename species field", || {
      project.rename_species_field(given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} species / derived entries updated");
   save_if_valid(&project)
}

fn shift(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move species field", || {
      project.move_species_field(name, distance(given))
   })?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Set species field", || {
      let value = json_value(given.text("value"));
      project
         .set_species_field(given.text("name"), given.text("key"), value)
         .map(|_| ())
   })
}

fn value(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let species = given.text("species");

   match (given.maybe("field"), given.maybe("value")) {
      (None, _) => {
         for own in project.species_field_values(species)? {
            let missing = if own.is_own { "" } else { " (default)" };
            println!("{} {}{missing}", own.field.name, plain(&own.value));
         }

         Ok(0)
      }
      (Some(_), None) => refuse!("give the value too (null: the field's default)"),
      (Some(field), Some(value)) => edit_and_save(&project, "Species field value", || {
         project
            .set_species_field_value(species, field, json_value(value))
            .map(|_| ())
      }),
   }
}

fn values(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let Some(names) = given.maybe("names") else {
      let fields = project.species_fields();
      let Some(field) = fields.iter().find(|field| field.name == name) else {
         refuse!("no species field {}", repr_text(name));
      };
      let shown = field.values.join(", ");
      println!(
         "{}",
         if shown.is_empty() {
            "no value names"
         } else {
            &shown
         }
      );
      return Ok(0);
   };
   edit_and_save(&project, "Species field values", || {
      project
         .set_species_field_names(name, comma_words(names))
         .map(|_| ())
   })
}

fn rename_value(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename species field value", || {
      project.rename_species_field_value(given.text("name"), given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} places updated");
   save_if_valid(&project)
}

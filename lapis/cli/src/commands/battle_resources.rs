//! `battle FILE resource`: what creatures and moves spend, and what moves cost.

use studio_core::battle::BattleProject;
use studio_core::battle::Kind;
use studio_core::battle::structure::resources::{NewResource, RESOURCE_FIELDS};
use studio_core::compilers::battle::resources::MOVE;
use studio_core::json::{Json, plain, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// Adds the command to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "resource",
      "the resources: list | add | remove | rename | move | scope | set | cost | base",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "every resource and each target's resource budget")
      .run(list);

   let command = actions.command(
      "add",
      "add a resource (refilled every battle until it names a persist role)",
   );
   command.argument("name");
   command
      .argument("scope")
      .help("battler (one pool per battler) or move (one pool per move slot)");
   command
      .argument("--label")
      .help("in-game text (default: the name)");
   command
      .argument("--stat")
      .help("a battler resource's maximum (default: the first stat no resource takes)");
   command
      .argument("--base")
      .help("a move resource's move field (default: its name; every move gets it)");
   command
      .argument("--at")
      .whole()
      .help("position in the payment order (default: the end)");
   command.run(add);

   let command = actions.command("remove", "remove a resource no move cost or effect logic names");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove resource", || {
         project.remove_resource(given.text("name"))
      })
   });

   let command = actions.command(
      "rename",
      "rename a resource; costs, its base field and effect logic follow",
   );
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a resource up or down the payment order");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(step);

   let command = actions.command("scope", "change a resource's scope (the other scope's keys go)");
   command.argument("name");
   command.argument("scope");
   command.run(set_scope);

   let fields = RESOURCE_FIELDS.join(", ");
   let command = actions.command(
      "set",
      format!("change a resource: KEY one of {fields}; VALUE (null: the default)"),
   );
   command.argument("name");
   command.argument("key").choices(RESOURCE_FIELDS);
   command.argument("value");
   command.run(set);

   let command = actions.command(
      "cost",
      "a move's cost of each resource; RESOURCE AMOUNT sets one (number, named formula, null: the default)",
   );
   command.argument("move");
   command.argument("resource").optional();
   command.argument("amount").optional();
   command
      .argument("--reset")
      .flag()
      .help("drop the move's own cost: it pays the default");
   command.run(cost);

   let command = actions.command("base", "set a move's base of a move resource");
   command.argument("move");
   command.argument("resource");
   command.argument("value").whole();
   command.run(base);
}

fn list(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let lines = project.resource_lines(&project.targets()?)?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let new = NewResource {
      name: given.text("name"),
      scope: given.text("scope"),
      label: given.maybe("label"),
      stat: given.maybe("stat"),
      base: given.maybe("base"),
      index: given.maybe_whole("at"),
   };
   let place = project.step("Add resource", || project.add_resource(&new))?;
   println!("added resource {} at {place}", repr_text(new.name));
   save_if_valid(&project)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (old, new) = (given.text("old"), given.text("new"));
   let scenarios = project.scenarios_with_resource(old);
   let count = project.step("Rename resource", || project.rename_resource(old, new))?;
   println!("renamed; {count} reference(s) updated");
   scenarios
      .iter()
      .for_each(|line| println!("bench scenario follows: {line}"));
   save_if_valid(&project)
}

fn step(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move resource", || project.move_resource(name, distance(given)))?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn set_scope(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, scope) = (given.text("name"), given.text("scope"));

   if !project.step("Resource scope", || project.set_resource_scope(name, scope))? {
      println!("{name} is a {scope} resource already");
   }

   save_if_valid(&project)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (key, text) = (given.text("key"), given.text("value"));
   let value = match json_value(text) {
      value if key == "regen" || value.is_null() => value,
      _ => text.into(),
   };
   edit_and_save(&project, "Set resource", || {
      project.set_resource(given.text("name"), key, &value)
   })
}

fn print_costs(project: &BattleProject, name: &str) -> Outcome<u8> {
   for row in project.move_costs(name)? {
      let mark = if row.is_default { " (default)" } else { "" };
      println!("{} ({}): {}{mark}", row.resource, row.scope, plain(&row.amount));
   }

   Ok(0)
}

fn cost(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("move");

   if given.flag("reset") {
      project.step("Reset cost", || project.reset_move_cost(name))?;
      return save_if_valid(&project);
   }

   let Some(resource) = given.maybe("resource") else {
      return print_costs(&project, name);
   };
   let Some(amount) = given.maybe("amount") else {
      refuse!("resource cost MOVE RESOURCE AMOUNT (a number, a named formula or null)");
   };
   let amount = Some(json_value(amount)).filter(|amount: &Json| !amount.is_null());
   edit_and_save(&project, "Move cost", || {
      project.set_move_cost(name, resource, amount.as_ref())
   })
}

fn base(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, resource) = (given.text("move"), given.text("resource"));
   let rows = project.move_bases(Some(name))?;
   let Some(row) = rows.iter().find(|row| row.resource == resource) else {
      let names = project.resource_names(Some(MOVE));
      let names = if names.is_empty() {
         "none".to_string()
      } else {
         names.join(", ")
      };
      refuse!("{} is not a move resource ({names})", repr_text(resource));
   };
   let value = Some(given.whole("value").into());
   edit_and_save(&project, "Move base", || {
      project.change_field(Kind::Moves, name, &row.field, value)
   })
}

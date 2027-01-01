//! `battle FILE transform | form | yield | transformation | training`: what creatures become, and what training gives.

use studio_core::battle::species_growth::{
   FORM_FIELDS, NewTransform, TRANSFORM_FIELDS, WHEN_KEY, YieldRow, change_text,
};
use studio_core::battle::structure::comma_words;
use studio_core::battle::structure::transformation::{
   BLOCKED_KEY, CONTEXT_FIELDS, CONTEXT_VALUES_KEY, TRAINING_FIELDS, TRANSFORMATION_FIELDS,
};
use studio_core::compilers::battle::growth::{BASE_FORM, GAIN_ARGUMENTS, TRIGGERS};
use studio_core::json::{Json, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser, whole_number};

/// The word for a stat without a yield.
const NO_FIELD: &str = "none";

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_transforms(group);
   register_forms(group);
   let command = group.command("yield", "a species' training yields, or set one");
   command.argument("species");
   command.argument("stat").optional();
   command.argument("value").optional();
   command.run(yields);
   register_transformation(group);
   register_training(group);
}

fn register_transforms(group: &mut Parser) {
   let actions = group.command(
      "transform",
      "a species' transformation rules: list | add | remove | move | set | preview",
   );
   actions.commands_named("ACTION");
   let command = actions.command("list", "a species' rules, forms and yields");
   command.argument("species");
   command.run(list_transforms);

   let command = actions.command("add", "add a rule");
   ["species", "into", "when"].iter().for_each(|name| {
      command.argument(name);
   });
   command.argument("--on").help(format!(
      "triggers, comma separated ({}); default: every trigger the expression can hold for",
      TRIGGERS.join(", ")
   ));
   command
      .argument("--takes-item")
      .flag()
      .help("the held item is used up");
   command
      .argument("--also")
      .help("a second creature made beside it");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_transform);

   let command = actions.command("remove", "remove a rule");
   command.argument("species");
   command.argument("index").whole();
   command.run(remove_transform);

   let command = actions.command("move", "move a rule up or down");
   command.argument("species");
   command.argument("index").whole();
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_transform);

   let command = actions.command("set", "set a rule's field (null: left out)");
   command.argument("species");
   command.argument("index").whole();
   command.argument("field").choices(TRANSFORM_FIELDS);
   command.argument("value");
   command.run(set_transform);

   let command = actions.command("preview", "which rule fires for a record in a trigger context");
   command.argument("species");
   command.argument("trigger").choices(TRIGGERS);
   command
      .argument("--item")
      .help("the context's item (item_use: used; trade: held)");
   command
      .argument("--context")
      .repeats()
      .help("NAME=VALUE (a number or a value name)");
   command
      .argument("roles")
      .any()
      .help("ROLE=VALUE or ROLE.STAT=VALUE");
   command.run(preview_transform);
}

fn register_forms(group: &mut Parser) {
   let actions = group.command("form", "a species' forms: add | remove | rename | set");
   actions.commands_named("ACTION");
   let command = actions.command(
      "add",
      format!("add a form ({BASE_FORM}: the rule back to its own form)"),
   );
   command.argument("species");
   command.argument("name");
   command
      .argument("--when")
      .help("the expression choosing it (none: effect logic only)");
   command.argument("--on").help("its triggers, comma separated");
   command.run(add_form);

   let command = actions.command("remove", "remove a form");
   command.argument("species");
   command.argument("name");
   command
      .argument("--force")
      .flag()
      .help("even though saved records keep their form numbers");
   command.run(remove_form);

   let command = actions.command("rename", "rename a form (its effect logic follows)");
   ["species", "old", "new"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(rename_form);

   let command = actions.command("set", "set a form's override or rule (null: the species' own)");
   command.argument("species");
   command.argument("name");
   command.argument("field").choices(FORM_FIELDS);
   command.argument("value");
   command.run(set_form);
}

fn register_transformation(group: &mut Parser) {
   let actions = group.command(
      "transformation",
      "the structure's transformation section: show | set | context",
   );
   actions.commands_named("ACTION");
   actions
      .command("show", "the section and the context values")
      .run(show_transformation);
   let command = actions.command(
      "set",
      "set cancel (triggers), blocked (an expression), learn (true / false) or form_role",
   );
   command.argument("field").choices(TRANSFORMATION_FIELDS);
   command.argument("value");
   command.run(set_transformation);

   let contexts = actions.command("context", "context values: add | remove | set");
   contexts.commands_named("ACTION");
   let command = contexts.command("add", "add a context value");
   command.argument("name");
   command
      .argument("--values")
      .help("value names, comma separated (value 0 first)");
   command.argument("--range").help("LO,HI");
   command.argument("--default").help("a number or a value name");
   command.run(add_context);
   let command = contexts.command("remove", "remove a context value no rule reads");
   command.argument("name");
   command.run(remove_context);
   let command = contexts.command(
      "set",
      "set a context value's values, range or default (null: left out)",
   );
   command.argument("name");
   command.argument("field").choices(CONTEXT_FIELDS);
   command.argument("value");
   command.run(set_context);
}

fn register_training(group: &mut Parser) {
   let actions = group.command(
      "training",
      "the structure's training values: show | on | off | set | yield | preview",
   );
   actions.commands_named("ACTION");
   actions
      .command("show", "the gain, the caps and the yield fields")
      .run(show_transformation);
   let command = actions.command("on", "give the structure training values");
   command.argument("gain").help(format!(
      "a ruleset formula taking ({})",
      GAIN_ARGUMENTS.join(", ")
   ));
   command.run(enable_training);
   actions
      .command("off", "remove the training section")
      .run(disable_training);
   let command = actions.command(
      "set",
      "set the gain, a cap or the training point (null: the engine's default / none)",
   );
   command.argument("field").choices(TRAINING_FIELDS);
   command.argument("value");
   command.run(set_training);
   let command = actions.command("yield", "the species field holding a stat's yield");
   command.argument("stat");
   command
      .argument("field")
      .help(format!("a species field, or {NO_FIELD}"));
   command.run(set_yield_field);
   let command = actions.command("preview", "what defeating a foe gives each stat");
   command.argument("foe");
   command.argument("--level").whole().required();
   command
      .argument("--values")
      .help("the receiver's training values, comma separated (default 0)");
   command.run(preview_training);
}

/// Reads NAME=VALUE and NAME.PART=VALUE.
fn assignments(texts: &[String], what: &str) -> Outcome<Json> {
   let mut read = Json::object([]);

   for text in texts {
      let Some((name, value)) = text.split_once('=').filter(|(name, _)| !name.is_empty()) else {
         refuse!("{what}: NAME=VALUE (got {})", repr_text(text));
      };

      match name.split_once('.') {
         Some((role, part)) => read.object_or_new(role).set(part, json_value(value)),
         None => read.set(name, json_value(value)),
      };
   }

   Ok(read)
}

fn list_transforms(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.growth_lines(given.text("species"))?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_transform(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (species, into) = (given.text("species"), given.text("into"));
   let new = NewTransform {
      into,
      when: given.text("when"),
      on: given.maybe("on"),
      takes_item: given.flag("takes_item"),
      also: given.maybe("also"),
   };
   let index = project.step("Add transformation", || {
      project.add_transform(species, &new, given.maybe_whole("at"))
   })?;
   println!("added rule {index}: {species} -> {into}");
   save_if_valid(&project)
}

fn remove_transform(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove transformation", || {
      project.remove_transform(given.text("species"), given.whole("index"))
   })
}

fn move_transform(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let index = given.whole("index");
   let is_moved = project.step("Move transformation", || {
      project.move_transform(given.text("species"), index, distance(given))
   })?;
   check_moved(is_moved, &format!("rule {index}"), given)?;
   save_if_valid(&project)
}

/// The value of a field: a rule is taken as it is written.
fn field_value(given: &Arguments) -> Json {
   if given.text("field") == WHEN_KEY {
      given.text("value").into()
   } else {
      json_value(given.text("value"))
   }
}

fn set_transform(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Set transformation", || {
      project.set_transform(
         given.text("species"),
         given.whole("index"),
         given.text("field"),
         field_value(given),
      )
   })
}

fn preview_transform(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (species, trigger) = (given.text("species"), given.text("trigger"));
   let contexts: Vec<String> = given.each("context").concat();
   let preview = project.preview_growth(
      species,
      &assignments(&given.list("roles"), "role")?,
      trigger,
      given.maybe("item"),
      &assignments(&contexts, "context")?,
   )?;
   println!("{species} on {trigger}: {}", change_text(preview.change.as_ref()));

   for rule in &preview.rules {
      let state = if rule.holds { "holds" } else { "does not hold" };
      let listens = if rule.listens {
         String::new()
      } else {
         format!(" (not looked at on {trigger})")
      };
      println!("  {}: {} {state}{listens}", rule.owner, rule.when);
   }

   Ok(0)
}

fn add_form(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Add form", || {
      let (when, on) = (given.maybe("when"), given.maybe("on"));
      project
         .add_form(given.text("species"), given.text("name"), when, on, &[])
         .map(|_| ())
   })
}

fn remove_form(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (species, name) = (given.text("species"), given.text("name"));

   if let Some(warning) = project.form_removal_warning(species, name)? {
      if !given.flag("force") {
         refuse!("{warning} (not changed; --force to remove it anyway)");
      }

      println!("warning: {warning}");
   }

   edit_and_save(&project, "Remove form", || project.remove_form(species, name))
}

fn rename_form(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename form", || {
      project.rename_form(given.text("species"), given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} effect logic reference(s) updated");
   save_if_valid(&project)
}

fn set_form(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Set form", || {
      project.set_form(
         given.text("species"),
         given.text("name"),
         given.text("field"),
         field_value(given),
      )
   })
}

fn yields(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let species = given.text("species");

   match (given.maybe("stat"), given.maybe("value")) {
      (None, _) => {
         let lines = project.yields(species)?;
         lines
            .iter()
            .map(YieldRow::numbers)
            .for_each(|line| println!("{line}"));
         Ok(0)
      }
      (Some(_), None) => refuse!("give the value too (null: the field's default)"),
      (Some(stat), Some(value)) => edit_and_save(&project, "Set yield", || {
         project.set_yield(species, stat, json_value(value)).map(|_| ())
      }),
   }
}

fn show_transformation(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.transformation_lines();
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn set_transformation(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (field, value) = (given.text("field"), given.text("value"));
   let value = if field == BLOCKED_KEY {
      value.into()
   } else {
      json_value(value)
   };
   edit_and_save(&project, "Set transformation", || {
      project.set_transformation(field, value)
   })
}

/// Whole numbers between commas.
fn wholes(text: &str) -> Option<Vec<i64>> {
   text.split(',').map(whole_number).collect()
}

fn add_context(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let values = given.maybe("values").map_or(Vec::new(), comma_words);
   let range = match given.maybe("range").filter(|range| !range.is_empty()) {
      None => None,
      Some(text) => match wholes(text).as_deref() {
         Some([lowest, highest]) => Some((*lowest, *highest)),
         _ => refuse!("--range: LO,HI (got {})", repr_text(text)),
      },
   };
   let default = given.maybe("default").map(json_value);
   edit_and_save(&project, "Add context value", || {
      project
         .add_context(given.text("name"), &values, range, default)
         .map(|_| ())
   })
}

fn remove_context(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Remove context value", || {
      project.remove_context(given.text("name"))
   })
}

fn set_context(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, field) = (given.text("name"), given.text("field"));
   let value = json_value(given.text("value"));

   if field == CONTEXT_VALUES_KEY
      && let Some(warning) = project.context_order_warning(name, &value)
   {
      println!("warning: {warning}");
   }

   edit_and_save(&project, "Set context value", || {
      project.set_context(name, field, value)
   })
}

fn enable_training(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Training on", || {
      project.enable_training(given.text("gain"))
   })
}

fn disable_training(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Training off", || project.disable_training())
}

fn set_training(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, "Set training", || {
      project.set_training(given.text("field"), json_value(given.text("value")))
   })
}

fn set_yield_field(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let field = Some(given.text("field")).filter(|field| *field != NO_FIELD);
   edit_and_save(&project, "Training yield", || {
      project.set_yield_field(given.text("stat"), field)
   })
}

fn preview_training(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let values = match given.maybe("values").filter(|values| !values.is_empty()) {
      None => None,
      Some(text) => match wholes(text) {
         Some(values) => Some(values),
         None => refuse!(
            "--values: whole numbers, comma separated (got {})",
            repr_text(text)
         ),
      },
   };
   let foe = given.text("foe");
   let preview = project.preview_training(foe, given.whole("level"), values)?;
   let mut gained = false;

   for ((name, before), after) in preview.stats.iter().zip(&preview.before).zip(&preview.after) {
      if after != before {
         gained = true;
         println!("{name}: {before} + {} = {after}", after - before);
      }
   }

   if !gained {
      println!("defeating {foe} gives nothing (its yields, or the caps)");
   }

   Ok(0)
}

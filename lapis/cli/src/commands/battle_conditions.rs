//! `battle FILE condition|flag|tag|category`: the records of conditions, the lists of plain names and the move
//! categories.

use studio_core::battle::Kind;
use studio_core::battle::structure::conditions::{ConditionBudget, ConditionKind, condition_fields};
use studio_core::battle::structure::move_categories::CategorySource;
use studio_core::battle::structure::name_lists::NameList;
use studio_core::json::{Json, repr_text};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The word for no stat, no tag.
const NOTHING: &str = "none";

/// The words that turn something on and off.
const SWITCH: [&str; 2] = ["on", "off"];

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_conditions(group);
   register_names(group, "flag", NameList::MoveFlags);
   register_names(group, "tag", NameList::Tags);
   register_categories(group);
}

/// Adds `move NAME up|down`.
fn add_move<'a>(actions: &'a mut Parser, what: &str) -> &'a mut Parser {
   let command = actions.command("move", format!("move a {what} up or down (its engine index)"));
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command
}

fn register_conditions(group: &mut Parser) {
   let kinds = group.command(
      "condition",
      "condition records: KIND list | show | add | remove | rename | move | set | text, or budget",
   );
   kinds.commands_named("KIND");
   kinds
      .command(
         "budget",
         "the condition budgets (volatile bits, counters, words, status ids, ...)",
      )
      .run(show_budget);

   for kind in ConditionKind::ALL {
      let word = kind.word();
      let actions = kinds.command(word, format!("the {word} records"));
      actions.commands_named("ACTION");
      actions
         .command("list", "the records with their fields")
         .run(move |given| list_conditions(given, kind));

      let command = actions.command("show", "one record: fields, texts, what names it");
      command.argument("name");
      command.run(move |given| show_condition(given, kind));

      let command = actions.command("add", "add a record (a copy with --copy)");
      command.argument("name");
      command.argument("--copy").help("the record to copy");
      command
         .argument("--at")
         .whole()
         .help("position (default: the end)");
      command.run(move |given| add_condition(given, kind));

      let command = actions.command("remove", "remove a record no effect logic names");
      command.argument("name");
      command.run(move |given| {
         let project = open(given)?;
         edit_and_save(&project, &format!("Remove {word}"), || {
            project.remove_condition(kind, given.text("name"))
         })
      });

      let command = actions.command("rename", "rename a record and the effect logic naming it");
      command.argument("old");
      command.argument("new");
      command.run(move |given| rename_condition(given, kind));

      add_move(actions, word).run(move |given| {
         let project = open(given)?;
         let name = given.text("name");
         let is_moved = project.step(&format!("Move {word}"), || {
            project.move_condition(kind, name, distance(given))
         })?;
         check_moved(is_moved, name, given)?;
         save_if_valid(&project)
      });

      let fields: Vec<&str> = condition_fields(kind).iter().map(|(key, _)| *key).collect();
      let command = actions.command(
         "set",
         format!(
            "change a field: KEY one of {}; VALUE JSON (null: the default)",
            fields.join(", ")
         ),
      );
      command.argument("name");
      command.argument("key").choices(fields);
      command.argument("value");
      command.run(move |given| {
         let project = open(given)?;
         let key = given.text("key");
         edit_and_save(&project, &format!("Set {word} {key}"), || {
            project.set_condition_field(kind, given.text("name"), key, &json_value(given.text("value")))
         })
      });

      let command = actions.command("text", "set one text (or --message KEY, or --clear)");
      command.argument("name");
      command.argument("slot");
      command.argument("text").optional();
      command
         .argument("--message")
         .help("an engine message (volatiles, side and field conditions)");
      command.argument("--clear").flag().help("remove the text");
      command.run(move |given| set_condition_text(given, kind));
   }
}

fn register_names(group: &mut Parser, word: &str, list: NameList) {
   let actions = group.command(
      word,
      format!("the {}: list | add | remove | rename | move", list.key()),
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the names with their use counts, and the budget")
      .run(move |given| {
         let lines = open(given)?.list_name_lines(list)?;
         lines.iter().for_each(|line| println!("{line}"));
         Ok(0)
      });

   let command = actions.command("add", format!("add a {word}"));
   command.argument("name");
   command
      .argument("--at")
      .whole()
      .help("position (its bit; default: the end)");
   command.run(move |given| add_name(given, list));

   let command = actions.command("remove", format!("remove a {word} nothing uses"));
   command.argument("name");
   command.run(move |given| {
      let project = open(given)?;
      edit_and_save(&project, &format!("Remove {}", list.word()), || {
         project.remove_list_name(list, given.text("name"))
      })
   });

   let command = actions.command(
      "rename",
      format!("rename a {word}; every use follows (moves, records, effect logic)"),
   );
   command.argument("old");
   command.argument("new");
   command.run(move |given| rename_name(given, list));

   add_move(actions, word).run(move |given| {
      let project = open(given)?;
      let name = given.text("name");
      let is_moved = project.step(&format!("Move {}", list.word()), || {
         project.move_list_name(list, name, distance(given))
      })?;
      check_moved(is_moved, name, given)?;
      save_if_valid(&project)
   });

   if list == NameList::Tags {
      let command = actions.command(
         "weather-suppress",
         "the tag whose holders keep the weather from acting: [NAME|none]",
      );
      command.argument("name").optional();
      command.run(weather_suppress);
   }
}

fn register_categories(group: &mut Parser) {
   let actions = group.command(
      "category",
      "move categories: list | add | damage | remove | rename | move | mode | type",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the categories, their damage stats and moves")
      .run(list_categories);

   let command = actions.command(
      "add",
      "add a category (non-damaging without --offense / --defense)",
   );
   command.argument("name");
   command
      .argument("--offense")
      .help("the stat its damage attacks with");
   command.argument("--defense").help("the stat its damage meets");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(add_category);

   let command = actions.command("damage", "the stats its damage uses (none none: non-damaging)");
   command.argument("name");
   command.argument("offense");
   command.argument("defense");
   command.run(set_damage);

   let command = actions.command("remove", "remove a category nothing names");
   command.argument("name");
   command.run(|given| {
      let project = open(given)?;
      edit_and_save(&project, "Remove category", || {
         project.remove_category(given.text("name"))
      })
   });

   let command = actions.command(
      "rename",
      "rename a category; moves, rules.self_hit, category_by_type and effect logic follow",
   );
   command.argument("old");
   command.argument("new");
   command.run(rename_category);
   add_move(actions, "category").run(move_category);

   let command = actions.command(
      "mode",
      "where a damaging move's category comes from: the move, or its type (category_by_type: each type takes its \
       moves' most common damaging category)",
   );
   command.argument("mode").choices(CategorySource::WORDS);
   command
      .argument("--default")
      .help("type mode: the category of a type without damaging moves (default: the first damaging one)");
   command.run(set_mode);

   let command = actions.command(
      "type",
      "type mode: the damaging category a type gives its damaging moves",
   );
   command.argument("type");
   command.argument("category");
   command.run(set_type);

   let command = actions.command(
      "hit",
      "move mode: the category a damaging move hits with when the move_type point changed its type follows the hit \
       type (on: each type its moves' most common one)",
   );
   command.argument("value").choices(SWITCH);
   command
      .argument("--default")
      .help("on: the category of a type without damaging moves (default: the first damaging one)");
   command.run(set_hit);

   let command = actions.command(
      "hit-type",
      "the damaging category a hit of this type takes (hit types' categories on)",
   );
   command.argument("type");
   command.argument("category");
   command.run(set_hit_type);
}

// -- conditions -------------------------------------------------------------------------------------------------------

fn show_budget(given: &Arguments) -> Outcome<u8> {
   let budgets = open(given)?.condition_budgets();
   let lines = budgets.iter().map(ConditionBudget::text);
   lines.for_each(|line| println!("{line}"));
   Ok(0)
}

fn list_conditions(given: &Arguments, kind: ConditionKind) -> Outcome<u8> {
   let lines = open(given)?.condition_lines(kind);
   lines.iter().for_each(|line| println!("{}", line.trim()));
   Ok(0)
}

fn show_condition(given: &Arguments, kind: ConditionKind) -> Outcome<u8> {
   let lines = open(given)?.condition_report(kind, given.text("name"))?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_condition(given: &Arguments, kind: ConditionKind) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let place = project.step(&format!("Add {}", kind.word()), || {
      project.add_condition(kind, name, given.maybe("copy"), given.maybe_whole("at"))
   })?;
   println!("added {} {} at {place}", kind.word(), repr_text(name.trim()));
   save_if_valid(&project)
}

fn rename_condition(given: &Arguments, kind: ConditionKind) -> Outcome<u8> {
   let project = open(given)?;
   let (old, new) = (given.text("old"), given.text("new"));
   let scenarios = project.condition_scenarios(kind, old);
   let count = project.step(&format!("Rename {}", kind.word()), || {
      project.rename_condition(kind, old, new)
   })?;
   println!("renamed; {count} reference(s) updated");
   scenarios
      .iter()
      .for_each(|place| println!("bench scenario follows: {place}"));
   save_if_valid(&project)
}

fn set_condition_text(given: &Arguments, kind: ConditionKind) -> Outcome<u8> {
   let (text, message, is_cleared) = (given.maybe("text"), given.maybe("message"), given.flag("clear"));
   let count = [text.is_some(), message.is_some(), is_cleared];

   if count.into_iter().filter(|is_given| *is_given).count() != 1 {
      refuse!("give the text, --message KEY or --clear");
   }

   let value = match message.filter(|message| !message.is_empty()) {
      Some(message) => Json::object([("message", message.into())]),
      None => text.into(),
   };
   let project = open(given)?;
   edit_and_save(&project, &format!("{} text", kind.word()), || {
      project.set_condition_text(kind, given.text("name"), given.text("slot"), &value)
   })
}

// -- plain names ------------------------------------------------------------------------------------------------------

fn add_name(given: &Arguments, list: NameList) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let place = project.step(&format!("Add {}", list.word()), || {
      project.add_list_name(list, name, given.maybe_whole("at"))
   })?;
   println!("added {} {} at {place}", list.word(), repr_text(name.trim()));
   save_if_valid(&project)
}

fn rename_name(given: &Arguments, list: NameList) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step(&format!("Rename {}", list.word()), || {
      project.rename_list_name(list, given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} use(s) updated");
   save_if_valid(&project)
}

fn weather_suppress(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let Some(name) = given.maybe("name") else {
      let tag = project.weather_suppress_tag().filter(|tag| !tag.is_empty());
      println!("{}", tag.as_deref().unwrap_or(NOTHING));
      return Ok(0);
   };
   edit_and_save(&project, "Weather suppress tag", || {
      project.set_weather_suppress_tag(given_stat(Some(name)))
   })
}

// -- categories -------------------------------------------------------------------------------------------------------

/// A word unless it is the one for nothing.
fn given_stat(word: Option<&str>) -> Option<&str> {
   word.filter(|word| *word != NOTHING)
}

fn list_categories(given: &Arguments) -> Outcome<u8> {
   let lines = open(given)?.category_lines()?;
   lines.iter().for_each(|line| println!("{line}"));
   Ok(0)
}

fn add_category(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let damage = (
      given_stat(given.maybe("offense")),
      given_stat(given.maybe("defense")),
   );
   let place = project.step("Add category", || {
      project.add_category(name, damage, given.maybe_whole("at"))
   })?;
   println!("added category {} at {place}", repr_text(name.trim()));
   save_if_valid(&project)
}

fn set_damage(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let stat = |key: &str| given_stat(given.maybe(key));
   edit_and_save(&project, "Category damage", || {
      project.set_category_damage(given.text("name"), stat("offense"), stat("defense"))
   })
}

fn rename_category(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename category", || {
      project.rename_entry(Kind::Categories, given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} reference(s) updated");
   save_if_valid(&project)
}

fn move_category(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move category", || {
      project.move_entry(Kind::Categories, name, distance(given))
   })?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn set_mode(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let source = CategorySource::of(given.text("mode"))?;
   let changed = project.step("Category mode", || {
      project.set_category_source(source, given.maybe("default"))
   })?;
   let note = if changed == 0 {
      String::new()
   } else {
      format!("; {changed} move(s) take their type's")
   };
   println!("categories come from the {}{note}", source.word());
   save_if_valid(&project)
}

fn set_type(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (type_name, category) = (given.text("type"), given.text("category"));
   let changed = project.step("Type category", || project.set_type_category(type_name, category))?;
   let note = if changed == 0 {
      String::new()
   } else {
      format!("; {changed} move(s) follow")
   };
   println!("{type_name}: {category}{note}");
   save_if_valid(&project)
}

fn set_hit(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let word = given.text("value");
   let is_changed = project.step("Hit categories", || {
      project.use_hit_categories(word == SWITCH[0], given.maybe("default"))
   })?;

   if !is_changed {
      println!("the hit types' categories are already {word}");
   }

   save_if_valid(&project)
}

fn set_hit_type(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (type_name, category) = (given.text("type"), given.text("category"));
   project.step("Hit type category", || {
      project.set_hit_category(type_name, category)
   })?;
   println!("a {type_name} hit: {category}");
   save_if_valid(&project)
}

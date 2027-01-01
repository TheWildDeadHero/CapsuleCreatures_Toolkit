//! `battle FILE combine`: the combination methods.

use studio_core::battle::BattleProject;
use studio_core::battle::structure::combination::{
   AFTERWARDS_KEY, DELIVERY_KEY, EGGS_KEY, LABEL_KEY, LEVEL_KEY, MoveSettings, SourceSettings, VALUE_KEYS,
   parse_items, parse_matchers, parse_names, parse_state, parse_weight, slot_afterwards_choices,
};
use studio_core::battle::test_saves::TestSave;
use studio_core::compilers::battle::combine::{
   ANY_MATCHER, CHOOSERS, CombineInput, DEFAULT_COUNT, FROM_BOXES_KEY, HELD_KEY, LIST_ENTRIES, LIST_NAMES,
   MESSAGE_MOMENTS, MOVE_SOURCES, OWN_NAMES, PICK_CHOICES, PICK_ELSE, RESULT_CHOOSER_KEY, RULE_KINDS,
   WEIGHT_KEY,
};
use studio_core::compilers::battle::growth::as_whole;
use studio_core::json::Json;
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, distance, edit_and_save, json_value, open, save_if_valid};
use crate::parser::{Arguments, Parser};

/// The keys `set` writes.
const SET_KEYS: [&str; 11] = [
   LABEL_KEY,
   "kind",
   DELIVERY_KEY,
   AFTERWARDS_KEY,
   HELD_KEY,
   EGGS_KEY,
   LEVEL_KEY,
   VALUE_KEYS[0],
   VALUE_KEYS[1],
   RESULT_CHOOSER_KEY,
   FROM_BOXES_KEY,
];

/// The words of a switch.
const ON_OFF: [&str; 2] = ["on", "off"];

/// What `slot --afterwards` takes for what the method says.
const METHOD_WORD: &str = "method";

/// What an item among a preview's inputs starts with.
const ITEM_PREFIX: &str = "item=";

/// The actions on a table that take a number of arguments after it.
const TABLE_ACTIONS: [(&str, usize); 5] = [
   ("add", 1),
   ("remove", 0),
   ("rename", 1),
   ("key", 1),
   ("symmetric", 1),
];

/// The arguments of `table cell` after the table: a pair, and maybe its group.
const CELL_ARGUMENTS: std::ops::RangeInclusive<usize> = 2..=3;

/// Adds the command to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "combine",
      "combination methods: list | show | add | remove | rename | move | set | count | slot | table | rule | moves | \
       source | lists | message | preview",
   );
   actions.commands_named("ACTION");
   register_methods(actions);
   register_slot(actions);
   register_results(actions);
   register_inheritance(actions);

   let command = actions.command("message", "the battle message at a moment");
   command.argument("name");
   command.argument("moment").choices(MESSAGE_MOMENTS);
   command.argument("key").optional();
   command.run(|given| {
      change(given, "Combination message", |project, name| {
         project.set_combine_message(name, given.text("moment"), given.maybe("key"))
      })
   });

   let command = actions.command("preview", "what a combination gives (no random parts)");
   command.argument("name");
   command
      .argument("records")
      .any()
      .help("SPECIES[:LEVEL], or item=ITEM[:HELD]");
   command
      .argument("--context")
      .repeats()
      .help("NAME=VALUE (a context value, flag.NAME, var.NAME)");
   command
      .argument("--save")
      .help("a test save whose boxed creatures are the inputs");
   command
      .argument("--slots")
      .help("their storage slots, comma separated");
   command.run(preview);
}

fn register_methods(actions: &mut Parser) {
   actions.command("list", "every method").run(|given| {
      let lines = open(given)?.combine_method_lines()?;

      if lines.is_empty() {
         println!("no combination methods");
      }

      lines.iter().for_each(|line| println!("{line}"));
      Ok(0)
   });

   let command = actions.command("show", "one method in full");
   command.argument("name");
   command.run(|given| {
      let lines = open(given)?.combine_method_text(given.text("name"))?;
      lines.iter().for_each(|line| println!("{line}"));
      Ok(0)
   });

   let command = actions.command("add", "add an immediate method");
   command.argument("name");
   command
      .argument("--count")
      .whole()
      .default(DEFAULT_COUNT)
      .help("its inputs");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command.run(|given| {
      change(given, "Add combination method", |project, name| {
         project.add_combine_method(name, given.whole("count"), given.maybe_whole("at"))
      })
   });

   let command = actions.command("remove", "remove a method");
   command.argument("name");
   command.run(|given| {
      change(given, "Remove combination method", |project, name| {
         project.remove_combine_method(name)
      })
   });

   let command = actions.command("rename", "rename a method; effect logic and scripts follow");
   command.argument("old");
   command.argument("new");
   command.run(rename);

   let command = actions.command("move", "move a method up or down");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(|given| {
      change(given, "Move combination method", |project, name| {
         project.move_combine_method(name, distance(given))
      })
   });

   let command = actions.command("set", "one of a method's keys");
   command.argument("name");
   command.argument("key").choices(SET_KEYS);
   command.argument("value");
   command.run(|given| {
      let (key, value) = (given.text("key"), given.text("value"));
      change(given, &format!("Combination {key}"), |project, name| match key {
         LABEL_KEY => project.set_combine_label(name, value),
         LEVEL_KEY => project.set_combine_level(name, value),
         EGGS_KEY | FROM_BOXES_KEY => project.set_combine_switch(name, key, switch(value, key)?),
         key if VALUE_KEYS.contains(&key) => project.set_combine_value(name, key, value),
         _ => project.set_combine_choice(name, key, value),
      })
   });

   let command = actions.command("count", "the input count");
   command.argument("name");
   command.argument("lo").whole();
   command.argument("hi").whole().optional();
   command.run(|given| {
      let least = given.whole("lo");
      let most = given.maybe_whole("hi").unwrap_or(least);
      change(given, "Combination inputs", |project, name| {
         project.set_combine_count(name, least, most)
      })
   });
}

fn register_slot(actions: &mut Parser) {
   let command = actions.command(
      "slot",
      "a slot's role, requirement, items, quantity and afterwards",
   );
   let kinds = command.group(false);
   command.argument("name");
   command.argument("slot").whole();
   command.argument("--role");
   command.argument("--requires");
   command.argument("--no-requires").flag();
   command.argument("--item").within(kinds).help(format!(
      "the items it takes, comma separated ({ANY_MATCHER}: any item)"
   ));
   command
      .argument("--record")
      .flag()
      .within(kinds)
      .help("it takes a creature");
   command
      .argument("--quantity")
      .help("how many of the item (a number or an expression)");
   let choices = slot_afterwards_choices(false).iter().copied();
   command
      .argument("--afterwards")
      .choices(choices.chain([METHOD_WORD]))
      .help("what happens to its input");
   command.run(set_slot);
}

fn register_results(actions: &mut Parser) {
   let command = actions.command("table", "a method's tables");
   command.argument("name");
   let words = TABLE_ACTIONS.map(|(word, _)| word);
   command
      .argument("action")
      .choices(words.into_iter().chain(["cell"]));
   command.argument("table");
   command.argument("args").any();
   command.run(change_table);

   let command = actions.command("rule", "a method's result rules");
   command.argument("name");
   command
      .argument("action")
      .choices(["add", "remove", "move", "when", "chance", WEIGHT_KEY, "pick"]);
   command.argument("args").any();
   command.argument("--when");
   command
      .argument("--chance")
      .help("how many times the rule counts (an expression)");
   command.argument("--out-of").whole().help("in how many (100)");
   command
      .argument("--weight")
      .help("how much the rule counts among the results offered (a number or an expression)");
   command.argument("--where");
   command.argument("--order");
   command.argument("--choose").choices(PICK_CHOICES);
   command.argument("--else").dest("otherwise").choices(PICK_ELSE);
   command.run(change_rule);
}

fn register_inheritance(actions: &mut Parser) {
   let command = actions.command("moves", "the move chooser");
   command.argument("name");
   command.argument("--limit").whole();
   command.argument("--chooser").choices(CHOOSERS);
   command.argument("--fill").choices(ON_OFF);
   command.argument("--push").choices(ON_OFF);
   command.run(|given| {
      let settings = MoveSettings {
         limit: given.maybe_whole("limit"),
         chooser: given.maybe("chooser"),
         fill: given.maybe("fill").map(is_on),
         push: given.maybe("push").map(is_on),
      };
      change(given, "Combination moves", |project, name| {
         project.set_combine_moves(name, &settings)
      })
   });

   let command = actions.command("source", "a move source");
   command.argument("name");
   command.argument("kind").choices(MOVE_SOURCES);
   command
      .argument("state")
      .choices(ON_OFF.into_iter().chain(["remove"]));
   command.argument("--limit").whole().default(0);
   command.argument("--all").flag();
   command
      .argument("--from")
      .dest("role")
      .help("the one slot role the source reads");
   command.run(|given| {
      let kind = given.text("kind");
      let settings = SourceSettings {
         is_on: is_on(given.text("state")),
         limit: given.whole("limit"),
         takes_all: given.flag("all"),
         role: given.maybe("role"),
      };
      change(given, "Combination move source", |project, name| {
         match given.text("state") {
            "remove" => project.remove_combine_source(name, kind),
            _ => project.set_combine_source(name, kind, &settings),
         }
      })
   });

   let command = actions.command("lists", "the lists a result inherits besides its moves");
   command.argument("name");
   command
      .argument("action")
      .choices(["add", "remove", "move", "set"]);
   command.argument("role").help("the list's record role");
   command
      .argument("direction")
      .optional()
      .choices(MOVES.map(|(word, _)| word));
   command.argument("--entries").choices(LIST_ENTRIES);
   command
      .argument("--amounts")
      .help("the role with an amount beside each value");
   command
      .argument("--from")
      .dest("source")
      .help("the one slot role it reads");
   command
      .argument("--limit")
      .whole()
      .help("how many entries carry over (0: as many as fit)");
   command.argument("--chooser").choices(CHOOSERS);
   command
      .argument("--fill")
      .choices(ON_OFF)
      .help("the result's own entries stay in the room left");
   command
      .argument("--amount")
      .help("how much of an entry carries over (an expression)");
   let words: Vec<&str> = LIST_NAMES.into_iter().filter(|word| *word != OWN_NAMES).collect();
   command.argument("--names").help(format!(
      "what menus call the entries: {}, or names",
      words.join(", ")
   ));
   command.run(change_list);
}

/// Changes the method a command names as one step, and saves the battle when it compiles.
fn change(
   given: &Arguments,
   label: &str,
   change: impl FnOnce(&BattleProject, &str) -> Outcome<()>,
) -> Outcome<u8> {
   let project = open(given)?;
   edit_and_save(&project, label, || change(&project, given.text("name")))
}

fn is_on(word: &str) -> bool {
   word == ON_OFF[0]
}

fn switch(word: &str, what: &str) -> Outcome<bool> {
   if !ON_OFF.contains(&word) {
      refuse!("{what}: on or off");
   }

   Ok(is_on(word))
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (old, new) = (given.text("old"), given.text("new"));
   let places = project.step("Rename combination method", || {
      project.rename_combine_method(old, new)
   })?;

   for place in places {
      if place.starts_with("structure: ") {
         println!("{place}");
      } else {
         println!("logic: {place}");
      }
   }

   let status = save_if_valid(&project)?;

   if status == 0 {
      let places = project.follow_combine_method_in_scripts(old, new)?;
      places.iter().for_each(|place| println!("{place}"));
   }

   Ok(status)
}

fn set_slot(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, slot) = (given.text("name"), given.whole("slot"));
   let places = project.step("Combination slot", || {
      if given.flag("record") {
         project.set_combine_slot_item(name, slot, None)?;
      } else if let Some(items) = given.maybe("item") {
         project.set_combine_slot_item(name, slot, parse_items(items))?;
      }

      if let Some(quantity) = given.maybe("quantity") {
         project.set_combine_slot_quantity(name, slot, quantity)?;
      }

      if let Some(word) = given.maybe("afterwards") {
         let afterwards = Some(word).filter(|word| *word != METHOD_WORD);
         project.set_combine_slot_afterwards(name, slot, afterwards)?;
      }

      let requires = if given.flag("no_requires") {
         Some("")
      } else {
         given.maybe("requires")
      };
      project.set_combine_slot(name, slot, given.maybe("role"), requires)
   })?;
   places.iter().for_each(|place| println!("followed: {place}"));
   save_if_valid(&project)
}

/// A value of a table's key or a group: a number or a name.
fn cell_value(text: &str) -> Json {
   match json_value(text) {
      number @ (Json::Integer(_) | Json::BigInteger(_)) => number,
      _ => text.into(),
   }
}

fn change_table(given: &Arguments) -> Outcome<u8> {
   let (action, table, rest) = (given.text("action"), given.text("table"), given.list("args"));
   let project = open(given)?;
   let name = given.text("name");

   if let Some((_, count)) = TABLE_ACTIONS.iter().find(|(own, _)| *own == action)
      && rest.len() != *count
   {
      refuse!("table {action} takes {count} argument(s) after the table");
   }

   edit_and_save(
      &project,
      &format!("Combination table {action}"),
      || match action {
         "add" => project.add_combine_table(name, table, &rest[0]),
         "remove" => project.remove_combine_table(name, table),
         "rename" => project.rename_combine_table(name, table, &rest[0]),
         "key" => project.set_combine_table_key(name, table, &rest[0]),
         "symmetric" => project.set_combine_table_symmetric(name, table, switch(&rest[0], action)?),
         _ => {
            if !CELL_ARGUMENTS.contains(&rest.len()) {
               refuse!("table cell T A B [VALUE]");
            }

            let pair = (&cell_value(&rest[0]), &cell_value(&rest[1]));
            project.set_combine_cell(name, table, pair, rest.get(2).map(|group| cell_value(group)))
         }
      },
   )
}

/// The pick the options give.
fn pick_of(given: &Arguments) -> Option<Json> {
   let mut pick = Json::object([]);

   for (key, option) in [
      ("where", "where"),
      ("order", "order"),
      ("choose", "choose"),
      ("else", "otherwise"),
   ] {
      if let Some(value) = given.maybe(option) {
         pick.set(key, value);
      }
   }

   pick.is_true().then_some(pick)
}

/// The result rule `rule add` describes.
fn new_rule(given: &Arguments, rest: &[String]) -> Outcome<Json> {
   let known = rest.first().filter(|kind| RULE_KINDS.contains(&kind.as_str()));
   let Some(kind) = known else {
      refuse!("rule add KIND ... (KIND one of {})", RULE_KINDS.join(", "));
   };
   let mut rule = match (kind.as_str(), &rest[1..]) {
      ("recipe", [inputs, result]) => Json::object([
         ("recipe", Json::array(parse_matchers(inputs))),
         ("result", result.as_str().into()),
      ]),
      ("recipe", _) => refuse!("rule add recipe A,B,... RESULT"),
      (kind, [value]) => Json::object([(kind, value.as_str().into())]),
      ("table", _) => refuse!("rule add table T"),
      _ => refuse!("rule add expression EXPR"),
   };

   if let Some(pick) = pick_of(given).filter(|_| kind == "table") {
      rule.set("pick", pick);
   }

   if let Some(when) = given.maybe("when").filter(|when| !when.is_empty()) {
      rule.set("when", when);
   }

   if let Some(chance) = given.maybe("chance").filter(|chance| !chance.is_empty()) {
      let mut value = Json::object([("value", chance.into())]);

      if let Some(out_of) = given.maybe_whole("out_of") {
         value.set("out_of", out_of);
      }

      rule.set("chance", value);
   }

   if let Some(weight) = given.maybe(WEIGHT_KEY).and_then(parse_weight) {
      rule.set(WEIGHT_KEY, weight);
   }

   Ok(rule)
}

fn change_rule(given: &Arguments) -> Outcome<u8> {
   let (action, rest) = (given.text("action"), given.list("args"));
   let number = |text: &String| as_whole(&text.as_str().into());
   let pair = |usage: &str| match rest.as_slice() {
      [rule, value] => Ok((number(rule)?, value.as_str())),
      _ => refuse!("{usage}"),
   };
   let label = format!("Combination rule {action}");
   change(given, &label, |project, name| match action {
      "add" => project.add_combine_rule(name, new_rule(given, &rest)?, None),
      "remove" => project.remove_combine_rule(name, rest.first().map_or(Ok(-1), number)?),
      "move" => {
         let way = rest
            .get(1)
            .and_then(|own| MOVES.iter().find(|(word, _)| word == own));
         let Some((_, distance)) = way.filter(|_| rest.len() == 2) else {
            refuse!("rule move K up|down");
         };
         project.move_combine_rule(name, number(&rest[0])?, *distance)
      }
      "when" => {
         let (rule, when) = pair("rule when K EXPR (\"\" none)")?;
         project.set_combine_rule(name, rule, "when", Some(when.into()))
      }
      "chance" => {
         let (rule, chance) = pair("rule chance K EXPR [--out-of N] (\"\" always)")?;
         project.set_combine_chance(name, rule, chance, given.maybe_whole("out_of"))
      }
      WEIGHT_KEY => {
         let (rule, weight) = pair("rule weight K EXPR (\"\" 1)")?;
         project.set_combine_weight(name, rule, weight)
      }
      _ => match rest.as_slice() {
         [rule] => project.set_combine_rule(name, number(rule)?, "pick", pick_of(given)),
         _ => refuse!("rule pick K [--where E] [--order F] [--choose C] [--else E]"),
      },
   })
}

fn change_list(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, action, role) = (given.text("name"), given.text("action"), given.text("role"));
   let mut parts: Vec<(&str, Option<Json>)> = Vec::new();

   for (part, option) in [("entries", "entries"), ("amounts", "amounts"), ("from", "source")] {
      parts.extend(given.maybe(option).map(|value| (part, Some(value.into()))));
   }

   parts.extend(
      given
         .maybe_whole("limit")
         .map(|limit| ("limit", Some(limit.into()))),
   );
   parts.extend(
      given
         .maybe("chooser")
         .map(|chooser| ("chooser", Some(chooser.into()))),
   );
   parts.extend(given.maybe("fill").map(|word| ("fill", Some(is_on(word).into()))));
   parts.extend(
      given
         .maybe("amount")
         .map(|amount| ("amount", Some(amount.into()))),
   );
   parts.extend(given.maybe("names").map(|names| ("names", parse_names(names))));

   if (action == "move") != given.maybe("direction").is_some() {
      refuse!("lists move ROLE up|down");
   }

   if !parts.is_empty() && !["add", "set"].contains(&action) {
      refuse!("lists {action} takes no options");
   }

   edit_and_save(&project, &format!("Combination list {action}"), || match action {
      "add" => {
         project.add_combine_list(name, role, None)?;
         project.set_combine_list(name, role, parts)
      }
      "remove" => project.remove_combine_list(name, role),
      "move" => project.move_combine_list(name, role, distance(given)),
      _ => project.set_combine_list(name, role, parts),
   })
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let mut inputs = Vec::new();

   for text in given.list("records") {
      if let Some(item) = text.strip_prefix(ITEM_PREFIX) {
         let (name, held) = item.split_once(':').unwrap_or((item, ""));
         let held = Some(held).filter(|held| !held.is_empty());
         inputs.push(CombineInput::Item {
            name: name.to_string(),
            held: held.map(|held| as_whole(&held.into())).transpose()?,
         });
         continue;
      }

      let (species, level) = text.split_once(':').unwrap_or((&text, ""));
      let level = if level.is_empty() {
         1
      } else {
         as_whole(&level.into())?
      };
      inputs.push(CombineInput::Record(Json::object([
         ("species", species.into()),
         ("level", level.into()),
      ])));
   }

   if let Some(name) = given.maybe("save") {
      let boxed = TestSave::open(&project, name)?.boxed_entries();
      let slots = given.maybe("slots").unwrap_or_default();

      for slot in slots.split(',').filter(|slot| !slot.trim().is_empty()) {
         let number = as_whole(&slot.into())?;
         let own = boxed.iter().rfind(|own| own.integer("slot") == Some(number));
         let Some(own) = own else {
            refuse!("storage slot {slot} of {name} is empty");
         };
         inputs.push(CombineInput::Record(own.clone()));
      }
   }

   let state = parse_state(&given.list("context").join(","))?;
   let preview = project.preview_combination(given.text("name"), &inputs, &state)?;
   println!("{}", preview.text(&inputs));
   Ok(0)
}

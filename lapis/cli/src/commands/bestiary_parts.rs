//! `bestiary PROJECT area | habitat | habitat-tiers | reveal | research | held | function`: the areas and what the
//! engine computes.

use studio_core::bestiary::{
   Bestiary, Counters, DEX_STATES, HABITAT_KIND, ItemKind, NONE_TEXT, NewTask, OverrideChange, RESEARCH_KIND,
   REVEAL_KIND, TaskChange, format_numbers, format_when, parse_numbers, parse_points, parse_share,
   parse_when, split_names,
};
use studio_core::json::{Json, plain, repr_text};
use studio_core::python_text::{stripped, whole_number};
use studio_core::{Outcome, refuse};

use super::bestiary::{
   PROBLEMS, area_text, change, direction, distance, function_kinds_help, held, name_of, numbers_or_none,
   open, or, place, print_habitat,
};
use crate::parser::{Arguments, Parser};

/// The base that a number's prefix names.
const BY_PREFIX: u32 = 0;

/// The word that hides a habitat.
const ON: &str = "on";

/// Adds the commands to the bestiary's group.
pub fn register(group: &mut Parser) {
   register_areas(group);
   let command = group.command(
      "habitat",
      "an entry's habitat (computed, override, result); change the override",
   );
   command.argument("entry");
   command
      .argument("--add")
      .repeats()
      .metavar("AREA")
      .help("add an area (gifts, events, roaming)");
   command
      .argument("--remove")
      .repeats()
      .metavar("AREA")
      .help("take an area out");
   command
      .argument("--clear")
      .repeats()
      .metavar("AREA")
      .help("the override no longer names it");
   command
      .argument("--hidden")
      .choices([ON, "off"])
      .help("the game shows the habitat as unknown");
   command.run(habitat);
   register_tiers(group);
   register_reveal(group);
   register_research(group);
   let command = group.command(
      "held",
      "an entry's unowned held items (the held_items function: its species' unowned_items, edited in the battle data)",
   );
   command
      .argument("entry")
      .optional()
      .help("the entry (default: every entry)");
   command.run(held);
   register_functions(group);
}

fn register_areas(group: &mut Parser) {
   let actions = group.command("area", "the areas (groups of the world's maps)");
   actions.commands_named("ACTION");
   actions
      .command("list", "the areas, their maps and the maps in none")
      .run(list_areas);
   let command = actions.command("add", "add an area");
   command.argument("name");
   command.argument("--maps").default("").help("map names (a,b)");
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.add_area(given.text("name"), &split_names(given.text("maps")))
      })
   });
   let command = actions.command("remove", "remove an area (overrides drop it)");
   command.argument("name");
   command.run(|given| change(given, |bestiary| bestiary.remove_area(given.text("name"))));
   let command = actions.command("rename", "rename an area (values and overrides follow)");
   command.argument("old");
   command.argument("new");
   command.run(|given| {
      change(given, |bestiary| {
         let count = bestiary.rename_area(given.text("old"), given.text("new"))?;
         println!("{count} place(s) followed");
         Ok(())
      })
   });
   let command = actions.command("move", "move an area up or down");
   command.argument("name");
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         bestiary
            .move_area(given.text("name"), distance(given))
            .map(|_| ())
      })
   });
   let command = actions.command("maps", "an area's maps: show, set (a,b or -), add or remove one");
   command.argument("name");
   command.argument("maps").optional();
   command.argument("--add").repeats().metavar("MAP");
   command.argument("--remove").repeats().metavar("MAP");
   command.run(area_maps);
}

fn register_tiers(group: &mut Parser) {
   let actions = group.command(
      "habitat-tiers",
      "the habitat's spawn-rarity tiers (most common first)",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the tiers and each entry's per area")
      .run(list_tiers);
   let command = actions.command("add", "add a tier (its min below the tier before's)");
   command.argument("name");
   command
      .argument("min")
      .help("the least share of a table: 20%, 1/5, 0.2 or 0");
   command
      .argument("--at")
      .whole()
      .help("position (1 the most common; default: the end)");
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.add_tier(given.text("name"), parse_share(given.text("min"))?, place(given))
      })
   });
   let command = actions.command("remove", "remove a tier");
   command.argument("name");
   command.run(|given| change(given, |bestiary| bestiary.remove_tier(given.text("name"))));
   let command = actions.command("set", "rename a tier or change its min");
   command.argument("name");
   command.argument("--name").dest("new_name").metavar("NEW");
   command.argument("--min").dest("minimum").metavar("MIN");
   command.run(|given| {
      let least = given.maybe("minimum").map(parse_share).transpose()?;
      change(given, |bestiary| {
         bestiary.set_tier(given.text("name"), given.maybe("new_name"), least)
      })
   });
   let command = actions.command("move", "move a tier up (more common) or down");
   command.argument("name");
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         let name = given.text("name");
         let at = bestiary.move_tier(name, distance(given))?;
         println!("{name} is tier {}", at + 1);
         Ok(())
      })
   });
   actions.command("clear", "take every tier away").run(|given| {
      change(given, |bestiary| {
         println!("{} tier(s) removed", bestiary.clear_tiers()?);
         Ok(())
      })
   });
}

/// The rule a command names, counted from 0.
fn rule_number(given: &Arguments) -> i64 {
   given.whole("number").saturating_sub(1)
}

fn register_reveal(group: &mut Parser) {
   let actions = group.command(
      "reveal",
      "the reveal rules: what an entry shows once seen, caught or counted",
   );
   actions.commands_named("ACTION");
   actions.command("list", "the rules").run(list_rules);
   let command = actions.command("add", "add a rule");
   command
      .argument("params")
      .help("what it shows: parameters and functions, a,b");
   command
      .argument("when")
      .help("seen, caught or COUNTER>=N; several joined with ',' (all must hold)");
   command
      .argument("--at")
      .whole()
      .help("position (1 first; default: the end)");
   command.run(|given| {
      let when = parse_when(given.text("when"))?;
      change(given, |bestiary| {
         let at = bestiary.add_rule(&split_names(given.text("params")), when, place(given))?;
         println!("rule {}", at + 1);
         Ok(())
      })
   });
   let numbered = |command: &mut Parser| {
      command.argument("number").whole().help("the rule (1 first)");
   };
   let command = actions.command("remove", "remove a rule");
   numbered(command);
   command.run(|given| change(given, |bestiary| bestiary.remove_rule(rule_number(given))));
   let command = actions.command("set", "change a rule");
   numbered(command);
   command.argument("--params").help("what it shows now, a,b");
   command.argument("--when").help("its condition now");
   command.run(|given| {
      let when = given.maybe("when").map(parse_when).transpose()?;
      let shown = given.maybe("params").map(split_names);
      change(given, |bestiary| {
         bestiary.set_rule(rule_number(given), shown.as_deref(), when)
      })
   });
   let command = actions.command("move", "move a rule up or down");
   numbered(command);
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         let at = bestiary.move_rule(rule_number(given), distance(given))?;
         println!("rule {}", at + 1);
         Ok(())
      })
   });
   let command = actions.command("preview", "what an entry in a dex state shows");
   command.argument("state").choices(DEX_STATES);
   command
      .argument("--counter")
      .repeats()
      .metavar("NAME=N")
      .help("a save number's value");
   command
      .argument("--entry")
      .help("the entry whose research tasks the counters give a level (default: tasks of every entry only)");
   command.run(preview_reveal);
}

fn register_research(group: &mut Parser) {
   let actions = group.command(
      "research",
      "the research tasks (counters events raise, steps giving points) and levels",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the tasks and the levels")
      .run(list_research);
   let command = actions.command("add", "add a task");
   command.argument("name");
   command
      .argument("event")
      .help("recruited, defeated, transformed, form_changed, move_used or seen");
   command
      .argument("counter")
      .help("a save number parameter of the entry");
   command
      .argument("steps")
      .help("the counter's values, rising: a,b");
   command
      .argument("points")
      .help("one number for every step, or one per step: a,b");
   command
      .argument("--move")
      .help("move_used: the move it counts (default: every move)");
   command
      .argument("--entries")
      .help("the entries it is one of, a,b (default: every entry)");
   command
      .argument("--at")
      .whole()
      .help("position (1 first; default: the end)");
   command.run(add_task);
   let command = actions.command("remove", "remove a task (its counter stays)");
   command.argument("name");
   command.run(|given| change(given, |bestiary| bestiary.remove_task(given.text("name"))));
   let command = actions.command("set", "change a task (--move - / --entries - take one away)");
   command.argument("name");
   command.argument("--name").dest("new_name").help("its new name");
   command.argument("--event");
   command.argument("--counter");
   command.argument("--steps").help("a,b");
   command.argument("--points").help("a or a,b");
   command.argument("--move");
   command.argument("--entries").help("a,b");
   command.run(set_task);
   let command = actions.command("move", "move a task up or down");
   command.argument("name");
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         let at = bestiary.move_task(given.text("name"), distance(given))?;
         println!("task {}", at + 1);
         Ok(())
      })
   });
   let command = actions.command(
      "levels",
      "the points each research level needs, rising: a,b,c (- none)",
   );
   command.argument("levels");
   command.run(|given| {
      let levels = match given.text("levels") {
         NONE_TEXT => Vec::new(),
         text => parse_numbers(text, "levels")?,
      };
      change(given, |bestiary| bestiary.set_levels(levels))
   });
   let command = actions.command(
      "preview",
      "an entry's tasks, points and level at some counter values",
   );
   command.argument("entry");
   command
      .argument("--counter")
      .repeats()
      .metavar("NAME=N")
      .help("a save number's value");
   command.run(preview_research);
}

fn register_functions(group: &mut Parser) {
   let actions = group.command(
      "function",
      "the functions the engine computes (habitat, reveal, held_items, research)",
   );
   actions.commands_named("ACTION");
   actions.command("list", "the functions").run(|given| {
      for function in open(given)?.items(ItemKind::Function) {
         println!("{}: {}", name_of(&function, "name"), name_of(&function, "kind"));
      }

      Ok(0)
   });
   let command = actions.command("add", "declare a function");
   command.argument("name");
   command
      .argument("--kind")
      .default(HABITAT_KIND)
      .help(function_kinds_help(HABITAT_KIND));
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.add_function(given.text("name"), given.text("kind"))
      })
   });
   let command = actions.command("remove", "remove a function with its overrides");
   command.argument("name");
   command.run(|given| {
      change(given, |bestiary| {
         let count = bestiary.remove_function(given.text("name"))?;
         println!("{count} override(s) removed");
         Ok(())
      })
   });
   let command = actions.command("rename", "rename a function (overrides follow)");
   command.argument("old");
   command.argument("new");
   command.run(|given| {
      change(given, |bestiary| {
         bestiary
            .rename_function(given.text("old"), given.text("new"))
            .map(|_| ())
      })
   });
}

fn names_of(item: &Json, key: &str) -> String {
   item.entries(key).iter().map(plain).collect::<Vec<_>>().join(", ")
}

/// A reveal rule as one line.
pub fn rule_text(rule: &Json) -> String {
   format!(
      "{} when {}",
      names_of(rule, "params"),
      format_when(rule.get("when"))
   )
}

/// A research task as one line.
pub fn task_text(task: &Json) -> String {
   let mut text = format!(
      "{}: {} raises {}; steps {}; points {}",
      name_of(task, "name"),
      name_of(task, "event"),
      name_of(task, "counter"),
      format_numbers(task.get("steps")),
      format_numbers(task.get("points"))
   );

   if let Some(counted) = task.get("move").filter(|counted| counted.is_true()) {
      text += &format!("; move {}", plain(counted));
   }

   if !task.entries("entries").is_empty() {
      text += &format!("; entries {}", names_of(task, "entries"));
   }

   text
}

/// The points each research level needs.
pub fn levels_text(bestiary: &Bestiary) -> String {
   numbers_or_none(bestiary.research_levels())
}

fn list_areas(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;

   for area in bestiary.items(ItemKind::Area) {
      println!("{}", area_text(&area));
   }

   let unplaced = bestiary.unplaced_maps();

   if !unplaced.is_empty() {
      println!("maps with encounter tables in no area: {}", unplaced.join(", "));
   }

   Ok(0)
}

fn area_maps(given: &Arguments) -> Outcome<u8> {
   change(given, |bestiary| {
      let name = given.text("name");
      let mut maps = bestiary.area_maps(name)?;
      let (added, removed) = (given.list("add"), given.list("remove"));

      if given.maybe("maps").is_none() && added.is_empty() && removed.is_empty() {
         println!("{name}: {}", or(&maps.join(", "), "(no maps)"));
         return Ok(());
      }

      if let Some(new) = given.maybe("maps") {
         maps = split_names(new);
      }

      maps.extend(added);
      maps.retain(|map| !removed.contains(map));
      bestiary.set_area_maps(name, &maps)
   })
}

fn habitat(given: &Arguments) -> Outcome<u8> {
   let (add, remove, clear) = (given.list("add"), given.list("remove"), given.list("clear"));
   let entry = given.text("entry");
   let hide = given.maybe("hidden").map(|word| word == ON);
   let bestiary = open(given)?;

   if add.is_empty() && remove.is_empty() && clear.is_empty() && hide.is_none() {
      bestiary.item(ItemKind::Entry, entry)?;
   } else {
      let change = OverrideChange {
         add: &add,
         remove: &remove,
         clear: &clear,
         hide,
      };
      bestiary.set_override(entry, change)?;
      bestiary.save()?;
   }

   print_habitat(&bestiary, entry, true)?;
   Ok(0)
}

fn list_tiers(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;
   let tiers = bestiary.tiers();

   for (number, tier) in (1..).zip(&tiers) {
      println!(
         "{number}. {}: from {}",
         name_of(tier, "name"),
         studio_core::bestiary::format_share(tier.get("min"))
      );
   }

   if tiers.is_empty() {
      println!("no tiers (bestiary PROJECT habitat-tiers add NAME MIN)");
      return Ok(0);
   }

   let names = bestiary.tier_names();

   for key in bestiary.entry_keys() {
      let areas = bestiary.area_tiers(&key)?;
      let shown = areas.iter().map(|(area, tier)| {
         let tier = tier.map_or("(added)", |tier| names[tier].as_str());
         format!("{area} {tier}")
      });

      if !areas.is_empty() {
         println!("{key}: {}", shown.collect::<Vec<_>>().join(", "));
      }
   }

   Ok(0)
}

fn list_rules(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;

   if bestiary.function(REVEAL_KIND).is_none() {
      println!("no reveal function (bestiary PROJECT function add reveal --kind reveal)");
      return Ok(0);
   }

   let rules = bestiary.reveal_rules();

   for (number, rule) in (1..).zip(&rules) {
      println!("{number}. {}", rule_text(rule));
   }

   if rules.is_empty() {
      println!("no rules: every parameter shows");
   }

   Ok(0)
}

/// The counters given as NAME=N; a later one of a name counts.
fn counters(given: &Arguments) -> Outcome<Counters> {
   let mut counters = Counters::new();

   for text in given.list("counter") {
      let (name, value) = text.split_once('=').unwrap_or((&text, ""));
      let value = whole_number(value, BY_PREFIX);
      let Some(value) = value else {
         refuse!("--counter {}: NAME=N with a whole number", repr_text(&text));
      };
      // A value beyond the range has reached every step, or none, as one at its end has.
      let value = value.clamp(i64::MIN.into(), i64::MAX.into()) as i64;
      let name = stripped(name).to_string();
      counters.retain(|(own, _)| *own != name);
      counters.push((name, value));
   }

   Ok(counters)
}

fn preview_reveal(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;
   let shown = bestiary.reveal_preview(given.text("state"), &counters(given)?, given.maybe("entry"))?;

   if let Some(problem) = bestiary.error() {
      println!("error: {problem}");
      return Ok(PROBLEMS);
   }

   let names = |is_shown: bool| {
      let names = shown.iter().filter(|(_, own)| *own == is_shown);
      let names: Vec<&str> = names.map(|(name, _)| name.as_str()).collect();
      or(&names.join(", "), NONE_TEXT).to_string()
   };
   println!("shown: {}", names(true));
   println!("hidden: {}", names(false));
   Ok(0)
}

fn list_research(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;

   if bestiary.function(RESEARCH_KIND).is_none() {
      println!("no research function (bestiary PROJECT function add research --kind research)");
      return Ok(0);
   }

   let tasks = bestiary.tasks();

   for (number, task) in (1..).zip(&tasks) {
      println!("{number}. {}", task_text(task));
   }

   if tasks.is_empty() {
      println!("no tasks");
   }

   println!("levels: {}", levels_text(&bestiary));
   Ok(0)
}

fn add_task(given: &Arguments) -> Outcome<u8> {
   let new = NewTask {
      name: given.text("name").to_string(),
      event: given.text("event").to_string(),
      counter: given.text("counter").to_string(),
      steps: parse_numbers(given.text("steps"), "steps")?,
      points: parse_points(given.text("points"))?,
      counted_move: given.maybe("move").map(str::to_string),
      entries: given.maybe("entries").map(split_names),
   };
   change(given, |bestiary| {
      let at = bestiary.add_task(new, place(given))?;
      println!("task {}", at + 1);
      Ok(())
   })
}

fn set_task(given: &Arguments) -> Outcome<u8> {
   let text = |name: &str| given.maybe(name).map(str::to_string);
   let steps = given.maybe("steps").map(|steps| parse_numbers(steps, "steps"));
   let counted_move = text("move").map(|counted| match counted.as_str() {
      NONE_TEXT => String::new(),
      _ => counted,
   });
   let new = TaskChange {
      name: text("new_name"),
      event: text("event"),
      counter: text("counter"),
      steps: steps.transpose()?,
      points: given.maybe("points").map(parse_points).transpose()?,
      counted_move,
      entries: given.maybe("entries").map(split_names),
   };
   change(given, |bestiary| bestiary.set_task(given.text("name"), new))
}

fn preview_research(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;
   let Some(view) = bestiary.research_preview(given.text("entry"), &counters(given)?)? else {
      let missing = || "the bestiary declares no research function".to_string();
      println!("no research ({})", bestiary.error().unwrap_or_else(missing));
      return Ok(PROBLEMS);
   };

   for task in &view.tasks {
      println!(
         "{}: {} {}, steps {}/{}, {} points",
         task.task, task.counter, task.value, task.reached, task.steps, task.points
      );
   }

   println!(
      "{}: {} points, level {} of {}",
      given.text("entry"),
      view.points,
      view.level,
      view.levels.len()
   );
   Ok(0)
}

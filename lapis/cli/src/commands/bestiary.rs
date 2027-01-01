//! `bestiary PROJECT ...`: a game's bestiary: its entries, dexes, parameters and values.

use std::path::Path;
use std::rc::Rc;

use studio_core::bestiary::{
   ALL_ENTRIES, Bestiary, DEFAULT_FILE, DEFAULT_HELD_ITEMS, EntryChange, HELD_ITEMS_KIND, HabitatRecord,
   Holder, ItemKind, KINDS, NONE_TEXT, NewBestiary, RESEARCH_KIND, REVEAL_KIND, Settings, format_numbers,
   format_share, parse_value, percent, split_names,
};
use studio_core::json::{self, Json, plain, repr_text};
use studio_core::plugins::registry::Registry;
use studio_core::python_text::whole_number;
use studio_core::worlds::diagnostics::Severity;
use studio_core::worlds::game_file::find_project;
use studio_core::{Outcome, refuse};

use super::bestiary_parts::{self, rule_text, task_text};
use crate::parser::{Arguments, Parser};

/// Exit status when something is wrong.
pub const PROBLEMS: u8 = 1;

/// The words of a move.
pub const MOVES: [&str; 2] = ["up", "down"];

/// The base that a number's prefix names.
const BY_PREFIX: u32 = 0;

const NUMBER_SETTINGS: [&str; 4] = ["bits", "min", "max", "length"];
const NAME_SETTINGS: [&str; 2] = ["choices", "flags"];
const WORD_SETTINGS: [&str; 2] = ["of", "storage"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "bestiary",
      "a game's bestiary: entries, dexes, parameters, areas, the habitat",
   );
   group
      .argument("project")
      .help("the game's reference/project.json (or its folder)");
   group.commands_named("ACTION");

   let command = group.command("new", "make a bestiary and name it in project.json");
   command
      .argument("--file")
      .default(DEFAULT_FILE)
      .help("relative to the game folder");
   command
      .argument("--no-fill")
      .flag()
      .help("one entry instead of one per species");
   command.run(make);
   group
      .command("show", "the outline and every entry's habitat")
      .run(show);
   group
      .command(
         "check",
         "the compiler's message and warnings, the plugins' findings",
      )
      .run(check);
   register_entries(group);
   register_dexes(group);
   register_parameters(group);
   let command = group.command("value", "an entry's value of a parameter");
   command.argument("entry");
   command.argument("param");
   command
      .argument("value")
      .optional()
      .help("typed for the parameter's kind");
   command
      .argument("--clear")
      .flag()
      .help("the entry leaves it out (its default)");
   command
      .argument("--json")
      .metavar("JSON")
      .help("the value as JSON");
   command.run(value);
   bestiary_parts::register(group);
   let command = group.command("import", "run an importer a plugin registered");
   command.argument("importer").optional().help("its id");
   command.argument("source").optional().help("the file it reads");
   command
      .argument("options")
      .any()
      .help("its own options (key=value)");
   command.argument("--list").flag().help("list the importers");
   command.run(import);
}

/// The place of an item given from 1.
pub fn place(given: &Arguments) -> Option<i64> {
   given.maybe_whole("at").map(|at| at.saturating_sub(1))
}

/// Adds the argument of a move's direction.
pub fn direction(command: &mut Parser) {
   command.argument("direction").choices(MOVES);
}

/// How far a direction moves an item.
pub fn distance(given: &Arguments) -> i64 {
   if given.text("direction") == MOVES[0] {
      -1
   } else {
      1
   }
}

fn register_entries(group: &mut Parser) {
   let actions = group.command("entry", "the entries (numbered 1 to N in their order)");
   actions.commands_named("ACTION");
   actions
      .command("list", "the entries with their values")
      .run(list_entries);
   let command = actions.command("add", "add an entry");
   command.argument("key");
   command.argument("--species");
   command
      .argument("--at")
      .whole()
      .help("position (1 first; default: the end)");
   command.run(|given| {
      change(given, |bestiary| {
         let at = bestiary.add_entry(given.text("key"), given.maybe("species"), place(given))?;
         println!("entry {}", at + 1);
         Ok(())
      })
   });
   let command = actions.command("remove", "remove an entry (its values and dex places go)");
   command.argument("key");
   command.run(|given| change(given, |bestiary| bestiary.remove_entry(given.text("key"))));
   let command = actions.command("move", "move an entry up or down");
   command.argument("key");
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         let at = bestiary.move_entry(given.text("key"), distance(given))?;
         println!("entry {}", at + 1);
         Ok(())
      })
   });
   let command = actions.command(
      "set",
      "rename an entry (dexes and values follow) or set its species (- none)",
   );
   command.argument("key");
   command.argument("--key").dest("new_key");
   command.argument("--species");
   command.run(set_entry);
   actions
      .command("fill", "an entry for every battle species no entry has")
      .run(|given| {
         change(given, |bestiary| {
            let added = bestiary.fill_entries()?;
            println!(
               "added: {}",
               or(&added.join(", "), "nothing (every species has one)")
            );
            Ok(())
         })
      });
}

fn register_dexes(group: &mut Parser) {
   let actions = group.command("dex", "the dexes (each its own numbering)");
   actions.commands_named("ACTION");
   actions
      .command("list", "the dexes and their entries")
      .run(list_dexes);
   let command = actions.command("add", "add a dex");
   command.argument("name");
   command
      .argument("--entries")
      .default(ALL_ENTRIES)
      .help("all, or entry keys in its order (a,b)");
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.add_dex(given.text("name"), dex_keys(given).as_deref())
      })
   });
   let command = actions.command("remove", "remove a dex");
   command.argument("name");
   command.run(|given| change(given, |bestiary| bestiary.remove_dex(given.text("name"))));
   let command = actions.command("rename", "rename a dex");
   command.argument("old");
   command.argument("new");
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.rename_dex(given.text("old"), given.text("new"))
      })
   });
   let command = actions.command("move", "move a dex up or down");
   command.argument("name");
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.move_dex(given.text("name"), distance(given)).map(|_| ())
      })
   });
   let command = actions.command("set", "the entries a dex numbers, in order (all, or a,b,c)");
   command.argument("name");
   command.argument("entries");
   command.run(|given| {
      change(given, |bestiary| {
         bestiary.set_dex(given.text("name"), dex_keys(given).as_deref())
      })
   });
}

/// Adds a parameter's settings.
fn settings_arguments(command: &mut Parser) {
   let mut option = |name: &str, metavar: &str| {
      command.argument(&format!("--{name}")).metavar(metavar);
   };

   for name in NUMBER_SETTINGS {
      option(name, "N");
   }

   for name in NAME_SETTINGS {
      option(name, "a,b");
   }

   command
      .argument("--of")
      .metavar("KIND")
      .help("a list's item kind");
   command.argument("--storage").metavar("rom|save");
   command
      .argument("--default")
      .metavar("VALUE")
      .help("typed for the kind");
}

fn register_parameters(group: &mut Parser) {
   let actions = group.command("param", "the parameters every entry has");
   actions.commands_named("ACTION");
   actions.command("list", "the declarations").run(|given| {
      let bestiary = open(given)?;
      let parameters = bestiary.items(ItemKind::Parameter);
      parameters
         .iter()
         .for_each(|own| println!("{}", parameter_text(own)));
      Ok(0)
   });
   let command = actions.command("add", "declare a parameter");
   command.argument("name");
   command.argument("kind").help(KINDS.join(", "));
   settings_arguments(command);
   command.run(|given| {
      let kind = given.text("kind");
      let settings = settings(given, kind, None, false)?;
      change(given, |bestiary| {
         bestiary.add_parameter(given.text("name"), kind, settings, None)
      })
   });
   let command = actions.command("remove", "remove a parameter with its values");
   command.argument("name");
   command.run(|given| {
      change(given, |bestiary| {
         let count = bestiary.remove_parameter(given.text("name"))?;
         println!("{count} value(s) removed");
         Ok(())
      })
   });
   let command = actions.command("rename", "rename a parameter (its values follow)");
   command.argument("old");
   command.argument("new");
   command.run(|given| {
      change(given, |bestiary| {
         let count = bestiary.rename_parameter(given.text("old"), given.text("new"))?;
         println!("{count} value(s) followed");
         Ok(())
      })
   });
   let command = actions.command("move", "move a parameter up or down");
   command.argument("name");
   direction(command);
   command.run(|given| {
      change(given, |bestiary| {
         bestiary
            .move_parameter(given.text("name"), distance(given))
            .map(|_| ())
      })
   });
   let command = actions.command("set", "change a parameter's kind or settings (- takes one away)");
   command.argument("name");
   command.argument("--kind");
   settings_arguments(command);
   command
      .argument("--clear-values")
      .flag()
      .help("drop every entry's value of it first");
   command.run(set_parameter);
}

/// The bestiary of the game a command names.
pub fn open(given: &Arguments) -> Outcome<Bestiary> {
   Bestiary::open(Path::new(given.text("project")))
}

/// Changes the bestiary and saves it.
pub fn change(given: &Arguments, action: impl FnOnce(&Bestiary) -> Outcome<()>) -> Outcome<u8> {
   let bestiary = open(given)?;
   action(&bestiary)?;
   bestiary.save()?;
   Ok(0)
}

/// A text, or another when it is empty.
pub fn or<'a>(text: &'a str, other: &'a str) -> &'a str {
   if text.is_empty() { other } else { text }
}

/// A name as it is shown.
pub fn name_of(item: &Json, key: &str) -> String {
   item.get(key).map_or("None".to_string(), plain)
}

fn dex_keys(given: &Arguments) -> Option<Vec<String>> {
   let text = given.text("entries");
   (text != ALL_ENTRIES).then(|| split_names(text))
}

/// A parameter as one line.
fn parameter_text(parameter: &Json) -> String {
   let settings = parameter
      .as_object()
      .into_iter()
      .flatten()
      .filter(|(key, _)| !["name", "kind"].contains(&key.as_str()))
      .map(|(key, value)| format!("{key} {}", json::format_ascii(value)))
      .collect::<Vec<_>>()
      .join(", ");
   let shown = format!("{}: {}", name_of(parameter, "name"), name_of(parameter, "kind"));

   if settings.is_empty() {
      shown
   } else {
      format!("{shown} ({settings})")
   }
}

/// The settings given; "-" takes one away where that is possible.
fn settings(given: &Arguments, kind: &str, of: Option<&str>, removable: bool) -> Outcome<Settings> {
   let mut settings: Settings = Vec::new();
   let names = NUMBER_SETTINGS.iter().chain(&NAME_SETTINGS).chain(&WORD_SETTINGS);

   for name in names.chain(&["default"]) {
      let Some(text) = given.maybe(name) else {
         continue;
      };
      let value = if removable && text == NONE_TEXT {
         None
      } else if NUMBER_SETTINGS.contains(name) {
         let Some(number) = whole_number(text, BY_PREFIX) else {
            refuse!("--{name}: a whole number, got {}", repr_text(text));
         };
         Some(i64::try_from(number).map_or_else(|_| Json::BigInteger(number.to_string()), Json::Integer))
      } else if NAME_SETTINGS.contains(name) {
         Some(Json::array(split_names(text)))
      } else if *name == "default" {
         let new = settings.iter().find(|(key, _)| key == "of");
         let of = match new {
            Some((_, of)) => of.clone().unwrap_or_default(),
            None => of.into(),
         };
         let parameter = Json::object([("kind", kind.into()), ("of", of)]);
         Some(parse_value(&parameter, text)?)
      } else {
         Some(text.into())
      };
      settings.push((name.to_string(), value));
   }

   Ok(settings)
}

fn make(given: &Arguments) -> Outcome<u8> {
   let new = NewBestiary {
      file: given.text("file").to_string(),
      fills: !given.flag("no_fill"),
   };
   let bestiary = Bestiary::create(Path::new(given.text("project")), None, Holder::default(), &new)?;
   bestiary.save()?;
   println!("{}: {} entries", bestiary.file_name(), bestiary.entry_count());
   Ok(0)
}

/// Prints the items an entry's species may hold.
pub fn print_held(bestiary: &Bestiary, key: &str) -> Outcome<()> {
   match bestiary.held_items(key)? {
      Some(items) => {
         let shown: Vec<String> = items
            .iter()
            .map(|own| format!("{} {}", own.item, own.chance))
            .collect();
         println!("{key} holds: {}", or(&shown.join(", "), "nothing"));
      }
      None => println!("{key}: no held items ({})", why_no_held_items(bestiary)),
   }

   Ok(())
}

fn why_no_held_items(bestiary: &Bestiary) -> String {
   let missing = || "the bestiary declares no held_items function".to_string();
   bestiary.error().unwrap_or_else(missing)
}

/// `bestiary PROJECT held`: what the entries' species may hold.
pub fn held(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;

   if bestiary.held_items_name().is_none() || bestiary.error().is_some() {
      println!(
         "no held items ({}; add one: bestiary PROJECT function add {DEFAULT_HELD_ITEMS} --kind {HELD_ITEMS_KIND})",
         why_no_held_items(&bestiary)
      );
      return Ok(PROBLEMS);
   }

   let keys = match given.maybe("entry") {
      Some(entry) => vec![entry.to_string()],
      None => bestiary.entry_keys(),
   };

   for key in &keys {
      print_held(&bestiary, key)?;
   }

   Ok(0)
}

fn habitat_text(records: &[HabitatRecord], with_shares: bool) -> String {
   let shown = records.iter().map(|record| {
      let methods = record.methods.iter().enumerate().map(|(i, method)| {
         let tier = record.tiers.get(i).map(|tier| format!(": {tier}"));
         let share = record.shares.get(i).filter(|_| with_shares);
         let share = share.map(|share| format!(" {}", percent(*share)));
         format!(
            "{method}{}{}",
            tier.unwrap_or_default(),
            share.unwrap_or_default()
         )
      });
      let how = methods.collect::<Vec<_>>().join(", ");
      let needs = if record.conditions.is_empty() {
         String::new()
      } else {
         format!("; requires {}", record.conditions.join(", "))
      };
      format!("{} ({}{needs})", record.area, or(&how, "added"))
   });
   or(&shown.collect::<Vec<_>>().join(", "), "none").to_string()
}

/// Prints an entry's habitat; in full also what is computed, the entry's own changes and the levels it lives in.
pub fn print_habitat(bestiary: &Bestiary, key: &str, in_full: bool) -> Outcome<()> {
   let Some(view) = bestiary.habitat(key)? else {
      let missing = || "the bestiary declares no habitat function".to_string();
      println!("{key}: no habitat ({})", bestiary.error().unwrap_or_else(missing));
      return Ok(());
   };
   let result = if view.is_hidden {
      "hidden".to_string()
   } else {
      habitat_text(&view.records, in_full)
   };

   if !in_full {
      println!("{key}: {result}");
      return Ok(());
   }

   println!("computed: {}", habitat_text(&view.computed, true));
   println!(
      "override: add {}; remove {}; hidden {}",
      or(&view.added.join(", "), NONE_TEXT),
      or(&view.removed.join(", "), NONE_TEXT),
      if view.is_hidden { "on" } else { "off" }
   );
   println!("habitat: {result}");
   let levels = bestiary.habitat_levels(key)?;

   if !levels.is_empty() {
      let homes = levels.iter().filter(|level| level.is_home);
      let homes: Vec<String> = homes
         .map(|level| format!("{} {}", level.kind.text(), level.name))
         .collect();
      println!("lives in: {}", or(&homes.join(", "), "none"));
   }

   Ok(())
}

/// An area as one line.
pub fn area_text(area: &Json) -> String {
   let maps: Vec<String> = area.entries("maps").iter().map(plain).collect();
   format!("{}: {}", name_of(area, "name"), or(&maps.join(", "), "(no maps)"))
}

fn show(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;
   let battle = bestiary
      .battle_path()?
      .and_then(|battle| Some(battle.file_name()?.to_string_lossy().into_owned()));
   println!(
      "bestiary: {} ({} entries; species from {})",
      bestiary.file_name(),
      bestiary.entry_count(),
      battle.as_deref().unwrap_or("(none)")
   );

   for dex in bestiary.items(ItemKind::Dex) {
      let listed = if Bestiary::is_of_all(&dex) {
         "all".to_string()
      } else {
         let count = match dex.get("entries") {
            Some(Json::Text(word)) => word.chars().count(),
            _ => dex.entries("entries").len(),
         };
         format!("{count} entries")
      };
      println!("dex {}: {listed}", name_of(&dex, "name"));
   }

   for parameter in bestiary.items(ItemKind::Parameter) {
      println!("param {}", parameter_text(&parameter));
   }

   for area in bestiary.items(ItemKind::Area) {
      println!("area {}", area_text(&area));
   }

   for function in bestiary.items(ItemKind::Function) {
      println!(
         "function {}: {}",
         name_of(&function, "name"),
         name_of(&function, "kind")
      );
   }

   let tiers = bestiary.tiers();

   if !tiers.is_empty() {
      let shown = tiers
         .iter()
         .map(|tier| format!("{} {}", name_of(tier, "name"), format_share(tier.get("min"))));
      println!("tiers: {}", shown.collect::<Vec<_>>().join(", "));
   }

   for (number, rule) in (1..).zip(bestiary.reveal_rules()) {
      println!("reveal {number}: {}", rule_text(&rule));
   }

   for task in bestiary.tasks() {
      println!("research task {}", task_text(&task));
   }

   if bestiary.function(RESEARCH_KIND).is_some() {
      println!("research levels: {}", bestiary_parts::levels_text(&bestiary));
   }

   if let Some(problem) = bestiary.error() {
      println!("error: {problem}");
      return Ok(PROBLEMS);
   }

   bestiary
      .warnings()
      .iter()
      .for_each(|warning| println!("{warning}"));

   if bestiary.habitat_name().is_some() {
      for key in bestiary.entry_keys() {
         print_habitat(&bestiary, &key, false)?;
      }
   }

   if bestiary.held_items_name().is_some() {
      for key in bestiary.entry_keys() {
         print_held(&bestiary, &key)?;
      }
   }

   Ok(0)
}

/// What the game's plugins add.
fn plugins_of(given: &Arguments) -> Outcome<Option<Rc<Registry>>> {
   let Some(project) = find_project(Path::new(given.text("project"))) else {
      return Ok(None);
   };
   let plugins = Registry::load(&project)?;
   plugins
      .errors
      .iter()
      .for_each(|(_, problem)| println!("capsule-studio: plugin not loaded: {problem}"));
   Ok(Some(Rc::new(plugins)))
}

fn import(given: &Arguments) -> Outcome<u8> {
   let plugins = plugins_of(given)?.unwrap_or_default();
   let Some(importer) = given.maybe("importer").filter(|_| !given.flag("list")) else {
      for own in &plugins.importers {
         let about = match own.description.as_str() {
            "" => String::new(),
            about => format!(" ({about})"),
         };
         println!("{}: {}{about}", own.id, own.title);
      }

      if plugins.importers.is_empty() {
         println!("no bestiary importer is registered (a plugin the project lists adds them)");
      }

      return Ok(0);
   };
   let Some(source) = given.maybe("source") else {
      refuse!("give the importer's FILE");
   };
   change(given, |bestiary| {
      let report = bestiary.import(&plugins, importer, Path::new(source), &given.list("options"))?;
      report.iter().for_each(|line| println!("{line}"));
      Ok(())
   })
}

fn check(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;
   let plugins = plugins_of(given)?;
   let mut found = bestiary.diagnostics();
   found.extend(plugins.iter().flat_map(|own| bestiary.plugin_findings(own)));

   for finding in &found {
      let source = match finding.source.as_str() {
         "" => String::new(),
         source => format!(" [{source}]"),
      };
      println!("{}: {}{source}", finding.severity.text(), finding.message);
   }

   if found.is_empty() {
      println!("ok: the bestiary compiles");
   }

   let is_wrong = found.iter().any(|finding| finding.severity == Severity::Error);
   Ok(if is_wrong { PROBLEMS } else { 0 })
}

fn list_entries(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;
   let parameters = bestiary.names(ItemKind::Parameter);

   for (number, entry) in (1..).zip(bestiary.items(ItemKind::Entry)) {
      let key = name_of(&entry, "key");
      let mut values = Vec::new();

      for parameter in &parameters {
         let value = bestiary.shown_value(&key, parameter)?;

         if !value.is_empty() {
            values.push(format!("{parameter} {value}"));
         }
      }

      let species = entry.given("species").map(plain).unwrap_or_default();
      let values = if values.is_empty() {
         String::new()
      } else {
         format!("  [{}]", values.join("; "))
      };
      println!("{number:>4} {key}: {}{values}", or(&species, "(no species)"));
   }

   Ok(0)
}

fn set_entry(given: &Arguments) -> Outcome<u8> {
   let (key, species) = (given.maybe("new_key"), given.maybe("species"));

   if key.is_none() && species.is_none() {
      refuse!("give --key or --species");
   }

   let clears_species = species == Some(NONE_TEXT);
   change(given, |bestiary| {
      bestiary.set_entry(
         given.text("key"),
         &EntryChange {
            key: key.map(str::to_string),
            species: species.filter(|_| !clears_species).map(str::to_string),
            clears_species,
         },
      )
   })
}

fn list_dexes(given: &Arguments) -> Outcome<u8> {
   let bestiary = open(given)?;

   for dex in bestiary.items(ItemKind::Dex) {
      let name = name_of(&dex, "name");
      let listed = if Bestiary::is_of_all(&dex) {
         "all".to_string()
      } else {
         bestiary.dex_entries(&name)?.join(", ")
      };
      println!("{name}: {listed}");
   }

   Ok(0)
}

fn set_parameter(given: &Arguments) -> Outcome<u8> {
   change(given, |bestiary| {
      let name = given.text("name");
      let parameter = bestiary.item(ItemKind::Parameter, name)?;
      let own = name_of(&parameter, "kind");
      let kind = given.maybe("kind");
      let settings = settings(
         given,
         kind.filter(|kind| !kind.is_empty()).unwrap_or(&own),
         parameter.text("of"),
         true,
      )?;
      let dropped = bestiary.set_parameter(name, kind, settings, given.flag("clear_values"))?;

      if dropped > 0 {
         println!("{dropped} value(s) removed");
      }

      Ok(())
   })
}

fn value(given: &Arguments) -> Outcome<u8> {
   change(given, |bestiary| {
      let (entry, parameter) = (given.text("entry"), given.text("param"));
      let value = if given.flag("clear") {
         None
      } else if let Some(text) = given.maybe("json") {
         match json::parse(text) {
            Ok(value) => Some(value),
            Err(problem) => refuse!("--json: {}", problem.message()),
         }
      } else if let Some(text) = given.maybe("value") {
         Some(parse_value(
            &bestiary.item(ItemKind::Parameter, parameter)?,
            text,
         )?)
      } else {
         let shown = bestiary.shown_value(entry, parameter)?;
         println!("{entry} {parameter}: {}", or(&shown, "(default)"));
         return Ok(());
      };
      bestiary.set_value(entry, parameter, value.as_ref())
   })
}

/// The kinds of functions besides the habitat, as the help names them.
pub fn function_kinds_help(habitat: &str) -> String {
   format!("the function kind: {habitat} (default), {REVEAL_KIND}, {HELD_ITEMS_KIND} or {RESEARCH_KIND}")
}

/// Numbers as they are typed, or "-" for none.
pub fn numbers_or_none(numbers: Vec<Json>) -> String {
   or(&format_numbers(Some(&Json::Array(numbers))), NONE_TEXT).to_string()
}

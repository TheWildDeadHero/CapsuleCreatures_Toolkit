//! `capsule-studio script ...`: scripts, flags and variables, the placeholders and terms of their texts, and the
//! shapes of the save.

use std::path::{Path, PathBuf};

use studio_core::compilers::script::Language;
use studio_core::compilers::script::language::{CONDITION_KINDS, TYPES, VM_OPTIONS};
use studio_core::json::{self, Json, plain, repr_text};
use studio_core::scripts::completion::{DeclaredNames, completions};
use studio_core::scripts::language_words::{
   DECLARATION_WORDS, STATEMENT_TEMPLATES, statement_kinds, statement_words, trigger_kinds,
};
use studio_core::scripts::project::{SETTING_KEYS, plain_path};
use studio_core::scripts::renames::Declaration;
use studio_core::scripts::route_words::STEPS;
use studio_core::scripts::{CheckResult, OutlineKind, ScriptProject, save_shapes};
use studio_core::{Outcome, refuse};

use crate::parser::{Arguments, Parser, whole_number};

/// The words of a switch.
const SWITCH: [(&str, bool); 2] = [("on", true), ("off", false)];

/// The directions of a move.
const MOVES: [(&str, isize); 2] = [("up", -1), ("down", 1)];

/// The lifetimes when the engine's table cannot be read.
const USUAL_LIFETIMES: [&str; 4] = ["permanent", "daily", "area", "map"];

/// Words of an option that sets a switch: its name and its value.
const SWITCH_WORDS: usize = 2;

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("script", "scripts, flags and variables (.cscript sources)");
   group.commands_named("ACTION");
   register_sources(group);
   register_settings(group);
   register_placeholders(group);
}

fn register_sources(group: &mut Parser) {
   let command = group.command("new", "create a scripts manifest with one source");
   command.argument("manifest").help("scripts.json to create");
   command
      .argument("--source")
      .default("main")
      .help("first source's name (default main)");
   command.run(new);

   let command = group.command("check", "compile with the engine's compiler and report");
   command.argument("manifest");
   command.argument("--warnings").flag().help("fail on warnings too");
   command.run(check);

   let command = group.command("list", "list declarations");
   command.argument("manifest");
   command
      .argument("--kind")
      .choices(OutlineKind::ALL.map(OutlineKind::word))
      .help("only this kind");
   command.run(list);

   let lifetimes = Language::current().map_or_else(
      |_| USUAL_LIFETIMES.map(str::to_string).to_vec(),
      |language| language.lifetimes().to_vec(),
   );
   let command = group.command("declare", "add a flag or variable to a source");
   command.argument("manifest");
   command.argument("kind").choices(["flag", "var"]);
   command.argument("name");
   command
      .argument("--source")
      .help("source to add it to (default: the first)");
   command
      .argument("--lifetime")
      .default(USUAL_LIFETIMES[0])
      .choices(lifetimes);
   command
      .argument("--type")
      .default("u8")
      .choices(TYPES.map(|(name, ..)| name))
      .help("variable type");
   command.argument("--range").help("variable range, e.g. 0..99");
   command.run(declare);

   let command = group.command(
      "rename",
      "rename a script, flag, variable, constant or native everywhere",
   );
   ["manifest", "old", "new"].iter().for_each(|name| {
      command.argument(name);
   });
   command.run(rename);

   let command = group.command(
      "add-source",
      "add a .cscript file to the manifest (created when new)",
   );
   command.argument("manifest");
   command.argument("source").help("path relative to the manifest");
   command.run(add_source);

   let command = group.command(
      "remove-source",
      "remove a source from the manifest (the file stays)",
   );
   command.argument("manifest");
   command.argument("source");
   command.run(remove_source);
}

fn register_settings(group: &mut Parser) {
   let command = group.command("settings", "show or change the manifest's settings");
   command.argument("manifest");
   command
      .argument("--game")
      .help("build variant for when game(...)");
   command.argument("--games").help("comma-separated variants");
   command
      .argument("--stack-depth")
      .whole()
      .help("VM call depth, 1-32");
   command
      .argument("--assets")
      .help("asset manifest checked for text: references ('' removes)");
   command
      .argument("--world")
      .help("world manifest checked for map names ('' removes)");
   command
      .argument("--object-base")
      .whole()
      .help("the first local ID of the game's object numbering");
   command
      .argument("--warn-unused")
      .choices(SWITCH.map(|(word, _)| word))
      .help("warn about unused flags and variables");
   command
      .argument("--glitch")
      .exactly(SWITCH_WORDS)
      .repeats()
      .metavar("ID on|off")
      .help("a glitch variant's switch (repeat for several)");
   command
      .argument("--vm")
      .exactly(SWITCH_WORDS)
      .repeats()
      .metavar("SWITCH VALUE")
      .help("a script VM switch (resume, random, vars; repeat for several)");
   command.run(settings);

   let command = group.command(
      "words",
      "the language's words (from the engine's compilers), or the completions at the end of --at TEXT",
   );
   command
      .argument("--at")
      .help("the source up to the cursor (\\n for a newline)");
   command
      .argument("--manifest")
      .help("a scripts manifest whose declarations complete too");
   command.run(words);
}

fn register_placeholders(group: &mut Parser) {
   let command = group.command("placeholders", "the field placeholders, terms and markup state");
   command.argument("manifest");
   command.run(|given| {
      let lines = open(given)?.placeholder_lines();
      lines.iter().for_each(|line| println!("{line}"));
      Ok(0)
   });

   let edits = group.command(
      "placeholder",
      "field placeholders: add | set | remove | rename | move | markup",
   );
   edits.argument("manifest");
   edits.commands_named("ACTION");

   for word in ["add", "set"] {
      let command = edits.command(
         word,
         format!("{word} a binding: KIND name (slot length) | var | term | record"),
      );
      ["name", "kind", "value"].iter().for_each(|name| {
         command.argument(name);
      });
      command
         .argument("--form")
         .help("a term binding's form (one / many)");
      command
         .argument("--slot")
         .whole()
         .help("a record binding's party slot");
      command.run(move |given| bind(given, word == "add"));
   }

   let command = edits.command("remove", "remove a placeholder no text uses");
   command.argument("name");
   command.run(|given| edit(given, |project| project.remove_placeholder(given.text("name"))));

   let command = edits.command("rename", "rename a placeholder; {old} in the texts follows");
   command.argument("old");
   command.argument("new");
   command.run(|given| {
      edit(given, |project| {
         let changed = project.rename_placeholder(given.text("old"), given.text("new"))?;
         println!("{changed} text(s) changed");
         Ok(())
      })
   });

   let command = edits.command("move", "move a placeholder (its index)");
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(|given| {
      let by = chosen(&MOVES, given.text("direction")).unwrap_or_default();
      edit(given, |project| {
         project.move_placeholder(given.text("name"), by).map(|_| ())
      })
   });

   let command = edits.command(
      "markup",
      "field texts as markup (on) or plain (off: no placeholders)",
   );
   command.argument("state").choices(SWITCH.map(|(word, _)| word));
   command.run(|given| {
      let is_on = chosen(&SWITCH, given.text("state")).unwrap_or_default();
      edit(given, |project| project.set_markup(is_on))
   });

   let command = group.command(
      "save-shapes",
      "the save sub-banks' shapes and the save history (--record adds them)",
   );
   command.argument("manifest");
   command
      .argument("--record")
      .flag()
      .help("add the build's shapes the history lacks");
   command
      .argument("--check")
      .flag()
      .help("exit 1 when the history lacks one of the build's shapes");
   command.run(shapes);

   let terms = group.command("term", "terms: set | remove");
   terms.argument("manifest");
   terms.commands_named("ACTION");
   let command = terms.command("set", "set a concept's word (and plural)");
   command.argument("concept");
   command.argument("word");
   command.argument("--plural");
   command.run(|given| {
      edit(given, |project| {
         project.set_term(given.text("concept"), given.text("word"), given.maybe("plural"))
      })
   });
   let command = terms.command("remove", "remove a term nothing uses");
   command.argument("concept");
   command.run(|given| edit(given, |project| project.remove_term(given.text("concept"))));
}

fn chosen<T: Copy>(words: &[(&str, T)], word: &str) -> Option<T> {
   words
      .iter()
      .find(|(known, _)| *known == word)
      .map(|(_, value)| *value)
}

fn manifest(given: &Arguments) -> PathBuf {
   plain_path(given.text("manifest")).into()
}

fn open(given: &Arguments) -> Outcome<ScriptProject> {
   ScriptProject::open(&manifest(given))
}

/// Prints the problems with their places.
fn report(project: &ScriptProject, result: &CheckResult) {
   for found in &result.compiled.diagnostics {
      let place = &found.place;
      let file = if place.file.is_empty() {
         project.path.clone()
      } else {
         project.folder().join(&*place.file)
      };
      let line = match place.line {
         0 => String::new(),
         line => format!(":{line}:{}", place.column),
      };
      println!("{}{line}: {}: {}", file.display(), found.severity, found.message);
   }
}

fn new(given: &Arguments) -> Outcome<u8> {
   let project = ScriptProject::create(&manifest(given), given.text("source"))?;
   println!(
      "created {} with {}",
      project.path.display(),
      project.sources().join("")
   );
   Ok(0)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let result = project.check()?;
   report(&project, &result);
   println!("{}: {}", project.path.display(), result.summary());
   let has_warnings = given.flag("warnings") && result.warnings().next().is_some();
   Ok(u8::from(!result.is_sound() || has_warnings))
}

fn list(given: &Arguments) -> Outcome<u8> {
   let result = open(given)?.check()?;
   let is_shown = |kind: &OutlineKind| given.maybe("kind").is_none_or(|word| word == kind.word());

   for kind in OutlineKind::ALL.into_iter().filter(is_shown) {
      for item in result.outline.items(kind) {
         let detail = if item.detail.is_empty() {
            String::new()
         } else {
            format!("  {}", item.detail)
         };
         println!(
            "{:7} {}{detail}  ({}:{})",
            kind.word(),
            item.name,
            item.file,
            item.line
         );
      }
   }

   Ok(0)
}

fn declare(given: &Arguments) -> Outcome<u8> {
   let mut project = open(given)?;
   let source = given.maybe("source").filter(|source| !source.is_empty());
   let Some(source) = source.map(str::to_string).or(project.sources().first().cloned()) else {
      refuse!("the manifest has no sources; add one with add-source");
   };
   let range = match given.maybe("range").filter(|range| !range.is_empty()) {
      None => None,
      Some(range) => match range
         .split_once("..")
         .map(|(a, b)| (whole_number(a), whole_number(b)))
      {
         Some((Some(lowest), Some(highest))) => Some((lowest, highest)),
         _ => refuse!("range must look like 0..99"),
      },
   };
   let declaration = Declaration {
      kind: if given.text("kind") == OutlineKind::Flag.word() {
         OutlineKind::Flag
      } else {
         OutlineKind::Variable
      },
      name: given.text("name"),
      lifetime: given.text("lifetime"),
      type_name: given.text("type"),
      range,
   };
   let line = project.declare(&source, &declaration)?;
   project.save()?;
   println!("{source}: {line}");
   Ok(0)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let mut project = open(given)?;
   let (old, new) = (given.text("old"), given.text("new"));
   let count = project.rename(old, new)?;
   project.save()?;
   println!("renamed {old} to {new} in {count} place(s)");
   Ok(0)
}

fn add_source(given: &Arguments) -> Outcome<u8> {
   let mut project = open(given)?;
   project.add_source(given.text("source"))?;
   project.save()?;
   println!("added {}", given.text("source"));
   Ok(0)
}

fn remove_source(given: &Arguments) -> Outcome<u8> {
   let mut project = open(given)?;
   project.remove_source(given.text("source"))?;
   project.save()?;
   println!("removed {} (the file is kept)", given.text("source"));
   Ok(0)
}

/// An option's text; nothing when it is empty.
fn filled(text: &str) -> Option<Json> {
   Some(text).filter(|text| !text.is_empty()).map(Json::from)
}

fn settings(given: &Arguments) -> Outcome<u8> {
   let mut project = open(given)?;

   if let Some(game) = given.maybe("game") {
      project.set_setting("game", filled(game))?;
   }

   if let Some(games) = given.maybe("games") {
      let names: Vec<&str> = games
         .split(',')
         .map(studio_core::python_text::stripped)
         .filter(|name| !name.is_empty())
         .collect();
      let names = Some(names).filter(|names| !names.is_empty());
      project.set_setting("games", names.map(Json::array))?;
   }

   if let Some(depth) = given.maybe_whole("stack_depth") {
      project.set_setting("stack_depth", Some(depth.into()))?;
   }

   for key in ["assets", "world"] {
      if let Some(path) = given.maybe(key) {
         project.set_setting(key, filled(path))?;
      }
   }

   if let Some(base) = given.maybe_whole("object_base") {
      project.set_setting(
         "object_base",
         Some(base).filter(|base| *base != 0).map(Json::from),
      )?;
   }

   if let Some(warns) = given.maybe("warn_unused") {
      let is_on = chosen(&SWITCH, warns) == Some(true);
      project.set_setting("warn_unused", (!is_on).then(|| false.into()))?;
   }

   for words in given.each("glitch") {
      let [glitch, state] = &words[..] else {
         continue;
      };
      let Some(is_on) = chosen(&SWITCH, state) else {
         refuse!("--glitch {glitch}: on or off, not {}", repr_text(state));
      };
      let mut glitches = project.setting("glitches").cloned().unwrap_or(Json::object([]));
      glitches.set(glitch, is_on);
      project.set_setting("glitches", Some(glitches))?;
   }

   for words in given.each("vm") {
      let [switch, value] = &words[..] else {
         continue;
      };
      let mut switches = project.setting("vm").cloned().unwrap_or(Json::object([]));

      if is_usual(switch, value) {
         switches.remove(switch);
      } else {
         switches.set(switch, value.as_str());
      }

      project.set_setting("vm", Some(switches))?;
   }

   if project.manifest_is_dirty {
      project.save()?;
   }

   for key in SETTING_KEYS {
      if let Some(value) = project.setting(key) {
         println!("{key}: {}", setting_text(value));
      }
   }

   Ok(0)
}

/// Whether a switch's value is what the engine does anyway.
fn is_usual(switch: &str, value: &str) -> bool {
   let known = VM_OPTIONS.iter().find(|(name, _)| *name == switch);
   known.is_some_and(|(_, values)| values[0].0 == value)
}

fn setting_text(value: &Json) -> String {
   match value {
      Json::Object(switches) => {
         let shown = switches.iter().map(|(name, state)| match state.as_text() {
            Some(word) => format!("{name} {word}"),
            None => format!(
               "{name} {}",
               if state.as_bool() == Some(false) {
                  "off"
               } else {
                  "on"
               }
            ),
         });
         shown.collect::<Vec<String>>().join(", ")
      }
      Json::Array(names) => names.iter().map(plain).collect::<Vec<String>>().join(", "),
      value => plain(value),
   }
}

fn joined<T: AsRef<str>>(words: impl IntoIterator<Item = T>) -> String {
   let words: Vec<String> = words.into_iter().map(|word| word.as_ref().to_string()).collect();
   words.join(" ")
}

fn words(given: &Arguments) -> Outcome<u8> {
   let language = Language::current()?;

   if let Some(text) = given.maybe("at") {
      let names = match given.maybe("manifest").filter(|path| !path.is_empty()) {
         Some(_) => DeclaredNames::of(&open(given)?.check()?),
         None => DeclaredNames::default(),
      };
      println!(
         "{}",
         joined(completions(&text.replace("\\n", "\n"), &names, &language))
      );
      return Ok(0);
   }

   println!("declarations: {}", joined(DECLARATION_WORDS));
   println!("statements: {}", joined(statement_words(&language)));

   for (word, kinds) in statement_kinds(&language) {
      println!("  {word}: {}", joined(kinds));
   }

   println!(
      "map triggers: {}  (with a condition: {})",
      joined(trigger_kinds(&language)),
      joined(CONDITION_KINDS)
   );
   let step = |(word, arguments): (&str, &[&str])| match arguments {
      [] => word.to_string(),
      arguments => format!("{word}[{}]", arguments.join("|")),
   };
   println!("route steps: {}", joined(STEPS.map(step)));

   for (word, template) in STATEMENT_TEMPLATES {
      println!("  template {word}: {template}");
   }

   Ok(0)
}

/// Makes a change to the placeholders or terms, written only when the scripts still compile.
fn edit(given: &Arguments, change: impl FnOnce(&mut ScriptProject) -> Outcome<()>) -> Outcome<u8> {
   let mut project = open(given)?;
   project.change(change)?;
   let result = project.check()?;

   if !result.is_sound() {
      report(&project, &result);
      println!("not saved: the scripts do not compile");
      return Ok(1);
   }

   project.save()?;
   Ok(0)
}

fn bind(given: &Arguments, is_new: bool) -> Outcome<u8> {
   let (name, kind, value) = (given.text("name"), given.text("kind"), given.text("value"));

   // The room of a name is a number.
   let number = (kind == "name").then(|| json::parse(value));
   let value = number.and_then(Result::ok).unwrap_or(value.into());
   let form = given.maybe("form").map(|form| ("form", Json::from(form)));
   let slot = given.maybe_whole("slot").map(|slot| ("slot", Json::from(slot)));
   let extra: Vec<(&str, Json)> = form.into_iter().chain(slot).collect();
   edit(given, |project| {
      if is_new {
         project.add_placeholder(name, kind, value, &extra)
      } else {
         project.set_placeholder(name, kind, value, &extra)
      }
   })
}

fn shapes(given: &Arguments) -> Outcome<u8> {
   let manifest: &Path = Path::new(given.text("manifest"));

   if given.flag("check") {
      let missing = save_shapes::unrecorded(manifest)?;
      missing.iter().for_each(|shape| println!("not recorded: {shape}"));

      if missing.is_empty() {
         println!("every shape is recorded");
      } else {
         println!("{} shapes to record (--record)", missing.len());
      }

      return Ok(u8::from(!missing.is_empty()));
   }

   if given.flag("record") {
      let history = save_shapes::history_path(manifest)?;
      println!(
         "{}: {} shapes added",
         history.display(),
         save_shapes::record(manifest)?
      );
      return Ok(0);
   }

   for line in save_shapes::lines(manifest)? {
      println!("{line}");
   }

   Ok(0)
}

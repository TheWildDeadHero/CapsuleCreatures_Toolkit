//! `battle FILE effect | hooks`: the effect logic of a battle, and what its handlers can answer.

use studio_core::Outcome;
use studio_core::battle::effect_catalog::{HookRow, hook_catalog};
use studio_core::battle::effect_checks::diagnostic_line;
use studio_core::battle::holders::takes_source;
use studio_core::compilers::battle::pipelines::OwnerList;
use studio_core::compilers::effects::{SCHEMA_TREE, Severity, to_json};
use studio_core::json::{Json, plain};

use super::battle::{open, save_if_valid};
use super::common::read_file;
use crate::parser::{Arguments, Parser};

/// The member word that handlers are listed without: a phase says what it is.
const PHASE: &str = "phase";

/// The labels of the changes.
const EDIT_LABEL: &str = "Edit logic";
const FORMAT_LABEL: &str = "Format logic";
const ADD_LABEL: &str = "Add logic";
const REMOVE_LABEL: &str = "Remove logic";
const RENAME_LABEL: &str = "Rename logic";

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   let actions = group.command(
      "effect",
      "the effect logic (.ceffect sources): list | show | set | check | format | ast | add | remove | rename",
   );
   actions.commands_named("ACTION");
   let command = actions.command("list", "every owner with logic");
   command
      .argument("--kind")
      .help("only this owner kind (move, passive, item, status, weather)");
   command.run(list);

   let command = actions.command("show", "an owner's block as written, and its handlers");
   command
      .argument("owner")
      .help("kind:name, or a name only one owner has");
   command.run(show);

   let command = actions.command(
      "set",
      "replace an owner's block (one block of the same kind and name)",
   );
   command.argument("owner");
   let given = command.group(true);
   command
      .argument("--file")
      .dest("block_file")
      .within(given)
      .help("a file holding the block");
   command.argument("--text").within(given).help("the block");
   command.run(set);

   actions
      .command(
         "check",
         "the logic's diagnostics (file:line:col), then whether the battle data compiles",
      )
      .run(check);

   let command = actions.command(
      "format",
      "print the canonical text of every source, or rewrite them (--write)",
   );
   command
      .argument("--write")
      .flag()
      .help("rewrite the sources whose text is not canonical");
   command.run(format_all);

   let command = actions.command("ast", "an owner's JSON AST");
   command.argument("owner");
   command.run(tree);

   let command = actions.command("add", "an empty logic block for an entry");
   command
      .argument("kind")
      .help("move, passive, item, status or weather");
   command.argument("name").help("the entry");
   command
      .argument("--file")
      .dest("source")
      .help("the source (as the battle manifest lists it; default: the one holding the kind)");
   command.run(add);

   let command = actions.command("remove", "remove an owner's logic block (the entry stays)");
   command.argument("owner");
   command.run(remove);

   let command = actions.command(
      "rename",
      "give an owner's logic to another entry of its kind (renaming the entry itself: battle FILE rename KIND OLD NEW)",
   );
   command.argument("owner");
   command.argument("new");
   command.run(rename);

   let command = group.command(
      "hooks",
      "the hooks and move phases a handler can use (bindings, value, verdicts, draws, yields) and the ruleset's points",
   );
   command
      .argument("--kind")
      .help("only what this owner kind can hold");
   command.run(hooks);
}

fn list(given: &Arguments) -> Outcome<u8> {
   for row in open(given)?.logic_owners(given.maybe("kind"))? {
      println!(
         "{}:{}  {}:{}  {} handler(s)",
         row.kind, row.name, row.file, row.line, row.handlers
      );
   }

   Ok(0)
}

fn show(given: &Arguments) -> Outcome<u8> {
   let (project, owner) = (open(given)?, given.text("owner"));
   println!("# {}", project.owner_file(owner)?);
   println!("{}", project.owner_source(owner)?);

   for handler in project.logic_handlers(owner)? {
      let member = if handler.member == PHASE {
         String::new()
      } else {
         format!("{} ", handler.member)
      };
      let per_foe = if handler.per_foe { " per_foe" } else { "" };
      let when = if handler.when.is_empty() {
         String::new()
      } else {
         format!(" when {}", handler.when)
      };
      println!(
         "# [{}] {member}{}{per_foe}{when}: {} statement(s)",
         handler.index, handler.name, handler.statements
      );
   }

   Ok(0)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let text = match given.maybe("block_file") {
      Some(file) => read_file(file)?,
      None => given.text("text").to_string(),
   };
   project.set_owner_source(given.text("owner"), &text, EDIT_LABEL)?;
   save_if_valid(&project)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let found = project.logic_diagnostics()?;
   found.iter().for_each(|own| println!("{}", diagnostic_line(own)));

   if found.iter().any(|own| own.severity == Severity::Error) {
      return Ok(1);
   }

   let errors = project.target_errors();
   errors.iter().for_each(|error| println!("battle data: {error}"));

   if errors.is_empty() {
      println!("logic checks: {} warning(s); battle data compiles", found.len());
   }

   Ok(u8::from(!errors.is_empty()))
}

fn format_all(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;

   if !given.flag("write") {
      let files: Vec<String> = project.effects().keys().cloned().collect();

      for file in &files {
         let text = project.canonical_source(file)?;

         if files.len() > 1 {
            println!("# file: {file}");
         }

         print!("{text}");
      }

      return Ok(0);
   }

   let changed = project.format_sources(true, FORMAT_LABEL)?;
   changed.iter().for_each(|(file, _)| println!("formatted {file}"));

   if changed.is_empty() {
      println!("every source is canonical");
      return Ok(0);
   }

   save_if_valid(&project)
}

fn tree(given: &Arguments) -> Outcome<u8> {
   let owner = open(given)?.owner_tree(given.text("owner"))?;
   let mut tree = Json::object([("schema", SCHEMA_TREE.into())]);
   let entries = owner.as_object().into_iter().flatten();
   entries.for_each(|(key, value)| tree.set(key, value.clone()));
   print!("{}", to_json(&tree));
   Ok(0)
}

fn add(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (kind, name) = (given.text("kind"), given.text("name"));
   let file = project.add_owner(kind, name, given.maybe("source"), ADD_LABEL)?;
   println!("added {kind}:{name} to {file}");
   save_if_valid(&project)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.remove_owner(given.text("owner"), REMOVE_LABEL)?;
   save_if_valid(&project)
}

fn rename(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.rename_owner(given.text("owner"), given.text("new"), RENAME_LABEL)?;
   save_if_valid(&project)
}

/// A hook as a line.
fn hook_line(hook: &HookRow) -> String {
   let mut notes = Vec::new();

   if hook.is_phase {
      notes.push("move phase".to_string());
   }

   if hook.per_foe {
      notes.push("per_foe".to_string());
   }

   if hook.yields {
      notes.push("may yield / ask".to_string());
   }

   if !hook.results.is_empty() {
      notes.push(format!("verdicts {}", hook.results.join(", ")));
   }

   if !hook.draws.is_empty() {
      notes.push(format!("draws: {}", hook.draws));
   }

   let value = hook
      .value
      .map_or("none".to_string(), |(low, high)| format!("[{low}, {high}]"));
   let notes: String = notes.iter().map(|note| format!("; {note}")).collect();
   format!(
      "{}: {}; value {value}; owners {}{notes}",
      hook.name,
      hook.binds,
      hook.owners.join(", ")
   )
}

fn hooks(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let kind = given.maybe("kind");

   for hook in hook_catalog(kind)? {
      println!("{}", hook_line(&hook));
   }

   let list = OwnerList::ALL.into_iter().find(|list| Some(list.kind()) == kind);

   if kind.is_some() && list.is_none() {
      return Ok(0);
   }

   for point in project.point_catalog() {
      let is_taken = |list: OwnerList| takes_source(&Json::Array(point.sources.clone()), list.source());

      if !list.is_none_or(is_taken) {
         continue;
      }

      let sources: Vec<String> = point.sources.iter().map(plain).collect();
      let value = match point.range.as_slice() {
         [low, high, ..] => format!("[{}, {}]", plain(low), plain(high)),
         _ => "none".to_string(),
      };
      println!(
         "point {}: id {}, holder {}, sources {}, value {value}; pure (no draws, no yields)",
         point.name,
         point.id,
         point.holder,
         sources.join(", ")
      );
   }

   Ok(0)
}

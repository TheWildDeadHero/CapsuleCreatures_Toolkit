//! `ext ...`: the data of a game's plugins: the attach points, the connectors and their fields, the records with
//! blocks, their checks, previews and files. A change is saved only when it adds no error to the checks.

use std::collections::BTreeSet;
use std::path::Path;

use studio_core::error::{system_message, system_reason};
use studio_core::json::{Json, Layout, python_line, repr_text};
use studio_core::plugins::data::{FileStore, PluginData, attach_points};
use studio_core::plugins::registry::{Format, Registry};
use studio_core::plugins::{self, python::Failure};
use studio_core::{Outcome, StudioError, refuse};

use super::battle::json_value;
use crate::parser::{Arguments, Parser};

/// Exit status when something is wrong.
const PROBLEMS: u8 = 1;

/// How a block is shown.
const SHOWN: Layout = Layout {
   indent: Some(2),
   ascii: true,
};

type Data = PluginData<FileStore>;

/// A command whose problems are printed among its output.
fn told(run: impl Fn(&Arguments) -> Outcome<u8> + 'static) -> impl Fn(&Arguments) -> Outcome<u8> + 'static {
   move |given| {
      Ok(run(given).unwrap_or_else(|problem| {
         println!("capsule-studio ext: error: {problem}");
         PROBLEMS
      }))
   }
}

fn record_arguments(command: &mut Parser) {
   command.argument("plugin").help("the plugin's id");
   place_arguments(command);
}

fn place_arguments(command: &mut Parser) {
   command.argument("point").help("the attach point (ext points)");
   command
      .argument("name")
      .help("the record (ext targets POINT; a cell is MAP@x,y)");
}

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command("ext", "Plugin data (extension studio.plugin_data)");
   group.commands_named("ACTION");

   group
      .command("points", "the attach points and where their blocks live")
      .run(told(|_| {
         attach_points().for_each(|(name, place)| println!("{name}: {place}"));
         Ok(0)
      }));
   group
      .command("plugins", "the game's connectors and each attach point's fields")
      .run(told(list_plugins));
   let command = group.command("list", "the records with blocks, and their blocks");
   command.argument("--plugin").help("only this plugin's blocks");
   command
      .argument("--at")
      .metavar("POINT")
      .help("only blocks at this attach point");
   command.run(told(list));
   let command = group.command("targets", "the records a block can go on at an attach point");
   command.argument("point").help("the attach point");
   command.run(told(|given| {
      for target in data(given)?.targets(given.text("point"))? {
         println!("{}: {}", target.name, target.path.display());
      }

      Ok(0)
   }));
   let command = group.command("show", "a record's block");
   record_arguments(command);
   command
      .argument("--complete")
      .flag()
      .help("with the defaults filled in");
   command.run(told(show));
   let command = group.command("set", "sets a record's block (saved when the checks allow)");
   record_arguments(command);
   command
      .argument("--json")
      .metavar("BLOCK")
      .help("the whole block, a JSON object");
   command
      .argument("--field")
      .repeats()
      .metavar("KEY=VALUE")
      .help("one field (a JSON value, or text); may be repeated");
   command.run(told(set));
   let command = group.command("remove", "removes a record's block");
   record_arguments(command);
   command.run(told(remove));
   group
      .command(
         "check",
         "the connectors' checks: schemas, references, validate hooks",
      )
      .run(told(check));
   let command = group.command("preview", "a plugin's preview of a record");
   command.argument("preview").help("the preview's id (ext formats)");
   place_arguments(command);
   command.run(told(preview));
   group
      .command("formats", "the loaded plugins' file formats and previews")
      .run(told(|_| {
         list_formats(&registry());
         Ok(0)
      }));
   let command = group.command("export", "writes a plugin's blocks in one of its file formats");
   command.argument("format").help("the format's id (ext formats)");
   command.argument("file").help("the file to write");
   command.run(export);
   let command = group.command(
      "import",
      "reads a file of one of a plugin's formats into its blocks",
   );
   command.argument("format").help("the format's id (ext formats)");
   command.argument("file").help("the file to read");
   command
      .argument("--dry-run")
      .flag()
      .help("check the changes, save nothing");
   command.run(told(import));
}

fn data(given: &Arguments) -> Outcome<Data> {
   let Some(project) = given.maybe("project").filter(|own| !own.is_empty()) else {
      refuse!("give the game with --project GAME/reference/project.json (before 'ext')");
   };
   Ok(PluginData::new(Path::new(project), FileStore::default()))
}

/// What the game's plugins add; nothing without a game.
fn registry() -> std::rc::Rc<Registry> {
   plugins::active().unwrap_or_default()
}

fn errors(data: &Data) -> Outcome<BTreeSet<String>> {
   Ok(data.check()?.errors().map(|own| own.text()).collect())
}

/// Saves a change unless it added an error.
fn save(data: &Data, before: &BTreeSet<String>) -> Outcome<u8> {
   let now = errors(data)?;
   let added: Vec<&String> = now.difference(before).collect();

   if !added.is_empty() {
      added.iter().for_each(|problem| println!("{problem}"));
      refuse!("not saved: the change adds the error(s) above");
   }

   for path in data.store().save()? {
      println!("saved {}", path.display());
   }

   Ok(0)
}

fn list_plugins(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let plugins = data.plugins()?;

   if plugins.is_empty() {
      println!("the game has no plugin with a connector (project.json \"plugins\")");
   }

   for plugin in plugins {
      let title = if plugin.title.is_empty() {
         &plugin.id
      } else {
         &plugin.title
      };
      println!("{}: {title}", plugin.id);

      for (point, block) in &plugin.points {
         let fields = block.fields().map(|(key, field)| {
            let needed = if field.default.is_none() { ", required" } else { "" };
            format!("{key} ({}{needed})", field.type_name())
         });
         println!("   {point}: {}", fields.collect::<Vec<_>>().join(", "));
      }
   }

   Ok(0)
}

fn list(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let plugins = match given.maybe("plugin").filter(|own| !own.is_empty()) {
      Some(plugin) => vec![plugin.to_string()],
      None => data.plugins()?.iter().map(|own| own.id.clone()).collect(),
   };
   let only = given.maybe("at").filter(|own| !own.is_empty());

   for plugin in plugins {
      for point in data.points(&plugin)? {
         if only.is_some_and(|only| only != point) {
            continue;
         }

         for name in data.records(&plugin, &point)? {
            let block = data.get(&plugin, &point, &name)?.unwrap_or(Json::Null);
            println!("{plugin} {point} {name}: {}", python_line(&block));
         }
      }
   }

   Ok(0)
}

/// The plugin, the attach point and the record a command names.
fn record(given: &Arguments) -> [&str; 3] {
   ["plugin", "point", "name"].map(|name| given.text(name))
}

fn show(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let [plugin, point, name] = record(given);
   let Some(block) = data.get(plugin, point, name)? else {
      println!("{point} {name} has no {plugin} block");
      return Ok(PROBLEMS);
   };
   let block = if given.flag("complete") {
      data.complete(plugin, point, &block)?
   } else {
      block
   };
   println!("{}", SHOWN.format(&block));
   Ok(0)
}

fn set(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let [plugin, point, name] = record(given);
   let fields = given.list("field");

   if given.maybe("json").is_none() && fields.is_empty() {
      refuse!("give --json BLOCK, --field KEY=VALUE, or both");
   }

   let before = errors(&data)?;
   let mut block = match given.maybe("json") {
      Some(text) => json_value(text),
      None => match data.get(plugin, point, name)? {
         Some(block) => block,
         None => data.new_block(plugin, point)?,
      },
   };

   if block.as_object().is_none() {
      refuse!("--json is a JSON object");
   }

   for item in &fields {
      match item.split_once('=') {
         Some((key, value)) if !key.is_empty() => block.set(key, json_value(value)),
         _ => refuse!("--field is KEY=VALUE, not {}", repr_text(item)),
      }
   }

   let problems = data.problems(plugin, point, &block)?;

   if !problems.is_empty() {
      refuse!("{}", problems.join("; "));
   }

   data.set(plugin, point, name, Some(block))?;
   save(&data, &before)
}

fn remove(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let [plugin, point, name] = record(given);

   if data.get(plugin, point, name)?.is_none() {
      refuse!("{point} {name} has no {plugin} block");
   }

   let before = errors(&data)?;
   data.set(plugin, point, name, None)?;
   save(&data, &before)
}

fn check(given: &Arguments) -> Outcome<u8> {
   let checked = data(given)?.check()?;
   checked.problems.iter().for_each(|own| println!("{}", own.text()));
   let errors = checked.errors().count();
   println!(
      "{} connector(s), {} block(s), {errors} error(s)",
      checked.connectors.len(),
      checked.blocks
   );
   Ok(if errors > 0 { PROBLEMS } else { 0 })
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let plugins = registry();
   let id = given.text("preview");
   let Some(preview) = plugins.preview(id) else {
      refuse!(
         "no preview {} (ext formats lists the previews too)",
         repr_text(id)
      );
   };
   let [point, name] = ["point", "name"].map(|name| given.text(name));
   let block = match data.get(&preview.plugin, point, name)? {
      Some(block) => block,
      None => data.new_block(&preview.plugin, point)?,
   };
   let block = data.complete(&preview.plugin, point, &block)?;
   let shown = data.preview(&plugins, preview, (point, name), &block);
   println!("{}", shown.map_err(Failure::problem)?);
   Ok(0)
}

fn list_formats(plugins: &Registry) {
   for own in &plugins.formats {
      let ways = [("export", own.exports), ("import", own.imports)];
      let ways: Vec<&str> = ways.iter().filter(|(_, can)| *can).map(|(way, _)| *way).collect();
      println!(
         "format {}: {} (*{}; {}; {})",
         own.id,
         own.title,
         own.suffix,
         ways.join("/"),
         own.plugin
      );
   }

   for own in &plugins.previews {
      let points = if own.points.is_empty() {
         "every point".to_string()
      } else {
         own.points.join(", ")
      };
      println!("preview {}: {} ({}: {points})", own.id, own.title, own.plugin);
   }

   if plugins.formats.is_empty() && plugins.previews.is_empty() {
      println!("no plugin registers a file format or a preview (load the game's with --project)");
   }
}

/// The format a command names.
fn format_of<'a>(plugins: &'a Registry, given: &Arguments) -> Outcome<&'a Format> {
   let id = given.text("format");
   plugins.format(id).ok_or_else(|| {
      StudioError::new(format!(
         "no file format {} (ext formats lists them)",
         repr_text(id)
      ))
   })
}

fn exported(given: &Arguments) -> Outcome<String> {
   let plugins = registry();
   let data = data(given)?;
   data.export(&plugins, format_of(&plugins, given)?)
}

fn export(given: &Arguments) -> Outcome<u8> {
   let text = match exported(given) {
      Ok(text) => text,
      Err(problem) => return told(move |_| Err(problem.clone()))(given),
   };
   let file = given.text("file");
   std::fs::write(file, text).map_err(|e| StudioError::new(system_message(&e, Path::new(file))))?;
   println!("wrote {file}");
   Ok(0)
}

fn import(given: &Arguments) -> Outcome<u8> {
   let data = data(given)?;
   let plugins = registry();
   let format = format_of(&plugins, given)?;
   let file = given.text("file");
   let text = std::fs::read_to_string(file)
      .map_err(|e| StudioError::new(format!("{file}: cannot read ({})", system_reason(&e))))?;
   let changes = data.import_changes(&plugins, format, &text)?;
   let before = errors(&data)?;
   let name = Path::new(file).file_name().unwrap_or_default().to_string_lossy();
   let changed = data.apply(&format.plugin, &changes, &format!("Import {name}"))?;
   println!("{changed} record(s) changed");

   if !given.flag("dry_run") {
      return save(&data, &before);
   }

   let now = errors(&data)?;
   let added: Vec<&String> = now.difference(&before).collect();

   if added.is_empty() {
      println!("the checks pass; nothing saved (--dry-run)");
      return Ok(0);
   }

   added.iter().for_each(|problem| println!("{problem}"));
   Ok(PROBLEMS)
}

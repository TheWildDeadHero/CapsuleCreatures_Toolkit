//! `capsule-studio regions ...`: the worlds, regions and subregions of a world, and the rules each level gives its
//! maps.

use studio_core::json::{self, Json, repr_text};
use studio_core::worlds::World;
use studio_core::worlds::regions::{self, LevelKind, LevelNode, RuleRow};
use studio_core::{Outcome, StudioError, refuse};

use super::world::{edit_file, open, save_checked};
use crate::parser::{Arguments, Parser};

/// Status of a command that went through.
const DONE: u8 = 0;

/// Indent of a level of the tree.
const INDENT: &str = "  ";

/// The words of an option that is on or off.
const SWITCH: [&str; 2] = ["on", "off"];

/// Adds the commands.
pub fn register(top: &mut Parser) {
   let group = top.command(
      "regions",
      "worlds, regions and subregions of a world and the rules they give their maps",
   );
   group.commands_named("ACTION");

   let command = group.command("show", "the tree with its maps");
   command.argument("world");
   command.run(show);

   let command = group.command(
      "explain",
      "the resolved rules of every map (or one) and where each value comes from",
   );
   command.argument("world");
   command.argument("map").optional();
   command.run(explain);

   let command = of_level(
      group,
      "rules",
      "one level's rules: its own and the ones it inherits",
   );
   command.run(rules);

   let command = of_level(
      group,
      "add",
      "add a world, a region (--in its world) or a subregion (--in its region)",
   );
   command
      .argument("--in")
      .dest("parent")
      .metavar("PARENT")
      .help("the world of a region, the region of a subregion");
   command.run(add);

   let command = of_level(group, "rename", "rename a level");
   command.argument("new");
   command.run(|given| {
      let (kind, name) = level_of(given)?;
      let new = given.text("new");
      edit(given, &format!("Rename {}", kind.text()), |world| {
         regions::rename_level(world, kind, name, new)
      })
   });

   let command = of_level(group, "remove", "remove a level that holds no map");
   command.run(|given| {
      let (kind, name) = level_of(given)?;
      edit(given, &format!("Remove {}", kind.text()), |world| {
         regions::remove_level(world, kind, name)
      })
   });

   let command = group.command("move", "put a map into a subregion");
   command.argument("world");
   command.argument("map");
   command.argument("subregion");
   command.run(|given| {
      edit(given, "Move map", |world| {
         regions::move_map(world, given.text("map"), given.text("subregion"), None)
      })
   });

   register_rules(group);
   register_advanced(group);
}

fn register_rules(group: &mut Parser) {
   let command = of_level(group, "set", "set a level's rule (VALUE is JSON)");
   command.argument("rule");
   command.argument("value");
   command.run(|given| set_rule(given, "Set rule", Some(value_of(given.text("value")))));

   let command = of_level(group, "clear", "clear a level's rule");
   command.argument("rule");
   command.run(|given| set_rule(given, "Clear rule", None));

   let command = of_level(group, "label", "set (or clear) the name a player sees of a level");
   command
      .argument("text")
      .optional()
      .help("the label (left out: the level has none)");
   command.run(|given| {
      let (kind, name) = level_of(given)?;
      edit(given, "Set label", |world| {
         regions::set_label(world, kind, name, given.maybe("text"))
      })
   });
}

fn register_advanced(group: &mut Parser) {
   let command = group.command(
      "advanced",
      "the world's advanced configuration: show it, or change a setting",
   );
   command.argument("world");
   command
      .argument("--duplicate-display-names")
      .dest("duplicates")
      .choices(SWITCH)
      .help("let two locations, or two levels of a kind, show the same name");
   command.run(advanced);

   let command = group.command(
      "map-set",
      "advanced: a map's own flight_menu, transition or fade_rules (VALUE is JSON)",
   );
   of_map_rule(command);
   command.argument("value");
   command.run(|given| set_map_rule(given, Some(value_of(given.text("value")))));

   let command = group.command(
      "map-clear",
      "advanced: clear a map's own flight_menu, transition or fade_rules",
   );
   of_map_rule(command);
   command.run(|given| set_map_rule(given, None));

   let command = group.command("from-groups", "build the tree from the world's map groups");
   command.argument("world");
   command
      .argument("--name")
      .help("the world's name (default: the manifest's id)");
   command.run(|given| {
      edit(given, "Worlds tree from map groups", |world| {
         regions::from_map_groups(world, given.maybe("name"))
      })?;
      println!("built the worlds tree of {}", given.text("world"));
      Ok(DONE)
   });
}

/// Adds a command about a level.
fn of_level<'a>(group: &'a mut Parser, name: &str, help: &str) -> &'a mut Parser {
   let command = group.command(name, help);
   command.argument("world");
   command
      .argument("kind")
      .choices(LevelKind::ALL.map(LevelKind::text));
   command.argument("name");
   command
}

fn of_map_rule(command: &mut Parser) {
   ["world", "map", "rule"].iter().for_each(|name| {
      command.argument(name);
   });
}

fn level_of(given: &Arguments) -> Outcome<(LevelKind, &str)> {
   let kind = LevelKind::named(given.text("kind"))
      .ok_or_else(|| StudioError::new(format!("no kind of level {}", repr_text(given.text("kind")))))?;
   Ok((kind, given.text("name")))
}

/// A value from the command line: JSON, or a word that is a name.
fn value_of(text: &str) -> Json {
   json::parse(text).unwrap_or_else(|_| text.into())
}

/// Changes the world as one step, and saves it when it compiles.
fn edit(given: &Arguments, label: &str, change: impl FnOnce(&mut Json) -> Outcome<()>) -> Outcome<u8> {
   edit_file(given, label, |_, file| file.edit(label, change))?;
   Ok(DONE)
}

fn known_map(world: &World, name: &str) -> Outcome<()> {
   if !world.map_names().iter().any(|known| known == name) {
      refuse!("the world has no map {}", repr_text(name));
   }

   Ok(())
}

// -- showing ---------------------------------------------------------------------------------------------------------

fn show(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let manifest = world.file().data();

   if !regions::has_tree(&manifest) {
      println!(
         "no worlds tree (`regions from-groups` builds one from the map groups, `regions add` starts one)"
      );
      return Ok(DONE);
   }

   show_nodes(&manifest, &regions::map_tree(&manifest, &world.map_names()), 0);
   Ok(DONE)
}

fn show_nodes(manifest: &Json, nodes: &[LevelNode], depth: usize) {
   let indent = INDENT.repeat(depth);

   for node in nodes {
      let Some(kind) = node.kind else {
         println!("{indent}{}", node.name);
         continue;
      };
      let label = regions::find(manifest, kind, &node.name)
         .and_then(regions::label_of)
         .filter(|label| !label.is_empty());
      let shown = label
         .map(|label| format!(" ({})", repr_text(label)))
         .unwrap_or_default();
      println!("{indent}{} {}{shown}", kind.text(), node.name);
      show_nodes(manifest, &node.children, depth + 1);
   }
}

/// Prints the rules something gives a value.
fn show_rules(rows: &[RuleRow]) {
   for row in rows {
      if let Some(value) = row.shown() {
         println!(
            "  {}.{} = {value}   ({})",
            row.rule.group, row.rule.key, row.source
         );
      }
   }
}

fn explain(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let wanted = given.maybe("map");
   wanted.map_or(Ok(()), |map| known_map(&world, map))?;
   let Some(maps) = world.explain_rules()? else {
      refuse!("the world has no worlds tree");
   };

   for (name, map) in &maps {
      if wanted.is_none_or(|wanted| wanted == name) {
         println!("{name}: {} / {} / {}", map.world, map.region, map.subregion);
         show_rules(&regions::map_rows(Some(map)));
      }
   }

   Ok(DONE)
}

fn rules(given: &Arguments) -> Outcome<u8> {
   let world = open(given)?;
   let (kind, name) = level_of(given)?;
   let rows = regions::level_rows(&world.file().data(), kind, name)?;
   println!("{} {name}:", kind.text());
   show_rules(&rows);
   Ok(DONE)
}

// -- changing --------------------------------------------------------------------------------------------------------

fn add(given: &Arguments) -> Outcome<u8> {
   let (kind, name) = level_of(given)?;
   let parent = given.maybe("parent");

   if let Some(above) = kind.above().filter(|_| parent.unwrap_or_default().is_empty()) {
      refuse!("a {} needs --in (its {})", kind.text(), above.text());
   }

   let world = open(given)?;
   world.file().edit(&format!("Add {}", kind.text()), |manifest| {
      regions::add_level(manifest, kind, name, parent)
   })?;

   // A new level holds no map yet, so the world may not compile until one moves in: it is saved without the check.
   world.save_all()?;
   println!("added {} {name}", kind.text());
   Ok(DONE)
}

fn set_rule(given: &Arguments, label: &str, value: Option<Json>) -> Outcome<u8> {
   let (kind, name) = level_of(given)?;
   edit(given, label, |world| {
      regions::set_rule(world, kind, name, given.text("rule"), value)
   })
}

fn advanced(given: &Arguments) -> Outcome<u8> {
   if let Some(word) = given.maybe("duplicates") {
      edit(given, "Advanced configuration", |world| {
         regions::set_duplicates_allowed(world, word == SWITCH[0]);
         Ok(())
      })?;
   }

   let is_on = regions::duplicates_allowed(&open(given)?.file().data());
   println!("duplicate_display_names: {}", SWITCH[usize::from(!is_on)]);
   Ok(DONE)
}

fn set_map_rule(given: &Arguments, value: Option<Json>) -> Outcome<u8> {
   let world = open(given)?;
   let map = given.text("map");
   known_map(&world, map)?;
   let label = if value.is_some() {
      "Set map rule"
   } else {
      "Clear map rule"
   };
   world
      .map(map)?
      .edit(label, |map| regions::set_map_rule(map, given.text("rule"), value))?;
   save_checked(&world)?;
   Ok(DONE)
}

//! `battle FILE stat | role | layout | transfer`: the stats, and the record of a creature.

use std::path::Path;

use studio_core::battle::BattleProject;
use studio_core::battle::blank::NEW_BASE_STAT;
use studio_core::battle::structure::record::ROLE_FIELDS;
use studio_core::battle::structure::record_preview::derived_lines;
use studio_core::battle::structure::{NewRole, RoleChange, stats};
use studio_core::json::{Json, repr_text};
use studio_core::python_text::{BY_PREFIX, whole_number};
use studio_core::{Outcome, refuse};

use super::battle::{MOVES, check_moved, distance, json_value, open, save_if_valid};
use super::battle_passive_slots::{ON, SWITCH};
use crate::parser::{Arguments, Parser};

/// The option that changes a role although scripts use it.
const FORCE: &str = "--force";

/// Adds the commands to the battle's group.
pub fn register(group: &mut Parser) {
   register_stats(group);
   register_roles(group);
   register_transfer(group);
   let command = group.command(
      "layout",
      "the record's bytes, hash and budget per target; --party-size / --move-slots set them (the layout becomes the \
       object form)",
   );
   command
      .argument("--party-size")
      .whole()
      .help("creatures a party holds");
   command
      .argument("--move-slots")
      .whole()
      .help("moves a creature knows");
   command.run(layout);
}

fn register_stats(group: &mut Parser) {
   let actions = group.command(
      "stat",
      "the stats: list | add | remove | move | rename | set | stages",
   );
   actions.commands_named("ACTION");
   actions
      .command(
         "list",
         "every stat with its flags, and the stat budget of each target",
      )
      .run(list_stats);

   let command = actions.command("add", "add a stat (every species gets a base value for it)");
   command.argument("name");
   command
      .argument("--label")
      .help("in-game text (default: the name)");
   command
      .argument("--formula")
      .help("ruleset stat formula (default: the first non-pool stat's)");
   command
      .argument("--at")
      .whole()
      .help("position (default: the end)");
   command
      .argument("--base")
      .whole()
      .default(NEW_BASE_STAT)
      .help("every species' base value");

   for (option, help) in [
      ("--pool", "make it the pool stat (hit points)"),
      ("--order", "make it the order stat (turn order, escape)"),
      (
         "--odds",
         "make it the odds stat (the effect_odds pipeline's user_stat / target_stat)",
      ),
      ("--no-stage", "the stat has no stage"),
      ("--no-trait", "traits leave the stat alone"),
   ] {
      command.argument(option).flag().help(help);
   }

   command.run(add_stat);

   let command = actions.command("remove", "remove a stat no category or stage effect names");
   command.argument("name");
   command.run(remove_stat);

   let command = actions.command(
      "move",
      "move a stat up or down (its index), with every species' base value",
   );
   command.argument("name");
   command.argument("direction").choices(MOVES.map(|(word, _)| word));
   command.run(move_stat);

   let command = actions.command(
      "rename",
      "rename a stat and what names it (categories, traits, stage effects)",
   );
   command.argument("old");
   command.argument("new");
   command.run(rename_stat);

   let command = actions.command(
      "set",
      format!(
         "change a stat: KEY one of {}; VALUE JSON (null: the default)",
         stats::STAT_FIELDS.join(", ")
      ),
   );
   command.argument("name");
   command.argument("key").choices(stats::STAT_FIELDS);
   command.argument("value");
   command.run(set_stat);

   let command = actions.command(
      "stages",
      "the stages in index order (as `stage list`); STAGE TEXT sets a stage's in-game label",
   );
   command.argument("stage").optional().help("a stage name");
   command.argument("text").optional();
   command.run(stages);
}

fn register_roles(group: &mut Parser) {
   let actions = group.command(
      "role",
      "the creature record's roles: list | add | remove | move | rename | set",
   );
   actions.commands_named("ACTION");
   actions
      .command(
         "list",
         "every role: ID, width x count, bits, default, transfer keys",
      )
      .run(list_roles);

   let command = actions.command("add", "add an engine role, or a custom role with --custom");
   command.argument("name");
   command
      .argument("--custom")
      .flag()
      .help("a custom role (a field scripts read and write)");

   for (option, help) in [
      ("--width", "bits per element (required for a custom role)"),
      (
         "--count",
         "elements (custom roles; engine roles whose count is chosen)",
      ),
      ("--default", "a custom role's initial value (default 0)"),
      ("--at", "position (default: the end)"),
   ] {
      command.argument(option).whole().help(help);
   }

   command.run(add_role);

   let command = actions.command(
      "remove",
      "remove a role battles do not need (refused while field scripts use it)",
   );
   command.argument("name");
   command
      .argument(FORCE)
      .flag()
      .help("remove it even though field scripts use it");
   command.run(remove_role);

   let command = actions.command(
      "move",
      "move a role up, down or to a position (its bit offset; a custom role's ID)",
   );
   command.argument("name");
   command.argument("where").help("up, down or a position");
   command.run(move_role);

   let command = actions.command(
      "rename",
      "rename a custom role (refused while field scripts use it)",
   );
   command.argument("old");
   command.argument("new");
   command
      .argument(FORCE)
      .flag()
      .help("rename it even though field scripts use it");
   command.run(rename_role);

   let command = actions.command(
      "set",
      format!(
         "change a role: KEY one of {}; VALUE a number or null (the default)",
         ROLE_FIELDS.join(", ")
      ),
   );
   command.argument("name");
   command.argument("key").choices(ROLE_FIELDS);
   command.argument("value");
   command.run(set_role);

   let command = actions.command(
      "stored",
      "whether the record holds a custom role (off: computed on read)",
   );
   command.argument("name");
   command.argument("value").choices(SWITCH);
   command
      .argument(FORCE)
      .flag()
      .help("even though field scripts use it (they read it as 0)");
   command.run(set_stored);

   let command = actions.command(
      "preview",
      "every derived role of a record of these values (ROLE=V, the rest 0)",
   );
   command.argument("values").any();
   command
      .argument("--species")
      .help("its species (whose fields species.NAME reads)");
   command.run(preview);

   let command = actions.command(
      "import",
      "a record transferred from a battle data and imported here",
   );
   command.argument("values").any();
   command.argument("--species").help("its species");
   command
      .argument("--from")
      .metavar("SENDER")
      .help("the sending battle.json (default: this battle data)");
   command.run(import);
}

fn register_transfer(group: &mut Parser) {
   const ROLE_HELP: &str = "one per-stat role";
   let actions = group.command(
      "transfer",
      "what a record transfer gives a stat the sending game lacks",
   );
   actions.commands_named("ACTION");
   actions
      .command("list", "the defaults per stat and per-stat role")
      .run(list_transfer);

   let command = actions.command("set", "a stat's default (every per-stat role, or --role)");
   command.argument("stat");
   command.argument("value").whole();
   command.argument("--role").help(ROLE_HELP);
   command.run(|given| set_transfer(given, Some(given.whole("value"))));

   let command = actions.command("clear", "drop a stat's default (back to 0)");
   command.argument("stat");
   command.argument("--role").help(ROLE_HELP);
   command.run(|given| set_transfer(given, None));
}

fn print_lines(lines: &[String]) {
   lines.iter().for_each(|line| println!("{line}"));
}

// -- stats ------------------------------------------------------------------------------------------------------------

fn list_stats(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   print_lines(&project.stat_lines(&project.targets()?)?);
   Ok(0)
}

fn add_stat(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let turned_on = [stats::POOL, stats::ORDER, stats::ODDS].map(|flag| (flag, flag, true));
   let turned_off = [
      ("no_stage", stats::STAGE, false),
      ("no_trait", stats::TRAIT, false),
   ];
   let flags = turned_on.into_iter().chain(turned_off);
   let new = stats::NewStat {
      name,
      label: given.maybe("label"),
      formula: given.maybe("formula"),
      index: given.maybe_whole("at"),
      base: given.whole("base"),
      flags: flags
         .filter(|(option, ..)| given.flag(option))
         .map(|(_, flag, on)| (flag, on))
         .collect(),
   };
   let index = project.step("Add stat", || project.add_stat(&new, &project.targets()?))?;
   println!("added stat {} at {index}", repr_text(name));
   save_if_valid(&project)
}

fn remove_stat(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   project.step("Remove stat", || project.remove_stat(given.text("name")))?;
   save_if_valid(&project)
}

fn move_stat(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_moved = project.step("Move stat", || project.move_stat(name, distance(given)))?;
   check_moved(is_moved, name, given)?;
   save_if_valid(&project)
}

fn rename_stat(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let count = project.step("Rename stat", || {
      project.rename_stat(given.text("old"), given.text("new"))
   })?;
   println!("renamed; {count} reference(s) updated");
   save_if_valid(&project)
}

fn set_stat(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (field, text) = (given.text("key"), given.text("value"));
   let mut value = json_value(text);

   // Texts stay texts: "1" is a label here, not a number.
   if !stats::FLAGS.contains(&field) && !value.is_null() {
      value = text.into();
   }

   project.step("Set stat", || project.set_stat(given.text("name"), field, &value))?;
   save_if_valid(&project)
}

fn stages(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let Some(stage) = given.maybe("stage") else {
      for (index, stage) in project.stages().iter().enumerate() {
         println!("{index} {}: {}", stage.name, stage.label);
      }

      return Ok(0);
   };
   let Some(text) = given.maybe("text") else {
      refuse!("stat stages STAGE TEXT");
   };
   project.step("Stage label", || {
      project.set_stage_field(stage, "label", &text.into())
   })?;
   save_if_valid(&project)
}

// -- the record -------------------------------------------------------------------------------------------------------

fn list_roles(given: &Arguments) -> Outcome<u8> {
   print_lines(&open(given)?.role_lines());
   Ok(0)
}

fn add_role(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let [width, count, default, index] =
      ["width", "count", "default", "at"].map(|name| given.maybe_whole(name));
   let index = if given.flag("custom") {
      let Some(width) = width else {
         refuse!("a custom role needs --width");
      };
      let new = NewRole {
         name,
         width,
         count,
         default,
         index,
      };
      project.step("Add custom role", || project.add_custom_role(&new))?
   } else {
      if default.is_some() {
         refuse!("--default is for custom roles (--custom)");
      }

      project.step("Add role", || project.add_engine_role(name, index, width, count))?
   };
   println!("added role {} at {index}", repr_text(name));
   save_if_valid(&project)
}

/// Refuses a change of a role the game's scripts use, or warns of it when it is forced.
fn check_users(project: &BattleProject, name: &str, change: RoleChange, is_forced: bool) -> Outcome<()> {
   let users = project.role_users(name, change);

   if users.is_empty() {
      return Ok(());
   }

   let shown = users.join("\n");
   let name = repr_text(name);

   if !is_forced {
      refuse!("field scripts use the role {name} (not changed; --force to change it anyway):\n{shown}");
   }

   println!("warning: field scripts use the role {name}:\n{shown}");
   Ok(())
}

fn remove_role(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   check_users(&project, name, RoleChange::Removed, given.flag("force"))?;
   project.step("Remove role", || project.remove_role(name))?;
   save_if_valid(&project)
}

fn move_role(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (name, to) = (given.text("name"), given.text("where"));
   let direction = MOVES.iter().find(|(word, _)| *word == to);
   let is_moved = project.step("Move role", || match direction {
      Some((_, distance)) => project.move_role(name, *distance),
      None => match whole_number(to, 10) {
         Some(index) => {
            let most = i128::from(i64::MAX);
            project.move_role_to(name, index.clamp(-most, most) as i64)
         }
         None => refuse!("move a role up, down or to a position (got {})", repr_text(to)),
      },
   })?;

   if !is_moved {
      refuse!("{name} is already there");
   }

   save_if_valid(&project)
}

fn rename_role(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let (old, new) = (given.text("old"), given.text("new"));

   if old != new {
      check_users(&project, old, RoleChange::Renamed, given.flag("force"))?;
   }

   project.step("Rename role", || project.rename_role(old, new))?;
   save_if_valid(&project)
}

fn set_role(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let value = json_value(given.text("value"));
   project.step("Set role", || {
      project.set_role(given.text("name"), given.text("key"), &value)
   })?;
   save_if_valid(&project)
}

fn set_stored(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let name = given.text("name");
   let is_wanted = given.text("value") == ON;
   let change = if is_wanted {
      RoleChange::Stored
   } else {
      RoleChange::Removed
   };
   check_users(&project, name, change, given.flag("force"))?;

   if !project.step("Role stored", || project.set_role_stored(name, is_wanted))? {
      let state = if is_wanted { "stored" } else { "unstored" };
      println!("{name} is already {state}");
   }

   save_if_valid(&project)
}

/// The values of roles, given as ROLE=NUMBER.
fn role_values(given: &Arguments) -> Outcome<Vec<(String, i64)>> {
   let mut values: Vec<(String, i64)> = Vec::new();

   for text in given.list("values") {
      let (role, number) = text.split_once('=').unwrap_or((&text, ""));
      let Some(value) = whole_number(number, BY_PREFIX).and_then(|value| i64::try_from(value).ok()) else {
         refuse!("role values look like seed=12345, got {}", repr_text(&text));
      };

      match values.iter_mut().find(|(own, _)| own == role) {
         Some((_, own)) => *own = value,
         None => values.push((role.to_string(), value)),
      }
   }

   Ok(values)
}

fn preview(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let rows = project.derived_rows(given.maybe("species"), &role_values(given)?)?;
   print_lines(&derived_lines(&rows));
   Ok(0)
}

fn import(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let sender = given.maybe("from").map(Path::new);
   let values = role_values(given)?;
   let preview = project.transfer_preview(given.maybe("species"), &values, sender)?;
   print_lines(&preview.lines());
   Ok(0)
}

fn layout(given: &Arguments) -> Outcome<u8> {
   let project = open(given)?;
   let targets = project.targets()?;
   let (party_size, move_slots) = (given.maybe_whole("party_size"), given.maybe_whole("move_slots"));
   let mut status = 0;

   if party_size.is_some() || move_slots.is_some() {
      project.step("Record layout", || {
         if let Some(size) = party_size {
            project.set_party_size(size, &targets)?;
         }

         if let Some(slots) = move_slots {
            project.set_move_slots(slots)?;
         }

         Ok(())
      })?;
      status = save_if_valid(&project)?;
   }

   print_lines(&project.layout_lines(&targets)?);
   Ok(status)
}

fn list_transfer(given: &Arguments) -> Outcome<u8> {
   print_lines(&open(given)?.transfer_default_lines());
   Ok(0)
}

fn set_transfer(given: &Arguments, value: Option<i64>) -> Outcome<u8> {
   let project = open(given)?;
   let value = value.map(Json::from);
   project.step("Transfer default", || {
      project.set_transfer_default(given.text("stat"), value.as_ref(), given.maybe("role"))
   })?;
   save_if_valid(&project)
}
